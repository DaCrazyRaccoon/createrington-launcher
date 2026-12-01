//! Discord Rich Presence: tells the Discord client on this machine what the player is doing, over its local IPC pipe.

mod activity;
mod error;
mod ipc;
mod pipes;

use std::{
    future::Future,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime},
};

use tokio::{sync::watch, time::Instant};

pub use activity::{Activity, Detail, Modpack, Page};
use error::PresenceError;

use activity::Payload;
use ipc::Connection;

// Discord allows five updates in 20 seconds on a connection: anything shorter passes that limit.
const SPACING: Duration = Duration::from_secs(4);
const RETRY: Duration = Duration::from_secs(15);

/// The launcher's presence on Discord: the page the player is on, or the game while it runs, with one counter running since the launcher opened. It only holds what should be shown. The task that `new` answers with does the talking, so no caller ever waits for Discord, and a Discord that is not running is no error.
pub struct Presence {
    wanted: watch::Sender<Wanted>,
    games: AtomicU64,
    switching: tokio::sync::Mutex<()>,
}

/// The player's setting for the presence: whether Discord shows anything, and what of it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Setting {
    pub on: bool,
    pub detail: Detail,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Wanted {
    setting: Setting,
    page: Option<Activity>,
    game: Option<(u64, Activity)>,
}

impl Wanted {
    fn shown(&self) -> Option<Payload> {
        let game = self.game.as_ref().map(|(_, activity)| activity);
        game.or(self.page.as_ref())
            .filter(|_| self.setting.on)
            .map(|activity| activity.render(self.setting.detail))
    }
}

/// The game is shown on Discord for as long as this is kept. Dropping it shows the page again, unless a later game has taken its place.
pub struct Playing {
    wanted: watch::Sender<Wanted>,
    game: u64,
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.wanted.send_modify(|wanted| {
            if wanted
                .game
                .as_ref()
                .is_some_and(|(game, _)| *game == self.game)
            {
                wanted.game = None;
            }
        });
    }
}

#[derive(Debug, Clone, Copy)]
struct Pace {
    spacing: Duration,
    retry: Duration,
}

impl Presence {
    /// The presence, off until `switch_after` turns it on, and the task that shows it on Discord, to be spawned once. `client_id` is the launcher's application on the Discord developer portal: without one the task ends at once and nothing is ever shown.
    pub fn new(client_id: Option<&str>) -> (Self, impl Future<Output = ()> + Send + 'static) {
        let pace = Pace {
            spacing: SPACING,
            retry: RETRY,
        };
        Self::through(client_id, pipes::candidates(), pace, SystemTime::now())
    }

    fn through(
        client_id: Option<&str>,
        pipes: Vec<PathBuf>,
        pace: Pace,
        started: SystemTime,
    ) -> (Self, impl Future<Output = ()> + Send + 'static) {
        let (wanted, changes) = watch::channel(Wanted::default());
        let client_id = client_id.filter(|id| !id.is_empty()).map(str::to_owned);
        let presence = Self {
            wanted,
            games: AtomicU64::new(0),
            switching: tokio::sync::Mutex::new(()),
        };
        let showing = async move {
            if let Some(client_id) = client_id {
                Shown::new(client_id, pipes, pace, started)
                    .follow(changes)
                    .await;
            }
        };
        (presence, showing)
    }

    /// The player is on a page of the launcher. Shown while no game is.
    pub fn browse(&self, activity: Activity) {
        self.wanted
            .send_modify(|wanted| wanted.page = Some(activity));
    }

    /// The player is on no page any more: signed out, or the main screen is gone.
    pub fn leave(&self) {
        self.wanted.send_modify(|wanted| wanted.page = None);
    }

    /// The game runs. Shown in place of the page for as long as the answer is kept.
    #[must_use = "the game is shown only for as long as this is kept"]
    pub fn play(&self, activity: Activity) -> Playing {
        let game = self.games.fetch_add(1, Ordering::Relaxed);
        self.wanted
            .send_modify(|wanted| wanted.game = Some((game, activity)));
        Playing {
            wanted: self.wanted.clone(),
            game,
        }
    }

    #[cfg(test)]
    pub(crate) async fn switch_with<E>(
        &self,
        deciding: impl Future<Output = Result<Setting, E>>,
    ) -> Result<Setting, E> {
        self.switch_after(deciding, |setting| *setting).await
    }

    /// Switches the presence on or off, and what it shows, as `deciding` answers, which reads or stores the player's setting; `setting` reads the setting from the answer. Callers take turns from before the setting is touched until the switch is thrown, so the presence never ends up the other way round than the setting. While off, Discord shows nothing and what should be shown is kept. A decision that fails changes nothing.
    pub async fn switch_after<T, E>(
        &self,
        deciding: impl Future<Output = Result<T, E>>,
        setting: impl FnOnce(&T) -> Setting,
    ) -> Result<T, E> {
        let _switching = self.switching.lock().await;
        let answer = deciding.await?;
        let decided = setting(&answer);
        self.wanted.send_modify(|wanted| wanted.setting = decided);
        Ok(answer)
    }
}

struct Shown {
    client_id: String,
    pipes: Vec<PathBuf>,
    pace: Pace,
    started: SystemTime,
    connection: Option<Connection>,
    activity: Option<Payload>,
    not_before: Option<Instant>,
    failure: Option<String>,
}

impl Shown {
    fn new(client_id: String, pipes: Vec<PathBuf>, pace: Pace, started: SystemTime) -> Self {
        Self {
            client_id,
            pipes,
            pace,
            started,
            connection: None,
            activity: None,
            not_before: None,
            failure: None,
        }
    }

    async fn follow(mut self, mut changes: watch::Receiver<Wanted>) {
        loop {
            let wanted = changes
                .borrow_and_update()
                .shown()
                .map(|activity| activity.since(self.started));
            if wanted == self.activity {
                if changes.changed().await.is_err() {
                    return;
                }
                continue;
            }
            match self.not_before.filter(|due| *due > Instant::now()) {
                Some(_) if wanted.is_none() => self.hang_up(),
                Some(due) => {
                    if let Ok(Err(_)) = tokio::time::timeout_at(due, changes.changed()).await {
                        return;
                    }
                }
                None => match wanted {
                    Some(activity) => self.show(activity).await,
                    None => self.hide().await,
                },
            }
        }
    }

    async fn show(&mut self, activity: Payload) {
        let connected = self.connection.is_some();
        let mut sent = self.send(&activity).await;
        if connected && sent.as_ref().is_err_and(PresenceError::is_lost_connection) {
            sent = self.send(&activity).await;
        }
        match sent {
            Ok(()) => {
                self.activity = Some(activity);
                self.not_before = Some(Instant::now() + self.pace.spacing);
                self.failure = None;
            }
            Err(error) => {
                self.activity = None;
                self.not_before = Some(Instant::now() + self.pace.retry);
                self.report(&error);
            }
        }
    }

    async fn send(&mut self, activity: &Payload) -> Result<(), PresenceError> {
        let connection = match &mut self.connection {
            Some(connection) => connection,
            vacant => {
                let connection = Connection::open(&self.pipes, &self.client_id).await?;
                log::info!("connected to Discord for the presence");
                vacant.insert(connection)
            }
        };
        let sent = connection.set_activity(Some(activity)).await;
        if sent.is_err() {
            self.connection = None;
        }
        sent.map(drop)
    }

    async fn hide(&mut self) {
        if let Some(mut connection) = self.connection.take() {
            match connection.set_activity(None).await {
                Ok(_) => log::info!("Discord presence cleared"),
                Err(error) => log::debug!("Discord presence cleared by hanging up: {error}"),
            }
            self.not_before = Some(Instant::now() + self.pace.spacing);
        }
        self.activity = None;
    }

    fn hang_up(&mut self) {
        if self.connection.take().is_some() {
            log::info!("Discord presence cleared by hanging up");
        }
        self.activity = None;
    }

    fn report(&mut self, error: &PresenceError) {
        let failure = error.to_string();
        if self.failure.as_deref() == Some(failure.as_str()) {
            return;
        }
        let retry = self.pace.retry.as_secs();
        match error {
            PresenceError::NotRunning => log::debug!("Discord presence not shown: {failure}"),
            _ => log::warn!("Discord presence not shown, asking again every {retry} s: {failure}"),
        }
        self.failure = Some(failure);
    }
}

#[cfg(test)]
mod tests {
    use std::{
        convert::Infallible,
        sync::{Arc, Mutex as StdMutex},
    };

    use launcher_testing::until;
    use serde_json::{json, Value};
    use tokio::time::timeout;

    use super::*;
    use crate::ipc::{read_frame, write_frame, CLOSE, FRAME, HANDSHAKE, PING, PONG};

    const CLIENT_ID: &str = "123456789012345678";
    const QUICK: Pace = Pace {
        spacing: Duration::from_millis(20),
        retry: Duration::from_millis(60),
    };

    type Connections = Arc<StdMutex<Vec<Vec<(u32, Value)>>>>;

    #[cfg(windows)]
    mod listener {
        use std::{path::PathBuf, sync::Mutex};

        use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

        pub(super) fn pipe_named(name: &str) -> PathBuf {
            PathBuf::from(format!(
                r"\\.\pipe\launcher-presence-{name}-{}",
                std::process::id()
            ))
        }

        /// Keeps one instance of the pipe open at all times, so a client finds it whether or not this side has been polled yet.
        pub(super) struct Listener(PathBuf, Mutex<Option<NamedPipeServer>>);

        impl Listener {
            pub(super) fn bind(name: &str) -> Self {
                let pipe = pipe_named(name);
                let first = ServerOptions::new().create(&pipe).unwrap();
                Self(pipe, Mutex::new(Some(first)))
            }

            pub(super) async fn accept(&self) -> NamedPipeServer {
                let server = self.1.lock().unwrap().take().unwrap();
                server.connect().await.unwrap();
                *self.1.lock().unwrap() = Some(ServerOptions::new().create(&self.0).unwrap());
                server
            }
        }
    }

    #[cfg(unix)]
    mod listener {
        use std::path::PathBuf;

        use tokio::net::{UnixListener, UnixStream};

        pub(super) fn pipe_named(name: &str) -> PathBuf {
            std::env::temp_dir().join(format!("launcher-presence-{name}-{}", std::process::id()))
        }

        pub(super) struct Listener(PathBuf, UnixListener);

        impl Listener {
            pub(super) fn bind(name: &str) -> Self {
                let path = pipe_named(name);
                let _ = std::fs::remove_file(&path);
                let listener = UnixListener::bind(&path).unwrap();
                Self(path, listener)
            }

            pub(super) async fn accept(&self) -> UnixStream {
                self.1.accept().await.unwrap().0
            }
        }

        impl Drop for Listener {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
    }

    use listener::{pipe_named, Listener};

    #[derive(Clone, Copy, PartialEq)]
    enum Mood {
        Well,
        HangsUpOnce,
        Refuses,
        AnswersOnceWith(&'static str),
    }

    struct Fake {
        pipe: PathBuf,
        connections: Connections,
        closed: Arc<AtomicU64>,
    }

    impl Fake {
        fn told(&self) -> Vec<Vec<Value>> {
            let connections = self.connections.lock().unwrap();
            connections
                .iter()
                .map(|frames| {
                    let commands = frames.iter().filter(|(opcode, _)| *opcode == FRAME);
                    commands.map(|(_, frame)| frame["args"].clone()).collect()
                })
                .collect()
        }

        fn told_times(&self) -> usize {
            self.told().iter().map(Vec::len).sum()
        }

        fn connected_times(&self) -> usize {
            self.connections.lock().unwrap().len()
        }

        fn hung_up_times(&self) -> u64 {
            self.closed.load(Ordering::Relaxed)
        }
    }

    fn discord(name: &str, mood: Mood) -> Fake {
        let listener = Listener::bind(name);
        let connections: Connections = Arc::default();
        let closed = Arc::new(AtomicU64::new(0));
        let seen = Arc::clone(&connections);
        let hung_up = Arc::clone(&closed);
        tokio::spawn(async move {
            loop {
                let mut stream = listener.accept().await;
                let number = {
                    let mut seen = seen.lock().unwrap();
                    seen.push(Vec::new());
                    seen.len() - 1
                };
                let seen = Arc::clone(&seen);
                let hung_up = Arc::clone(&hung_up);
                tokio::spawn(async move {
                    let serving = async {
                        while let Ok((opcode, body)) = read_frame(&mut stream).await {
                            let frame: Value = serde_json::from_slice(&body).unwrap();
                            seen.lock().unwrap()[number].push((opcode, frame.clone()));
                            if let (FRAME, 0, Mood::AnswersOnceWith(reply)) = (opcode, number, mood)
                            {
                                let _ = write_frame(&mut stream, FRAME, reply.as_bytes()).await;
                                continue;
                            }
                            let answer = match opcode {
                                HANDSHAKE if mood == Mood::Refuses => {
                                    let reason =
                                        json!({ "code": 4000, "message": "Invalid Client ID" });
                                    let _ = write_frame(
                                        &mut stream,
                                        CLOSE,
                                        reason.to_string().as_bytes(),
                                    )
                                    .await;
                                    return;
                                }
                                HANDSHAKE => {
                                    json!({ "cmd": "DISPATCH", "evt": "READY", "data": {} })
                                }
                                FRAME => {
                                    write_frame(&mut stream, PING, b"{}").await.unwrap();
                                    let (pong, _) = read_frame(&mut stream).await.unwrap();
                                    assert_eq!(pong, PONG);
                                    json!({ "cmd": frame["cmd"], "evt": null, "nonce": frame["nonce"] })
                                }
                                other => panic!("unexpected opcode {other}"),
                            };
                            write_frame(&mut stream, FRAME, answer.to_string().as_bytes())
                                .await
                                .unwrap();
                            let shown = opcode == FRAME && frame["args"].get("activity").is_some();
                            if mood == Mood::HangsUpOnce && number == 0 && shown {
                                return;
                            }
                        }
                    };
                    serving.await;
                    hung_up.fetch_add(1, Ordering::Relaxed);
                });
            }
        });
        Fake {
            pipe: pipe_named(name),
            connections,
            closed,
        }
    }

    fn started() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_790_000_000)
    }

    fn presence_through(pipe: PathBuf, pace: Pace) -> Presence {
        let (presence, showing) = Presence::through(Some(CLIENT_ID), vec![pipe], pace, started());
        tokio::spawn(showing);
        presence
    }

    fn setting(on: bool) -> Setting {
        Setting {
            on,
            detail: Detail::default(),
        }
    }

    async fn switch(presence: &Presence, on: bool) {
        let switched = presence
            .switch_with(async { Ok::<_, Infallible>(setting(on)) })
            .await;
        assert_eq!(switched, Ok(setting(on)));
    }

    async fn a_while() {
        tokio::time::sleep(Duration::from_millis(150)).await;
    }

    fn modpack() -> Modpack {
        Modpack {
            name: "Createrington".into(),
            icon_url: Some("https://media.example/pack.png".into()),
        }
    }

    fn browsing(page: Page) -> Activity {
        Activity::browsing(&modpack(), page)
    }

    fn playing() -> Activity {
        Activity::playing(&modpack(), Some("play.createrington.com"))
    }

    fn shows(activity: Activity) -> Value {
        shows_with(activity, Detail::default())
    }

    fn shows_with(activity: Activity, detail: Detail) -> Value {
        let shown = activity.render(detail).since(started());
        json!({ "pid": std::process::id(), "activity": shown })
    }

    fn clears() -> Value {
        json!({ "pid": std::process::id() })
    }

    #[tokio::test]
    async fn the_page_is_shown_the_game_in_its_place_and_the_page_again_after_it() {
        let discord = discord("flow", Mood::Well);
        let presence = presence_through(discord.pipe.clone(), QUICK);
        switch(&presence, true).await;

        presence.browse(browsing(Page::Overview));
        until("the page", || discord.told_times() == 1).await;
        let game = presence.play(playing());
        until("the game", || discord.told_times() == 2).await;
        drop(game);
        until("the page again", || discord.told_times() == 3).await;

        assert_eq!(
            discord.told(),
            [vec![
                shows(browsing(Page::Overview)),
                shows(playing()),
                shows(browsing(Page::Overview))
            ]]
        );
        let frames = discord.connections.lock().unwrap()[0].clone();
        assert_eq!(
            frames[0],
            (HANDSHAKE, json!({ "v": 1, "client_id": CLIENT_ID }))
        );
        assert_eq!(frames[1].1["cmd"], "SET_ACTIVITY");
        assert_ne!(frames[1].1["nonce"], frames[2].1["nonce"]);
        for (_, frame) in &frames[1..] {
            assert_eq!(
                frame["args"]["activity"]["timestamps"]["start"],
                1_790_000_000_u64
            );
        }
    }

    #[tokio::test]
    async fn nothing_is_shown_until_it_is_switched_on_and_nothing_while_it_is_off() {
        let discord = discord("switch", Mood::Well);
        let presence = presence_through(discord.pipe.clone(), QUICK);

        presence.browse(browsing(Page::Overview));
        a_while().await;
        assert_eq!(discord.connected_times(), 0);

        switch(&presence, true).await;
        until("the page", || discord.told_times() == 1).await;
        switch(&presence, false).await;
        until("the hang up", || discord.hung_up_times() == 1).await;
        presence.browse(browsing(Page::Settings));
        a_while().await;
        let first = &discord.told()[0];
        assert_eq!(first[0], shows(browsing(Page::Overview)));
        assert!(first.len() == 1 || first[1..] == [clears()]);
        assert_eq!(discord.told().len(), 1);

        switch(&presence, true).await;
        until("the page on a new connection", || {
            discord.told().get(1).is_some_and(|told| !told.is_empty())
        })
        .await;
        assert_eq!(discord.told()[1], [shows(browsing(Page::Settings))]);
    }

    #[tokio::test]
    async fn what_discord_already_shows_is_not_sent_again() {
        let discord = discord("same", Mood::Well);
        let presence = presence_through(discord.pipe.clone(), QUICK);
        switch(&presence, true).await;
        presence.browse(browsing(Page::Contents));
        until("the page", || discord.told_times() == 1).await;

        presence.browse(browsing(Page::Contents));
        switch(&presence, true).await;
        presence.browse(browsing(Page::Contents));
        a_while().await;

        assert_eq!(discord.told(), [vec![shows(browsing(Page::Contents))]]);
    }

    #[tokio::test]
    async fn changes_in_quick_succession_are_paced_and_end_on_the_last_one() {
        let discord = discord("paced", Mood::Well);
        let pace = Pace {
            spacing: Duration::from_millis(300),
            ..QUICK
        };
        let presence = presence_through(discord.pipe.clone(), pace);
        switch(&presence, true).await;
        presence.browse(browsing(Page::Overview));
        until("the first page", || discord.told_times() == 1).await;
        let first = std::time::Instant::now();

        presence.browse(browsing(Page::Versions));
        presence.browse(browsing(Page::Contents));
        presence.browse(browsing(Page::Options));
        until("the last page", || discord.told_times() == 2).await;

        assert!(first.elapsed() >= Duration::from_millis(250));
        a_while().await;
        assert_eq!(
            discord.told(),
            [vec![
                shows(browsing(Page::Overview)),
                shows(browsing(Page::Options))
            ]]
        );
    }

    #[tokio::test]
    async fn the_switch_flipped_in_quick_succession_is_paced_like_a_change() {
        let discord = discord("flipped", Mood::Well);
        let pace = Pace {
            spacing: Duration::from_millis(300),
            ..QUICK
        };
        let presence = presence_through(discord.pipe.clone(), pace);
        switch(&presence, true).await;
        presence.browse(browsing(Page::Overview));
        until("the page", || discord.told_times() == 1).await;
        let shown = std::time::Instant::now();

        switch(&presence, false).await;
        until("the hang up", || discord.hung_up_times() == 1).await;
        assert!(shown.elapsed() < pace.spacing);
        assert_eq!(discord.told_times(), 1);

        switch(&presence, true).await;
        switch(&presence, false).await;
        switch(&presence, true).await;
        until("the page on a new connection", || discord.told_times() == 2).await;
        assert!(shown.elapsed() >= Duration::from_millis(250));
        assert_eq!(
            discord.told(),
            [
                vec![shows(browsing(Page::Overview))],
                vec![shows(browsing(Page::Overview))]
            ]
        );

        tokio::time::sleep(pace.spacing + Duration::from_millis(100)).await;
        switch(&presence, false).await;
        until("the clearing", || discord.told_times() == 3).await;
        let cleared = std::time::Instant::now();
        assert_eq!(
            discord.told()[1],
            [shows(browsing(Page::Overview)), clears()]
        );

        switch(&presence, true).await;
        until("the page on a third connection", || {
            discord.told_times() == 4
        })
        .await;
        assert!(cleared.elapsed() >= Duration::from_millis(250));
        assert_eq!(discord.told()[2], [shows(browsing(Page::Overview))]);
    }

    #[tokio::test]
    async fn only_the_game_that_is_shown_takes_itself_away() {
        let discord = discord("games", Mood::Well);
        let presence = presence_through(discord.pipe.clone(), QUICK);
        switch(&presence, true).await;
        presence.browse(browsing(Page::Overview));
        until("the page", || discord.told_times() == 1).await;
        let other = Activity::playing(
            &Modpack {
                name: "Another pack".into(),
                icon_url: None,
            },
            None,
        );

        let first = presence.play(playing());
        until("the first game", || discord.told_times() == 2).await;
        let second = presence.play(other.clone());
        until("the second game", || discord.told_times() == 3).await;
        drop(first);
        a_while().await;
        assert_eq!(discord.told()[0].last(), Some(&shows(other)));

        drop(second);
        until("the page again", || discord.told_times() == 4).await;
        assert_eq!(
            discord.told()[0].last(),
            Some(&shows(browsing(Page::Overview)))
        );
    }

    #[tokio::test]
    async fn the_page_is_taken_away_when_the_player_leaves_it_and_a_running_game_stays() {
        let discord = discord("leave", Mood::Well);
        let presence = presence_through(discord.pipe.clone(), QUICK);
        switch(&presence, true).await;
        presence.browse(browsing(Page::Overview));
        let game = presence.play(playing());
        until("the game", || {
            discord.told().concat().last() == Some(&shows(playing()))
        })
        .await;
        let told = discord.told_times();

        presence.leave();
        a_while().await;
        assert_eq!(discord.told_times(), told);

        drop(game);
        until("the clearing", || {
            discord.told().concat().last() == Some(&clears())
        })
        .await;
        presence.browse(browsing(Page::Overview));
        until("the page on a new connection", || {
            discord.connected_times() == 2
        })
        .await;
        until("the page", || {
            discord.told()[1] == [shows(browsing(Page::Overview))]
        })
        .await;
    }

    #[tokio::test]
    async fn a_connection_discord_hung_up_on_is_made_again_for_the_update_that_finds_it() {
        let discord = discord("hung-up", Mood::HangsUpOnce);
        let pace = Pace {
            retry: Duration::from_secs(60),
            ..QUICK
        };
        let presence = presence_through(discord.pipe.clone(), pace);
        switch(&presence, true).await;
        presence.browse(browsing(Page::Overview));
        until("the page", || discord.told_times() == 1).await;
        a_while().await;

        let _game = presence.play(playing());

        until("a second connection", || discord.connected_times() == 2).await;
        until("the game", || discord.told()[1] == [shows(playing())]).await;
        assert_eq!(discord.told()[0], [shows(browsing(Page::Overview))]);
    }

    #[tokio::test]
    async fn a_discord_that_starts_later_is_shown_what_is_wanted_by_then() {
        let presence = presence_through(pipe_named("later"), QUICK);
        switch(&presence, true).await;
        presence.browse(browsing(Page::Overview));
        let _game = presence.play(playing());
        a_while().await;

        let discord = discord("later", Mood::Well);

        until("the game", || discord.told_times() == 1).await;
        assert_eq!(discord.told(), [vec![shows(playing())]]);
    }

    #[tokio::test]
    async fn a_refused_client_id_is_asked_about_again_at_the_pace_and_shows_nothing() {
        let discord = discord("refused", Mood::Refuses);
        let presence = presence_through(discord.pipe.clone(), QUICK);
        switch(&presence, true).await;

        presence.browse(browsing(Page::Overview));

        until("a third try", || discord.connected_times() >= 3).await;
        assert_eq!(discord.told_times(), 0);
    }

    #[tokio::test]
    async fn a_reply_that_is_no_object_is_refused_and_the_activity_is_shown_on_the_next_try() {
        for (name, reply) in [
            ("reply-list", "[]"),
            ("reply-number", "7"),
            ("reply-text", r#""data""#),
            ("reply-bool", "true"),
            ("reply-null", "null"),
        ] {
            let discord = discord(name, Mood::AnswersOnceWith(reply));
            let presence = presence_through(discord.pipe.clone(), QUICK);
            switch(&presence, true).await;

            presence.browse(browsing(Page::Overview));

            until("a second connection", || discord.connected_times() >= 2).await;
            until("the page", || {
                discord.told().get(1).is_some_and(|told| !told.is_empty())
            })
            .await;
            assert_eq!(
                discord.told()[..2],
                [
                    vec![shows(browsing(Page::Overview))],
                    vec![shows(browsing(Page::Overview))]
                ],
                "after {reply}"
            );
        }
    }

    #[tokio::test]
    async fn without_a_client_id_nothing_is_done_and_nothing_fails() {
        let discord = discord("no-id", Mood::Well);
        for client_id in [None, Some("")] {
            let (presence, showing) =
                Presence::through(client_id, vec![discord.pipe.clone()], QUICK, started());
            timeout(Duration::from_secs(1), showing).await.unwrap();

            switch(&presence, true).await;
            presence.browse(browsing(Page::Overview));
            drop(presence.play(playing()));
            presence.leave();
        }
        a_while().await;
        assert_eq!(discord.connected_times(), 0);
    }

    #[tokio::test]
    async fn switches_take_turns_from_the_decision_to_the_throw() {
        let (presence, _showing) = Presence::through(None, Vec::new(), QUICK, started());
        let slow = presence.switch_with(async {
            tokio::time::sleep(Duration::from_millis(80)).await;
            Ok::<_, Infallible>(setting(true))
        });
        let quick = presence.switch_with(async { Ok::<_, Infallible>(setting(false)) });

        let (first, second) = tokio::join!(slow, quick);

        assert_eq!((first, second), (Ok(setting(true)), Ok(setting(false))));
        assert!(!presence.wanted.borrow().setting.on);

        switch(&presence, true).await;
        let failed = presence
            .switch_with(async { Err::<Setting, _>("unreadable") })
            .await;
        assert_eq!(failed, Err("unreadable"));
        assert!(presence.wanted.borrow().setting.on);
    }

    #[tokio::test]
    async fn a_detail_kept_back_is_taken_off_what_is_shown_already() {
        let discord = discord("detail", Mood::Well);
        let presence = presence_through(discord.pipe.clone(), QUICK);
        switch(&presence, true).await;
        let _game = presence.play(playing());
        until("the game", || discord.told_times() == 1).await;

        let kept_back = Detail {
            modpack: false,
            server: false,
        };
        let switched = presence
            .switch_with(async {
                Ok::<_, Infallible>(Setting {
                    on: true,
                    detail: kept_back,
                })
            })
            .await;
        assert!(switched.is_ok());
        until("the game without its details", || discord.told_times() == 2).await;
        switch(&presence, true).await;
        until("the game with its details again", || {
            discord.told_times() == 3
        })
        .await;

        assert_eq!(
            discord.told(),
            [vec![
                shows(playing()),
                shows_with(playing(), kept_back),
                shows(playing())
            ]]
        );
        let bare = &discord.told()[0][1]["activity"];
        assert_eq!(bare["state"], "Playing");
        assert_eq!(bare.get("details"), None);
        assert_eq!(bare["assets"]["large_image"], "launcher");
    }

    #[tokio::test]
    #[ignore = "talks to the real Discord: DISCORD_CLIENT_ID set, Discord running"]
    async fn the_real_discord_shows_the_activity() {
        let client_id = std::env::var("DISCORD_CLIENT_ID").expect("DISCORD_CLIENT_ID");
        let pack = Modpack {
            name: "Createrington Rails 'n Sails".into(),
            icon_url: Some("https://media.forgecdn.net/avatars/thumbnails/1996/103/256/256/639228295180472322.png".into()),
        };
        let activity = match std::env::var("PRESENCE_LIVE_ACTIVITY") {
            Ok(json) => serde_json::from_str(&json).unwrap(),
            Err(_) => serde_json::to_value(
                Activity::playing(&pack, Some("play.createrington.com"))
                    .render(Detail::default())
                    .since(SystemTime::now()),
            )
            .unwrap(),
        };
        let mut connection = Connection::open(&pipes::candidates(), &client_id)
            .await
            .expect("Discord is running");

        println!("sending: {activity:#}");
        let stored = connection.set_activity_json(Some(activity)).await.unwrap();
        println!("Discord stored: {stored:#}");
        tokio::time::sleep(Duration::from_secs(30)).await;
        connection.set_activity_json(None).await.unwrap();
    }
}
