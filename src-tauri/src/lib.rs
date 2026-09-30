use std::{sync::Mutex, time::Duration};

use launcher_auth::{Auth, AuthFailure, KeyringStore, Profile};
use launcher_core::config::{self, LauncherInfo};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::{Update, UpdaterExt};

const UPDATE_CHECK_TIMEOUT: Duration = Duration::from_secs(5);
const UPDATE_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Default)]
struct PendingUpdate(Mutex<Option<Update>>);

#[tauri::command]
fn launcher_info() -> LauncherInfo {
    config::launcher_info()
}

#[tauri::command]
async fn auth_restore(auth: State<'_, Auth>) -> Result<Option<Profile>, AuthFailure> {
    Ok(auth.restore().await?)
}

#[tauri::command]
async fn auth_sign_in(app: AppHandle, auth: State<'_, Auth>) -> Result<Profile, AuthFailure> {
    let open_browser = |url: &str| {
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|error| error.to_string())
    };
    Ok(auth.sign_in(open_browser).await?)
}

#[tauri::command]
fn auth_cancel_sign_in(auth: State<'_, Auth>) {
    auth.cancel_sign_in();
}

#[tauri::command]
async fn auth_sign_out(auth: State<'_, Auth>) -> Result<(), AuthFailure> {
    Ok(auth.sign_out().await?)
}

#[tauri::command]
async fn update_check(app: AppHandle) -> Option<String> {
    let source = config::update_source()?;
    let updater = app
        .updater_builder()
        .endpoints(vec![source.endpoint.parse().ok()?])
        .ok()?
        .timeout(UPDATE_CHECK_TIMEOUT)
        .build()
        .ok()?;
    let mut update = updater.check().await.ok()??;
    update.timeout = Some(UPDATE_DOWNLOAD_TIMEOUT);
    let version = update.version.clone();
    *app.state::<PendingUpdate>().0.lock().ok()? = Some(update);
    Some(version)
}

#[tauri::command]
async fn update_install(app: AppHandle) -> Result<(), String> {
    let update = app
        .state::<PendingUpdate>()
        .0
        .lock()
        .ok()
        .and_then(|pending| pending.clone())
        .ok_or("No update is waiting to be installed")?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|error| error.to_string())?;
    app.restart()
}

pub fn run() {
    let auth = Auth::new(
        config::msa_client_id(),
        KeyringStore::new(config::channel()),
    )
    .expect("error while creating the HTTP client");

    let mut builder = tauri::Builder::default().plugin(tauri_plugin_opener::init());
    if let Some(source) = config::update_source() {
        builder = builder.plugin(
            tauri_plugin_updater::Builder::new()
                .pubkey(source.public_key)
                .build(),
        );
    }

    builder
        .manage(auth)
        .manage(PendingUpdate::default())
        .invoke_handler(tauri::generate_handler![
            launcher_info,
            auth_restore,
            auth_sign_in,
            auth_cancel_sign_in,
            auth_sign_out,
            update_check,
            update_install
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
