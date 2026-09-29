use launcher_auth::{Auth, AuthFailure, KeyringStore, Profile};
use launcher_core::config::{self, LauncherInfo};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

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

pub fn run() {
    let auth = Auth::new(
        config::msa_client_id(),
        KeyringStore::new(config::channel()),
    )
    .expect("error while creating the HTTP client");

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(auth)
        .invoke_handler(tauri::generate_handler![
            launcher_info,
            auth_restore,
            auth_sign_in,
            auth_cancel_sign_in,
            auth_sign_out
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
