use std::sync::{Mutex, PoisonError};

use launcher_game::{AfterGame, Game, InterfaceScale, Language, Theme, WhilePlaying};
use launcher_install::Layout;
use tauri::{window::Color, AppHandle, LogicalSize, Manager, WebviewWindow};

const MAIN_WINDOW: &str = "main";
const DARK_BACKGROUND: Color = Color(15, 15, 19, 255);
const OLED_BACKGROUND: Color = Color(0, 0, 0, 255);
const LIGHT_BACKGROUND: Color = Color(244, 244, 246, 255);

/// Whether the player closed the window during the run that is going on. Never locked on the main thread: `settle_after_game` holds it while it asks the window whether it is hidden, and only the main thread answers that.
#[derive(Default)]
pub(crate) struct ClosedWhilePlaying(Mutex<bool>);

pub(crate) struct WindowAfterGame {
    pub closed_by_player: bool,
    pub still_hidden: bool,
}

fn choice_of(theme: Theme) -> &'static str {
    match theme {
        Theme::Dark => "dark",
        Theme::Oled => "oled",
        Theme::Light => "light",
        Theme::System => "system",
    }
}

/// What the page is told before any of its scripts run: its colours, its frame and its language.
pub(crate) fn start_script(theme: Theme, system_frame: bool, language: &Language) -> String {
    let choice = choice_of(theme);
    let language = language.code();
    format!(
        r#"(() => {{
  const choice = "{choice}";
  const oled = choice === "oled";
  const dark = choice === "dark" || oled || (choice === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
  const mark = (root) => {{
    root.classList.toggle("dark", dark);
    root.classList.toggle("oled", oled);
    root.dataset.themeChoice = choice;
    root.dataset.systemFrame = "{system_frame}";
    root.dataset.language = "{language}";
    root.lang = "{language}";
  }};
  if (document.documentElement) {{
    mark(document.documentElement);
    return;
  }}
  new MutationObserver((_, observer) => {{
    if (!document.documentElement) return;
    mark(document.documentElement);
    observer.disconnect();
  }}).observe(document, {{ childList: true }});
}})();"#
    )
}

pub(crate) fn paint_theme(window: &WebviewWindow, theme: Theme) -> tauri::Result<()> {
    let color = match theme {
        Theme::Dark => DARK_BACKGROUND,
        Theme::Oled => OLED_BACKGROUND,
        Theme::Light => LIGHT_BACKGROUND,
        Theme::System if matches!(window.theme(), Ok(tauri::Theme::Light)) => LIGHT_BACKGROUND,
        Theme::System => DARK_BACKGROUND,
    };
    window.set_background_color(Some(color))
}

pub(crate) fn fit_scale(window: &WebviewWindow, scale: InterfaceScale) -> tauri::Result<bool> {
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

pub(crate) fn layout(app: &AppHandle) -> tauri::Result<Layout> {
    Ok(Layout::new(app.path().app_local_data_dir()?))
}

pub(crate) fn main(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN_WINDOW)
}

pub(crate) fn show_main(app: &AppHandle) {
    let Some(window) = main(app) else {
        return;
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

pub(crate) fn put_away(app: &AppHandle, how: WhilePlaying) -> bool {
    let Some(window) = main(app) else {
        return false;
    };
    let _ = match how {
        WhilePlaying::Open => return false,
        WhilePlaying::Minimised => window.minimize(),
        WhilePlaying::Closed => window.hide(),
    };
    true
}

pub(crate) fn hide_for_game(app: &AppHandle) -> bool {
    let closed = app.state::<ClosedWhilePlaying>();
    let mut closed = closed.0.lock().unwrap_or_else(PoisonError::into_inner);
    if !app.state::<Game>().is_any_running() {
        return false;
    }
    let hidden = main(app).is_some_and(|window| window.hide().is_ok());
    if hidden {
        *closed = true;
        log::info!(
            "the window was closed while the game runs, the launcher stays until the run is over"
        );
    }
    hidden
}

pub(crate) fn settle_after_game(app: &AppHandle, after: impl FnOnce(WindowAfterGame) -> AfterGame) {
    let closed = app.state::<ClosedWhilePlaying>();
    let mut closed = closed.0.lock().unwrap_or_else(PoisonError::into_inner);
    let window = WindowAfterGame {
        closed_by_player: std::mem::take(&mut *closed),
        still_hidden: is_main_hidden(app),
    };
    match after(window) {
        AfterGame::Stay => {}
        AfterGame::Show => show_main(app),
        AfterGame::Quit => {
            log::info!("the launcher closes with the game");
            app.exit(0);
        }
    }
}

fn is_main_hidden(app: &AppHandle) -> bool {
    main(app)
        .and_then(|window| window.is_visible().ok())
        .is_some_and(|visible| !visible)
}

#[cfg(translate)]
const TRANSLATE_WINDOW: &str = "translate";
#[cfg(translate)]
const TRANSLATE_PAGE: &str = "translate.html";
#[cfg(translate)]
const TRANSLATE_SIZE: (f64, f64) = (480.0, 716.0);
#[cfg(translate)]
const TRANSLATE_LEAST: (f64, f64) = (400.0, 480.0);
#[cfg(translate)]
const GAP_TO_MAIN: i32 = 8;
#[cfg(translate)]
static TRANSLATE_ALLOWED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Opens the translate window next to the main one, or brings it to the front when it is open.
#[cfg(translate)]
pub(crate) fn open_translate(
    app: &AppHandle,
    settings: launcher_game::WindowSettings,
    language: &Language,
) -> tauri::Result<()> {
    if let Some(window) = translate(app) {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    // Added when the window is first asked for, not at every start: a launcher nobody translates in pays nothing for it.
    if !TRANSLATE_ALLOWED.load(std::sync::atomic::Ordering::Acquire) {
        app.add_capability(include_str!("../translate-capability.json"))?;
        TRANSLATE_ALLOWED.store(true, std::sync::atomic::Ordering::Release);
    }
    let frame = settings.system_window_frame;
    let window = tauri::WebviewWindowBuilder::new(
        app,
        TRANSLATE_WINDOW,
        tauri::WebviewUrl::App(TRANSLATE_PAGE.into()),
    )
    .title("Translate the launcher")
    .inner_size(TRANSLATE_SIZE.0, TRANSLATE_SIZE.1)
    .min_inner_size(TRANSLATE_LEAST.0, TRANSLATE_LEAST.1)
    // One process has one web folder: with another one the window is refused.
    .data_directory(layout(app)?.webview())
    .initialization_script(start_script(settings.theme, frame, language))
    .decorations(frame)
    .shadow(true)
    .visible(false)
    .build()?;
    paint_theme(&window, settings.theme)?;
    window.set_zoom(settings.interface_scale.factor())?;
    if let Err(error) = put_beside_main(app, &window) {
        log::warn!("could not place the translate window: {error}");
    }
    window.show()
}

#[cfg(translate)]
fn put_beside_main(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<()> {
    let Some(main) = main(app) else {
        return Ok(());
    };
    let Some(monitor) = main.current_monitor()? else {
        return Ok(());
    };
    let width = |size: tauri::PhysicalSize<u32>| i32::try_from(size.width).unwrap_or(i32::MAX);
    let at = main.outer_position()?;
    let own = width(window.outer_size()?);
    let area = monitor.work_area();
    let start = area.position.x;
    let end = start.saturating_add(width(area.size));
    let right_of_main =
        at.x.saturating_add(width(main.outer_size()?))
            .saturating_add(GAP_TO_MAIN);
    let x = right_of_main.min(end.saturating_sub(own)).max(start);
    window.set_position(tauri::PhysicalPosition::new(x, at.y))
}

#[cfg(translate)]
pub(crate) fn translate(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(TRANSLATE_WINDOW)
}

/// The translate window goes with the main one: left open it would keep the launcher running with nothing to translate.
#[cfg(translate)]
pub(crate) fn close_translate(app: &AppHandle) {
    if let Some(window) = translate(app) {
        let _ = window.destroy();
    }
}
