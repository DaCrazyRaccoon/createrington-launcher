use std::{
    path::PathBuf,
    sync::{Mutex, PoisonError},
};

use launcher_core::launch::LaunchRequest;
use launcher_install::{InstanceId, Instances};
use launcher_saves::Saves;
use launcher_servers::ServerAddress;
use launcher_shortcuts::{Icons, Shortcut, ShortcutError, ShortcutFailure, EXTENSION};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::oneshot;

use crate::window;

pub(crate) const LAUNCH_EVENT: &str = "launch-request";

pub(crate) struct PendingLaunch(Mutex<Option<LaunchRequest>>);

impl PendingLaunch {
    pub(crate) fn new(request: Option<LaunchRequest>) -> Self {
        Self(Mutex::new(request))
    }

    pub(crate) fn put(&self, request: LaunchRequest) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(request);
    }

    fn take(&self) -> Option<LaunchRequest> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

#[tauri::command]
pub(crate) fn launch_request_take(pending: State<'_, PendingLaunch>) -> Option<LaunchRequest> {
    pending.take()
}

async fn pick_place(app: &AppHandle, name: &str) -> Option<PathBuf> {
    let extension = EXTENSION?;
    let file_name = launcher_shortcuts::file_name(name)?;
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Create shortcut")
        .set_file_name(file_name)
        .add_filter("Shortcut", &[extension]);
    if let Ok(desktop) = app.path().desktop_dir() {
        dialog = dialog.set_directory(desktop);
    }
    if let Some(main) = window::main(app) {
        dialog = dialog.set_parent(&main);
    }
    let (sender, receiver) = oneshot::channel();
    dialog.save_file(move |picked| {
        let _ = sender.send(picked);
    });
    receiver.await.ok()??.into_path().ok()
}

#[cfg(target_os = "linux")]
async fn launcher_icon(app: &AppHandle) -> Option<PathBuf> {
    const BUNDLED_ICON: &[u8] = include_bytes!("../../icons/icon.png");
    match app.state::<Icons>().bundled(BUNDLED_ICON).await {
        Ok(icon) => Some(icon),
        Err(error) => {
            log::warn!("the shortcut has no icon: {error}");
            None
        }
    }
}

#[cfg(not(target_os = "linux"))]
async fn launcher_icon(_app: &AppHandle) -> Option<PathBuf> {
    None
}

#[tauri::command]
pub(crate) async fn shortcut_create(
    instance: InstanceId,
    server: Option<String>,
    world: Option<String>,
    name: String,
    app: AppHandle,
    instances: State<'_, Instances>,
) -> Result<Option<String>, ShortcutFailure> {
    let found = instances.find(&instance).await?;
    found.usable()?;
    if server.is_some() && world.is_some() {
        return Err(ShortcutError::ServerAndWorld.into());
    }
    let server = server
        .map(|server| ServerAddress::parse(&server).map(|address| address.to_string()))
        .transpose()
        .map_err(|_| ShortcutError::Server)?;
    if let Some(world) = &world {
        app.state::<Saves>()
            .world(&found, world)
            .await
            .map_err(|_| ShortcutError::World)?;
    }
    if EXTENSION.is_none() {
        return Err(ShortcutError::Unsupported.into());
    }
    let program = launcher_shortcuts::program()?;
    let Some(path) = pick_place(&app, &name).await else {
        return Ok(None);
    };
    let icon_url = found
        .project
        .as_ref()
        .and_then(|project| project.icon_url.as_deref());
    let icon = match icon_url {
        Some(url) => match app.state::<Icons>().icon(&instance.to_string(), url).await {
            Ok(icon) => Some(icon),
            Err(error) => {
                log::warn!("the shortcut shows the launcher's icon: {error}");
                None
            }
        },
        None => None,
    };
    let icon = match icon {
        Some(icon) => Some(icon),
        None => launcher_icon(&app).await,
    };
    let description = match (&server, &world) {
        (Some(_), _) => format!("Join {name} in {}", found.name),
        (None, Some(_)) => format!("Play {name} in {}", found.name),
        (None, None) => format!("Play {}", found.name),
    };
    let request = LaunchRequest {
        instance: instance.to_string(),
        server,
        world,
    };
    let shortcut = Shortcut {
        program,
        arguments: request.args(),
        name: name.clone(),
        description,
        icon,
    };
    let written = launcher_shortcuts::write(shortcut, path).await?;
    log::info!("shortcut to {instance} written at {}", written.display());
    let shown = written
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned());
    Ok(Some(shown.unwrap_or(name)))
}
