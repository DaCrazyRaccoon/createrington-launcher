use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError,
    },
};

use launcher_auth::Auth;
use launcher_game::{
    AfterGame, Around, Game, GameError, GameExit, GameFailure, LogShare, Player, Playtime, RunOver,
    Settings, Target, WhilePlaying,
};
use launcher_install::{InstallFailure, Installers, InstanceId, Instances};
use launcher_presence::{Activity, Presence};
use launcher_saves::Saves;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use super::{presence::shown_modpack, update, usable_instance};
use crate::{
    events::{self, EventName},
    notify, window,
};

/// Told to the window once the game has ended and its worlds are about to be backed up, so it can say so until the run ends.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub(crate) struct BackingUp {
    pub instance: InstanceId,
    pub worlds: u32,
}

#[tauri::command]
pub(crate) async fn game_start(
    instance: InstanceId,
    server: Option<String>,
    world: Option<String>,
    quiet: Option<bool>,
    app: AppHandle,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<GameExit, GameFailure> {
    let auth = app.state::<Auth>();
    let installers = app.state::<Installers>();
    let saves = app.state::<Saves>();
    let settings = app.state::<Arc<Settings>>();
    let instance = usable_instance(&instance, &instances).await?;
    let target = Target::checked(&instance, server, world, &saves)
        .await
        .map_err(GameError::from)?;
    let allowed = || {
        installers.game_allowed(&instance)?;
        if update::is_replacing(&app) {
            return Err(GameError::LauncherUpdating);
        }
        match saves.is_changing(&instance.id) {
            true => Err(GameError::WorldInUse),
            false => Ok(()),
        }
    };
    allowed()?;
    let player = Player::from(auth.player().await?);
    let installer = installers.of(&instance);
    let profile = installer.profile().await.map_err(GameError::from)?;
    let presence = app.state::<Presence>();
    let after_exit = |before, ended_badly: bool| {
        let (settings, saves, instance, app) = (&settings, &saves, &instance, app.clone());
        async move {
            let id = instance.id.clone();
            let starting = move |worlds| {
                let event = BackingUp {
                    instance: id,
                    worlds,
                };
                events::tell(&app, EventName::BackingUp, event);
            };
            let wanted = settings.auto_backups(instance).await;
            wanted
                .take(saves, instance, before, ended_badly, starting)
                .await
        }
    };
    let during = settings.during_game().await;
    let put_away = AtomicBool::new(false);
    let shown = Mutex::new(None);
    let joined = target.as_ref().and_then(Target::server);
    let on_window = || {
        let away = window::put_away(&app, during.while_playing);
        put_away.store(away, Ordering::Relaxed);
        let modpack = shown_modpack(&instance);
        let playing = presence.play(Activity::playing(&modpack, joined));
        *shown.lock().unwrap_or_else(PoisonError::into_inner) = Some(playing);
    };
    let around = Around {
        before: || saves.worlds_before(&instance),
        after: after_exit,
    };
    let exit = game
        .play_when(
            &instance,
            &profile,
            player,
            target.as_ref(),
            allowed,
            on_window,
            around,
        )
        .await;
    drop(shown);
    let was_in_front = notify::is_in_front(&app);
    let back_after_game = settings.during_game().await.back_after_game;
    let ended_well = matches!(&exit, Ok(exit) if !exit.has_crashed());
    window::settle_after_game(&app, |window| {
        let still_busy =
            installers.is_any_run_on() || saves.is_any_changing() || update::is_downloading(&app);
        if still_busy && ended_well && window.still_hidden {
            log::info!(
                "the launcher stays after the game: a run of an instance, a change of a world or the download of an update is still on"
            );
        }
        AfterGame::of(RunOver {
            put_away: match put_away.load(Ordering::Relaxed) {
                true => during.while_playing,
                false => WhilePlaying::Open,
            },
            ended_well,
            quiet: quiet.unwrap_or(false),
            back_after_game,
            closed_by_player: window.closed_by_player,
            still_hidden: window.still_hidden,
            still_busy,
        })
    });
    if matches!(&exit, Ok(exit) if exit.has_crashed()) {
        notify::crashed(&app, &instance.name, was_in_front).await;
    }
    Ok(exit?)
}

#[tauri::command]
pub(crate) fn game_status(instance: InstanceId, game: State<'_, Game>) -> bool {
    game.is_running(&instance)
}

#[tauri::command]
pub(crate) fn game_running(game: State<'_, Game>) -> Option<InstanceId> {
    game.running()
}

#[tauri::command]
pub(crate) fn game_stop(instance: InstanceId, game: State<'_, Game>) -> bool {
    game.stop(&instance)
}

#[tauri::command]
pub(crate) async fn game_last_played(
    instances: State<'_, Instances>,
    settings: State<'_, Arc<Settings>>,
) -> Result<HashMap<InstanceId, u64>, InstallFailure> {
    let mut played = HashMap::new();
    for instance in instances.list().await? {
        if let Some(at) = settings.last_played(&instance).await {
            played.insert(instance.id, at);
        }
    }
    Ok(played)
}

#[tauri::command]
pub(crate) async fn game_playtime(
    instance: InstanceId,
    instances: State<'_, Instances>,
    settings: State<'_, Arc<Settings>>,
) -> Result<Playtime, InstallFailure> {
    let instance = instances.find(&instance).await?;
    Ok(settings.playtime(&instance).await)
}

#[tauri::command]
pub(crate) async fn log_share(
    instance: InstanceId,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
    share: State<'_, LogShare>,
) -> Result<String, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    Ok(game.share_log(&instance, &share).await?)
}
