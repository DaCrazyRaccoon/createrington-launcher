use launcher_install::Layout;
use tauri::{AppHandle, Manager, WebviewWindow};

const MAIN_WINDOW: &str = "main";

pub fn layout(app: &AppHandle) -> tauri::Result<Layout> {
    Ok(Layout::new(app.path().app_local_data_dir()?))
}

pub fn main(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN_WINDOW)
}

pub fn show_main(app: &AppHandle) {
    let Some(window) = main(app) else {
        return;
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

pub fn minimize_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.minimize();
    }
}
