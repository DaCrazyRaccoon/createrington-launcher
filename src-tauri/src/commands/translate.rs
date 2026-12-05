use std::sync::Arc;

use launcher_game::Settings;
use tauri::{AppHandle, State};

use crate::{
    error::{ShellError, ShellFailure},
    window,
};

#[tauri::command]
pub(crate) async fn translate_open(
    app: AppHandle,
    settings: State<'_, Arc<Settings>>,
) -> Result<(), ShellFailure> {
    let start = settings.start_settings().await;
    window::open_translate(&app, start.window, &start.language).map_err(ShellError::from)?;
    Ok(())
}
