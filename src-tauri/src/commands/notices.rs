use launcher_game::Notice;
use tauri::AppHandle;

use crate::notify;

#[tauri::command]
pub(crate) async fn notice_desktop(notice: Notice, body: String, app: AppHandle) {
    notify::show(&app, notice, &body).await;
}
