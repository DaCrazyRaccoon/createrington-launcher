use launcher_game::InterfaceScale;
use launcher_install::Layout;
use tauri::{AppHandle, LogicalSize, Manager, WebviewWindow};

const MAIN_WINDOW: &str = "main";

pub fn fit_scale(window: &WebviewWindow, scale: InterfaceScale) -> tauri::Result<bool> {
    let factor = scale.factor();
    window.set_zoom(factor)?;
    let Some(config) = window
        .config()
        .app
        .windows
        .iter()
        .find(|config| config.label == window.label())
    else {
        return Ok(false);
    };
    let grown = factor.max(1.0);
    let mut least = LogicalSize::new(
        config.min_width.unwrap_or_default() * grown,
        config.min_height.unwrap_or_default() * grown,
    );
    if let Some(monitor) = window.current_monitor()? {
        let room = monitor
            .work_area()
            .size
            .to_logical::<f64>(monitor.scale_factor());
        least.width = least.width.min(room.width);
        least.height = least.height.min(room.height);
    }
    window.set_min_size(Some(least))?;
    if window.is_maximized()? {
        return Ok(false);
    }
    let now = window
        .inner_size()?
        .to_logical::<f64>(window.scale_factor()?);
    if now.width >= least.width && now.height >= least.height {
        return Ok(false);
    }
    window.set_size(LogicalSize::new(
        now.width.max(least.width),
        now.height.max(least.height),
    ))?;
    Ok(true)
}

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
