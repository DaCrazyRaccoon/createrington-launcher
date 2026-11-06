use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, PoisonError,
    },
};

use launcher_auth::Auth;
use launcher_game::{
    Game, GameError, GameExit, GameFailure, GameFailureKind, LogShare, Player, Playtime, QuickPlay,
    WhilePlaying,
};
use launcher_install::{InstallFailure, Installers, InstanceId, Instances};
use launcher_presence::{Activity, Presence};
use launcher_saves::Saves;
use launcher_servers::ServerAddress;
use tauri::{AppHandle, Manager, State};

use super::{presence::shown_modpack, usable_instance};
use crate::window;

#[tauri::command]
pub async fn game_start(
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
    let at_rest = || {
        installers.game_allowed(&instance)?;
        match saves.is_changing(&instance.id) {
            true => Err(GameError::WorldInUse),
            false => Ok(()),
        }
    };
    at_rest()?;
    let player = Player::from(auth.player().await?);
    let installer = installers.of(&instance);
    let profile = installer.profile().await.map_err(GameError::from)?;
    let presence = app.state::<Presence>();
    let during = game.during_game().await;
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
    let exit = game
        .play_when(&instance, &profile, player, quick_play, at_rest, on_window)
        .await;
    drop(shown);
    let ended_well = matches!(&exit, Ok(exit) if !exit.crashed);
    let back = game.during_game().await.back_after_game;
    let stays_away = ended_well && (quiet.unwrap_or(false) || !back);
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
    Ok(exit?)
}

#[tauri::command]
pub fn game_status(instance: InstanceId, game: State<'_, Game>) -> bool {
    game.is_running(&instance)
}

#[tauri::command]
pub fn game_running(game: State<'_, Game>) -> Option<InstanceId> {
    game.running()
}

#[tauri::command]
pub fn game_stop(instance: InstanceId, game: State<'_, Game>) -> bool {
    game.stop(&instance)
}

#[tauri::command]
pub async fn game_last_played(
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<HashMap<InstanceId, u64>, InstallFailure> {
    let mut played = HashMap::new();
    for instance in instances.list().await? {
        if let Some(at) = game.last_played(&instance).await {
            played.insert(instance.id, at);
        }
    }
    Ok(played)
}

#[tauri::command]
pub async fn game_playtime(
    instance: InstanceId,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<Playtime, InstallFailure> {
    let instance = instances.find(&instance).await?;
    Ok(game.playtime(&instance).await)
}

#[tauri::command]
pub async fn log_share(
    instance: InstanceId,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
    share: State<'_, LogShare>,
) -> Result<String, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    Ok(game.share_log(&instance, &share).await?)
}
