use launcher_auth::{Account, Accounts, Auth, AuthError, AuthFailure, Profile, SignInStep};
use launcher_core::startup::{Restored, Startup};
use launcher_install::Installers;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
pub(crate) async fn auth_restore(
    auth: State<'_, Auth>,
    startup: State<'_, Startup>,
) -> Result<Option<Profile>, AuthFailure> {
    let restored = auth.restore().await;
    startup.session_restored(match &restored {
        Ok(Some(_)) => Restored::SignedIn,
        Ok(None) => Restored::SignedOut,
        Err(_) => Restored::Failed,
    });
    Ok(restored?)
}

#[tauri::command]
pub(crate) async fn auth_sign_in(
    app: AppHandle,
    auth: State<'_, Auth>,
) -> Result<Profile, AuthFailure> {
    let open_browser = |url: &str| {
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|error| error.to_string())
    };
    Ok(auth.sign_in(open_browser).await?)
}

#[tauri::command]
pub(crate) fn auth_step(auth: State<'_, Auth>) -> Option<SignInStep> {
    auth.step()
}

#[tauri::command]
pub(crate) fn auth_cancel_sign_in(auth: State<'_, Auth>) {
    auth.cancel_sign_in();
}

#[tauri::command]
pub(crate) async fn auth_sign_out(
    account: Option<String>,
    auth: State<'_, Auth>,
    installers: State<'_, Installers>,
) -> Result<Option<Profile>, AuthFailure> {
    if auth.accounts().hands_over(account.as_deref()) && !installers.running().is_empty() {
        return Err(AuthError::Downloading.into());
    }
    Ok(auth.sign_out(account.as_deref()).await?)
}

#[tauri::command]
pub(crate) async fn auth_switch(
    account: String,
    auth: State<'_, Auth>,
    installers: State<'_, Installers>,
) -> Result<Profile, AuthFailure> {
    if !installers.running().is_empty() {
        return Err(AuthError::Downloading.into());
    }
    Ok(auth.switch(&account).await?)
}

#[tauri::command]
pub(crate) fn auth_accounts(auth: State<'_, Auth>) -> Accounts {
    auth.accounts()
}

#[tauri::command]
pub(crate) fn auth_ran_out(auth: State<'_, Auth>) -> Vec<Account> {
    auth.take_ran_out()
}
