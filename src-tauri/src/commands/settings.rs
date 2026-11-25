use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

use launcher_core::causes::with_causes;
use launcher_game::{
    GameError, GameFailure, InstanceOptions, InterfaceScale, JvmContext, LastView, LauncherChange,
    LauncherValues, Opening, OptionsChange, Overrides, Settings,
};
use launcher_install::{
    InstallError, Installers, Instance, InstanceId, Instances, LaunchProfile, ParallelDownloads,
};
use launcher_presence::Presence;
use tauri::{State, WebviewWindow};

use super::{presence::presence_setting, usable_instance};
use crate::window;

struct Context {
    profile: Option<LaunchProfile>,
    others: Vec<Instance>,
}

impl Context {
    async fn of(
        instance: &Instance,
        instances: &Instances,
        installers: &Installers,
    ) -> Result<Self, GameError> {
        let profile = match installers.of(instance).profile().await {
            Ok(profile) => Some(profile),
            Err(InstallError::NotInstalled) => None,
            Err(error) => {
                log::warn!(
                    "how {} starts is not known, its options are shown without it: {}",
                    instance.name,
                    with_causes(&error)
                );
                None
            }
        };
        let others = instances.list().await?;
        Ok(Self { profile, others })
    }

    fn as_ref(&self) -> JvmContext<'_> {
        JvmContext {
            profile: self.profile.as_ref(),
            others: &self.others,
        }
    }
}

pub(crate) struct PendingSetAside(Mutex<Option<String>>);

impl PendingSetAside {
    pub(crate) fn new(kept: Option<&Path>) -> Self {
        let name = kept
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned());
        Self(Mutex::new(name))
    }
}

#[tauri::command]
pub(crate) fn settings_set_aside_take(pending: State<'_, PendingSetAside>) -> Option<String> {
    pending
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
}

#[tauri::command]
pub(crate) async fn launcher_settings_get(
    settings: State<'_, Arc<Settings>>,
) -> Result<LauncherValues, GameFailure> {
    Ok(settings.launcher_settings().await)
}

#[tauri::command]
pub(crate) async fn launcher_settings_save(
    change: LauncherChange,
    window: WebviewWindow,
    settings: State<'_, Arc<Settings>>,
    presence: State<'_, Presence>,
    installers: State<'_, Installers>,
) -> Result<LauncherValues, GameFailure> {
    let switches = change.preferences.discord_presence.is_some()
        || change.preferences.discord_shows_modpack.is_some()
        || change.preferences.discord_shows_server.is_some();
    let applied = Applied::of(&change);
    let saving = settings.save_launcher_settings(change);
    let saved = match switches {
        true => presence.switch_after(saving, presence_setting).await?,
        false => saving.await?,
    };
    apply(&saved, applied, &window, &installers);
    Ok(saved)
}

pub(super) struct Applied {
    downloads: bool,
    scales: bool,
    colours: bool,
    frames: bool,
}

impl Applied {
    pub(super) const ALL: Self = Self {
        downloads: true,
        scales: true,
        colours: true,
        frames: true,
    };

    fn of(change: &LauncherChange) -> Self {
        Self {
            downloads: change.parallel_downloads.is_some(),
            scales: change.interface_scale.is_some(),
            colours: change.preferences.theme.is_some(),
            frames: change.preferences.system_window_frame.is_some(),
        }
    }
}

pub(super) fn apply(
    saved: &LauncherValues,
    applied: Applied,
    window: &WebviewWindow,
    installers: &Installers,
) {
    if applied.downloads {
        installers.set_parallel_downloads(ParallelDownloads::nearest(
            saved.parallel_downloads.count.into(),
        ));
    }
    if applied.scales {
        let scale = InterfaceScale::nearest(saved.interface_scale.percent.into());
        if let Err(error) = window::fit_scale(window, scale) {
            log::warn!("could not scale the window: {error}");
        }
    }
    if applied.colours {
        if let Err(error) = window::paint_theme(window, saved.preferences.theme) {
            log::warn!("could not colour the window: {error}");
        }
    }
    crate::plugins::set_verbose(saved.preferences.verbose_logging);
    if applied.frames {
        if let Err(error) = window.set_decorations(saved.preferences.system_window_frame) {
            log::warn!("could not change the window frame: {error}");
        }
    }
}

#[tauri::command]
pub(crate) async fn launcher_overrides_get(
    instances: State<'_, Instances>,
    settings: State<'_, Arc<Settings>>,
) -> Result<Overrides, GameFailure> {
    let all = instances.list().await.map_err(GameError::from)?;
    Ok(settings.overrides(&all).await)
}

#[tauri::command]
pub(crate) async fn options_get(
    instance: InstanceId,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    settings: State<'_, Arc<Settings>>,
) -> Result<InstanceOptions, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    let context = Context::of(&instance, &instances, &installers).await?;
    Ok(settings.options(&instance, context.as_ref()).await)
}

#[tauri::command]
pub(crate) async fn options_save(
    instance: InstanceId,
    change: OptionsChange,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    settings: State<'_, Arc<Settings>>,
) -> Result<InstanceOptions, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    let context = Context::of(&instance, &instances, &installers).await?;
    Ok(settings
        .save_options(&instance, context.as_ref(), change)
        .await?)
}

#[tauri::command]
pub(crate) async fn view_opening_get(
    settings: State<'_, Arc<Settings>>,
) -> Result<Opening, GameFailure> {
    Ok(settings.opening().await)
}

#[tauri::command]
pub(crate) async fn view_last_set(
    view: LastView,
    settings: State<'_, Arc<Settings>>,
) -> Result<(), GameFailure> {
    Ok(settings.set_last_view(view).await?)
}
