use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError,
    },
};

use launcher_auth::Auth;
use launcher_game::{
    Around, BackupsMade, Game, GameError, GameExit, GameFailure, GameFailureKind, LogShare, Player,
    Playtime, QuickPlay, Settings, WhilePlaying,
};
use launcher_install::{InstallFailure, Installers, InstanceId, Instances};
use launcher_presence::{Activity, Presence};
use launcher_saves::Saves;
use launcher_servers::ServerAddress;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use super::{presence::shown_modpack, usable_instance};
use crate::{notify, window};

const BACKING_UP_EVENT: &str = "backing-up";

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
    let server = server
        .map(|server| ServerAddress::parse(&server).map(|address| address.to_string()))
        .transpose()
        .map_err(|error| GameFailure {
            kind: GameFailureKind::Address,
            message: error.to_string(),
            hook: None,
        })?;
    let instance = usable_instance(&instance, &instances).await?;
    if let Some(world) = &world {
        saves
            .world(&instance, world)
            .await
            .map_err(|error| GameFailure {
                kind: GameFailureKind::World,
                message: error.to_string(),
                hook: None,
            })?;
    }
    let quick_play = match (&server, &world) {
        (Some(_), Some(_)) => {
            return Err(GameFailure {
                kind: GameFailureKind::World,
                message: "The game starts on a server or in a world, not both.".to_owned(),
                hook: None,
            })
        }
        (Some(server), None) => Some(QuickPlay::Server(server)),
        (None, Some(world)) => Some(QuickPlay::World(world)),
        (None, None) => None,
    };
    let allowed = || {
        installers.game_allowed(&instance)?;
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
        let (settings, saves, instance, app) = (&settings, &saves, &instance, &app);
        async move {
            let wanted = settings.auto_backups(instance).await;
            if !wanted.on {
                return None;
            }
            let told = app.clone();
            let id = instance.id.clone();
            let starting = move |worlds: usize| {
                let event = BackingUp {
                    instance: id,
                    worlds: u32::try_from(worlds).unwrap_or(u32::MAX),
                };
                if let Err(error) = told.emit(BACKING_UP_EVENT, event) {
                    log::warn!("the window could not be told about the backup: {error}");
                }
            };
            let kept = (!ended_badly).then_some(wanted.kept);
            let made = saves.back_up_played(instance, before, kept, starting).await;
            match made {
                Ok(made) if made.backups.is_empty() && made.problem.is_none() => None,
                Ok(made) => Some(BackupsMade {
                    worlds: u32::try_from(made.backups.len()).unwrap_or(u32::MAX),
                    failed: u32::try_from(made.failed.len()).unwrap_or(u32::MAX),
                    problem: made.problem.map(|error| error.to_string()),
                }),
                Err(error) => Some(BackupsMade {
                    worlds: 0,
                    failed: 0,
                    problem: Some(error.to_string()),
                }),
            }
        }
    };
    let during = settings.during_game().await;
    let put_away = AtomicBool::new(false);
    let shown = Mutex::new(None);
    let on_window = || {
        match during.while_playing {
            WhilePlaying::Open => {}
            WhilePlaying::Minimised => window::minimize_main(&app),
            WhilePlaying::Closed => window::hide_main(&app),
        }
        put_away.store(
            during.while_playing != WhilePlaying::Open,
            Ordering::Relaxed,
        );
        let modpack = shown_modpack(&instance);
        let playing = presence.play(Activity::playing(&modpack, server.as_deref()));
        *shown.lock().unwrap_or_else(PoisonError::into_inner) = Some(playing);
    };
    let around = Around {
        before: || saves.worlds_before(&instance),
        after: after_exit,
    };
    let exit = game
        .play_when(
            &instance, &profile, player, quick_play, allowed, on_window, around,
        )
        .await;
    drop(shown);
    let ended_well = matches!(&exit, Ok(exit) if !exit.has_crashed());
    let back = settings.during_game().await.back_after_game;
    let stays_away = ended_well && (quiet.unwrap_or(false) || !back);
    let was_in_front = notify::is_in_front(&app);
    if put_away.load(Ordering::Relaxed) {
        match during.while_playing {
            WhilePlaying::Closed if ended_well && window::is_main_hidden(&app) => {
                log::info!("the launcher closes with the game");
                app.exit(0);
            }
            WhilePlaying::Minimised if stays_away => {}
            _ => window::show_main(&app),
        }
    }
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
