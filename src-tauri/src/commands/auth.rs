use launcher_auth::{Auth, AuthFailure, Profile, SignInStep};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
pub async fn auth_restore(auth: State<'_, Auth>) -> Result<Option<Profile>, AuthFailure> {
    Ok(auth.restore().await?)
}

#[tauri::command]
pub async fn auth_sign_in(app: AppHandle, auth: State<'_, Auth>) -> Result<Profile, AuthFailure> {
    let open_browser = |url: &str| {
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|error| error.to_string())
    };
    Ok(auth.sign_in(open_browser).await?)
}

#[tauri::command]
pub fn auth_step(auth: State<'_, Auth>) -> Option<SignInStep> {
    auth.step()
}

#[tauri::command]
pub fn auth_cancel_sign_in(auth: State<'_, Auth>) {
    auth.cancel_sign_in();
}

#[tauri::command]
pub async fn auth_sign_out(auth: State<'_, Auth>) -> Result<(), AuthFailure> {
    Ok(auth.sign_out().await?)
}
