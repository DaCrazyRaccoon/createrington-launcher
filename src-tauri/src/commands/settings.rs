use launcher_game::{
    Game, GameFailure, InstanceOptions, JvmContext, LastView, LauncherChange, LauncherValues,
    OptionsChange, Overrides,
};
use launcher_install::{
    Installers, Instance, InstanceId, Instances, LaunchProfile, ParallelDownloads,
};
use launcher_presence::Presence;
use tauri::State;

use super::usable_instance;

struct Context {
    profile: Option<LaunchProfile>,
    others: Vec<Instance>,
}

impl Context {
    async fn of(instance: &Instance, instances: &Instances, installers: &Installers) -> Self {
        let profile = installers.of(instance).profile().await.ok();
        let others = instances.list().await.unwrap_or_default();
        Self { profile, others }
    }

    fn as_ref(&self) -> JvmContext<'_> {
        JvmContext {
            profile: self.profile.as_ref(),
            others: &self.others,
        }
    }
}

#[tauri::command]
pub async fn launcher_settings_get(game: State<'_, Game>) -> Result<LauncherValues, GameFailure> {
    Ok(game.launcher_settings().await)
}

#[tauri::command]
pub async fn launcher_settings_save(
    change: LauncherChange,
    game: State<'_, Game>,
    presence: State<'_, Presence>,
    installers: State<'_, Installers>,
) -> Result<LauncherValues, GameFailure> {
    let switches = change.discord_presence.is_some();
    let downloads = change.parallel_downloads.is_some();
    let saving = game.save_launcher_settings(change);
    let saved = match switches {
        true => {
            presence
                .switch_after(saving, |saved| saved.discord_presence)
                .await?
        }
        false => saving.await?,
    };
    if downloads {
        installers.set_parallel_downloads(ParallelDownloads::nearest(
            saved.parallel_downloads.count.into(),
        ));
    }
    Ok(saved)
}

#[tauri::command]
pub async fn launcher_overrides_get(
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<Overrides, GameFailure> {
    let all = instances.list().await.unwrap_or_default();
    Ok(game.overrides(&all).await)
}

#[tauri::command]
pub async fn options_get(
    instance: InstanceId,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<InstanceOptions, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    let context = Context::of(&instance, &instances, &installers).await;
    Ok(game.options(&instance, context.as_ref()).await)
}

#[tauri::command]
pub async fn options_save(
    instance: InstanceId,
    change: OptionsChange,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<InstanceOptions, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    let context = Context::of(&instance, &instances, &installers).await;
    Ok(game
        .save_options(&instance, context.as_ref(), change)
        .await?)
}

#[tauri::command]
pub async fn view_last_get(game: State<'_, Game>) -> Result<LastView, GameFailure> {
    Ok(game.last_view().await)
}

#[tauri::command]
pub async fn view_last_set(view: LastView, game: State<'_, Game>) -> Result<(), GameFailure> {
    Ok(game.set_last_view(view).await?)
}
