//! Discord Rich Presence: tells the Discord client on this machine what the player is doing, over its local IPC pipe.

mod activity;
mod error;
mod ipc;
mod pipes;

use std::{path::PathBuf, time::SystemTime};

use tokio::sync::Mutex;

pub use activity::{Activity, Modpack, Page};
pub use error::PresenceError;

use ipc::Connection;

/// The launcher's presence on Discord: the page the player is on, or the game while it runs, with one counter running since the launcher opened. Nothing is shown until an activity is set, and a Discord that is not running is no error.
pub struct Presence {
    client_id: Option<String>,
    pipes: Vec<PathBuf>,
    started: SystemTime,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    off: bool,
    page: Option<Activity>,
    game: Option<Activity>,
    connection: Option<Connection>,
}

impl Presence {
    /// `client_id` is the launcher's application on the Discord developer portal. Without one, nothing is ever shown.
    pub fn new(client_id: Option<&str>) -> Self {
        Self::through(client_id, pipes::candidates())
    }

    fn through(client_id: Option<&str>, pipes: Vec<PathBuf>) -> Self {
        Self {
            client_id: client_id.filter(|id| !id.is_empty()).map(str::to_owned),
            pipes,
            started: SystemTime::now(),
            state: Mutex::new(State::default()),
        }
    }

    /// The player is on a page of the launcher. Shown while no game runs, now or once the presence is switched on.
    pub async fn browse(&self, activity: Activity) {
        let mut state = self.state.lock().await;
        state.page = Some(activity);
        self.sync(&mut state).await;
    }

    /// The game runs. Shown in place of the page until `stopped`.
    pub async fn play(&self, activity: Activity) {
        let mut state = self.state.lock().await;
        state.game = Some(activity);
        self.sync(&mut state).await;
    }

    /// The game has ended: the page is shown again.
    pub async fn stopped(&self) {
        let mut state = self.state.lock().await;
        state.game = None;
        self.sync(&mut state).await;
    }

    /// Switches the presence off (Discord shows nothing, the activities are kept) or on again.
    pub async fn switch(&self, on: bool) {
        let mut state = self.state.lock().await;
        state.off = !on;
        self.sync(&mut state).await;
    }

    async fn sync(&self, state: &mut State) {
        let shown = state
            .game
            .clone()
            .or_else(|| state.page.clone())
            .filter(|_| !state.off)
            .map(|activity| activity.since(self.started));
        let outcome = match shown {
            Some(activity) => self.show(state, &activity).await,
            None => Self::hide(state).await,
        };
        if let Err(error) = outcome {
            state.connection = None;
            match error {
                PresenceError::NotRunning => log::debug!("Discord presence not shown: {error}"),
                error => log::warn!("Discord presence not shown: {error}"),
            }
        }
    }

    async fn show(&self, state: &mut State, activity: &Activity) -> Result<(), PresenceError> {
        let Some(client_id) = &self.client_id else {
            return Ok(());
        };
        if state.connection.is_none() {
            state.connection = Some(Connection::open(&self.pipes, client_id).await?);
            log::info!("Discord shows the presence");
        }
        match state.connection.as_mut() {
            Some(connection) => connection.set_activity(Some(activity)).await.map(drop),
            None => Ok(()),
        }
    }

    async fn hide(state: &mut State) -> Result<(), PresenceError> {
        if let Some(mut connection) = state.connection.take() {
            connection.set_activity(None).await?;
            log::info!("Discord presence cleared");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{Arc, Mutex as StdMutex},
        time::Duration,
    };

    use serde_json::{json, Value};
    use tokio::{task::JoinHandle, time::timeout};

    use super::*;
    use crate::ipc::{read_frame, write_frame, CLOSE, FRAME, HANDSHAKE, PING, PONG};

    const CLIENT_ID: &str = "123456789012345678";

    type Received = Arc<StdMutex<Vec<Vec<(u32, Value)>>>>;

    #[cfg(windows)]
    mod listener {
        use std::{path::PathBuf, sync::Mutex};

        use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

        /// Keeps one instance of the pipe open at all times, so a client finds it whether or not this side has been polled yet.
        pub(super) struct Listener(PathBuf, Mutex<Option<NamedPipeServer>>);

        impl Listener {
            pub(super) fn bind(name: &str) -> Self {
                let pipe = PathBuf::from(format!(
                    r"\\.\pipe\launcher-presence-{name}-{}",
                    std::process::id()
                ));
                let first = ServerOptions::new().create(&pipe).unwrap();
                Self(pipe, Mutex::new(Some(first)))
            }

            pub(super) fn pipe(&self) -> PathBuf {
                self.0.clone()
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

        pub(super) struct Listener(PathBuf, UnixListener);

        impl Listener {
            pub(super) fn bind(name: &str) -> Self {
                let path = std::env::temp_dir()
                    .join(format!("launcher-presence-{name}-{}", std::process::id()));
                let _ = std::fs::remove_file(&path);
                let listener = UnixListener::bind(&path).unwrap();
                Self(path, listener)
            }

            pub(super) fn pipe(&self) -> PathBuf {
                self.0.clone()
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

    use listener::Listener;

    /// A Discord that answers the handshake with READY, every command with its nonce, and records what it got, connection by connection.
    fn fake_discord(name: &str, connections: usize) -> (PathBuf, Received, JoinHandle<()>) {
        let listener = Listener::bind(name);
        let pipe = listener.pipe();
        let received: Received = Arc::default();
        let recorded = Arc::clone(&received);
        let serving = tokio::spawn(async move {
            for _ in 0..connections {
                let mut stream = listener.accept().await;
                let mut frames = Vec::new();
                loop {
                    let Ok((opcode, body)) = read_frame(&mut stream).await else {
                        break;
                    };
                    let payload: Value = serde_json::from_slice(&body).unwrap();
                    frames.push((opcode, payload.clone()));
                    let answer = match opcode {
                        HANDSHAKE => json!({ "cmd": "DISPATCH", "evt": "READY", "data": {} }),
                        FRAME => {
                            write_frame(&mut stream, PING, b"{}").await.unwrap();
                            let (pong, _) = read_frame(&mut stream).await.unwrap();
                            assert_eq!(pong, PONG);
                            json!({ "cmd": payload["cmd"], "evt": null, "nonce": payload["nonce"] })
                        }
                        other => panic!("unexpected opcode {other}"),
                    };
                    write_frame(&mut stream, FRAME, answer.to_string().as_bytes())
                        .await
                        .unwrap();
                }
                recorded.lock().unwrap().push(frames);
            }
        });
        (pipe, received, serving)
    }

    fn modpack() -> Modpack {
        Modpack {
            name: "Createrington".into(),
            icon_url: Some("https://media.example/pack.png".into()),
        }
    }

    fn browsing() -> Activity {
        Activity::browsing(&modpack(), Page::Overview)
    }

    fn playing() -> Activity {
        Activity::playing(&modpack())
    }

    fn args(activity: Option<Activity>) -> Value {
        match activity {
            Some(activity) => json!({ "pid": std::process::id(), "activity": activity }),
            None => json!({ "pid": std::process::id() }),
        }
    }

    #[tokio::test]
    async fn the_page_is_shown_the_game_in_its_place_and_nothing_while_off() {
        let (pipe, received, serving) = fake_discord("flow", 2);
        let presence = Presence::through(Some(CLIENT_ID), vec![pipe]);
        let started = presence.started;

        presence.browse(browsing()).await;
        presence.play(playing()).await;
        presence.switch(false).await;
        presence.switch(true).await;
        presence.stopped().await;
        drop(presence);
        timeout(Duration::from_secs(5), serving)
            .await
            .unwrap()
            .unwrap();

        let connections = received.lock().unwrap().clone();
        assert_eq!(connections.len(), 2);
        let (first, second) = (&connections[0], &connections[1]);
        assert_eq!(first[0].0, HANDSHAKE);
        assert_eq!(first[0].1, json!({ "v": 1, "client_id": CLIENT_ID }));
        assert_eq!(first[1].0, FRAME);
        assert_eq!(first[1].1["cmd"], "SET_ACTIVITY");
        let sent: Vec<&Value> = first[1..].iter().map(|(_, frame)| &frame["args"]).collect();
        assert_eq!(
            sent,
            [
                &args(Some(browsing().since(started))),
                &args(Some(playing().since(started))),
                &args(None)
            ]
        );
        assert_ne!(first[1].1["nonce"], first[2].1["nonce"]);
        assert_eq!(second[0].0, HANDSHAKE);
        let sent: Vec<&Value> = second[1..]
            .iter()
            .map(|(_, frame)| &frame["args"])
            .collect();
        assert_eq!(
            sent,
            [
                &args(Some(playing().since(started))),
                &args(Some(browsing().since(started)))
            ]
        );
        let start = &first[1].1["args"]["activity"]["timestamps"]["start"];
        assert!(start.as_u64().unwrap() > 1_700_000_000);
        assert_eq!(
            first[2].1["args"]["activity"]["timestamps"]["start"],
            *start
        );
    }

    #[tokio::test]
    async fn no_discord_and_no_client_id_are_no_errors() {
        let nowhere = Presence::through(Some(CLIENT_ID), vec![PathBuf::from("nowhere")]);
        nowhere.browse(browsing()).await;
        nowhere.play(playing()).await;
        nowhere.stopped().await;

        let (pipe, _received, serving) = fake_discord("no-id", 1);
        let unregistered = Presence::through(None, vec![pipe]);
        unregistered.browse(browsing()).await;
        unregistered.stopped().await;
        assert!(timeout(Duration::from_millis(300), serving).await.is_err());
    }

    #[tokio::test]
    async fn a_refused_client_id_is_tried_again_next_time() {
        let listener = Listener::bind("refused");
        let pipe = listener.pipe();
        let serving = tokio::spawn(async move {
            for _ in 0..2 {
                let mut stream = listener.accept().await;
                let (opcode, _) = read_frame(&mut stream).await.unwrap();
                assert_eq!(opcode, HANDSHAKE);
                let reason = json!({ "code": 4000, "message": "Invalid Client ID" });
                write_frame(&mut stream, CLOSE, reason.to_string().as_bytes())
                    .await
                    .unwrap();
            }
        });
        let presence = Presence::through(Some("1"), vec![pipe]);

        presence.browse(browsing()).await;
        presence.browse(browsing()).await;
        timeout(Duration::from_secs(5), serving)
            .await
            .unwrap()
            .unwrap();
        assert!(presence.state.lock().await.connection.is_none());
    }

    /// Shows "Createrington, Playing" with both images on the Discord running on this machine for half a minute and prints what Discord stored. Needs `DISCORD_CLIENT_ID` in the environment: `pnpm exec infisical run --env=dev -- cargo test -p launcher-presence -- --ignored --nocapture`. `PRESENCE_LIVE_ACTIVITY` (JSON) sends another activity instead, to find out which field Discord hides.
    #[tokio::test]
    #[ignore = "talks to the real Discord: DISCORD_CLIENT_ID set, Discord running"]
    async fn the_real_discord_shows_the_activity() {
        let client_id = std::env::var("DISCORD_CLIENT_ID").expect("DISCORD_CLIENT_ID");
        let presence = Presence::new(Some(&client_id));
        let pack = Modpack {
            name: "Createrington Rails 'n Sails".into(),
            icon_url: Some("https://media.forgecdn.net/avatars/thumbnails/1996/103/256/256/639228295180472322.png".into()),
        };

        presence.play(Activity::playing(&pack)).await;
        let mut state = presence.state.lock().await;
        let connection = state.connection.as_mut().expect("connected to Discord");
        let activity = match std::env::var("PRESENCE_LIVE_ACTIVITY") {
            Ok(json) => serde_json::from_str(&json).unwrap(),
            Err(_) => {
                serde_json::to_value(Activity::playing(&pack).since(presence.started)).unwrap()
            }
        };
        println!("sending: {activity:#}");
        let stored = connection.set_activity_json(Some(activity)).await.unwrap();
        println!("Discord stored: {stored:#}");
        drop(state);
        tokio::time::sleep(Duration::from_secs(30)).await;
        presence.switch(false).await;
        assert!(presence.state.lock().await.connection.is_none());
    }
}
