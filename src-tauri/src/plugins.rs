use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use launcher_auth::Membership;
use launcher_core::{
    crash::CrashNote,
    instance::{self, Claim},
    launch::LaunchRequest,
};
use tauri::{plugin::TauriPlugin, AppHandle, Emitter, Manager, Wry};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

use crate::{
    commands::shortcuts::{PendingLaunch, LAUNCH_EVENT},
    window,
};

const LOG_FILE_NAME: &str = "launcher";
const LOG_FILE_MAX_BYTES: u128 = 5_000_000;
const LOG_FILES_KEPT: usize = 5;
const OWN_TARGETS: [&str; 2] = ["launcher_", "createrington_launcher"];
const ACCEPT_RETRY_DELAY: Duration = Duration::from_secs(1);
const MEMBERSHIP_EVENT: &str = "membership";

static VERBOSE: AtomicBool = AtomicBool::new(false);
static CRASH_NOTE: OnceLock<CrashNote> = OnceLock::new();

fn is_written(level: log::Level, target: &str, verbose: bool) -> bool {
    level <= log::Level::Info
        || (verbose
            && level == log::Level::Debug
            && OWN_TARGETS.iter().any(|own| target.starts_with(own)))
}

pub(crate) fn set_verbose(on: bool) {
    if VERBOSE.swap(on, Ordering::Relaxed) != on {
        log::info!("verbose logging is {}", if on { "on" } else { "off" });
    }
}

pub(crate) fn log() -> TauriPlugin<Wry> {
    let file = TargetKind::LogDir {
        file_name: Some(LOG_FILE_NAME.into()),
    };
    tauri_plugin_log::Builder::new()
        .targets([Target::new(TargetKind::Stdout), Target::new(file)])
        .level(log::LevelFilter::Debug)
        .filter(|metadata| {
            is_written(
                metadata.level(),
                metadata.target(),
                VERBOSE.load(Ordering::Relaxed),
            )
        })
        .max_file_size(LOG_FILE_MAX_BYTES)
        .rotation_strategy(RotationStrategy::KeepSome(LOG_FILES_KEPT))
        .timezone_strategy(TimezoneStrategy::UseUtc)
        .build()
}

pub(crate) fn launch_args() -> Vec<String> {
    std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

fn launch_again(app: &AppHandle, args: Vec<String>) {
    match LaunchRequest::from_args(args) {
        Some(request) => {
            log::info!(
                "launcher started again by a shortcut to {}",
                request.instance
            );
            app.state::<PendingLaunch>().put(request);
            if let Err(error) = app.emit(LAUNCH_EVENT, ()) {
                log::warn!("the window could not be told about the shortcut: {error}");
                window::show_main(app);
            }
        }
        None => {
            log::info!("launcher started again, showing the open window");
            window::show_main(app);
        }
    }
}

pub(crate) fn single_instance() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::new("single-instance")
        .setup(|app, _| {
            match instance::claim(&window::layout(app)?.data(), &launch_args()) {
                Ok(Claim::First(running)) => {
                    let app = app.clone();
                    std::thread::spawn(move || loop {
                        match running.wait_for_second() {
                            Ok(args) => launch_again(&app, args),
                            Err(error) => {
                                log::warn!("could not accept a second launcher: {error}");
                                std::thread::sleep(ACCEPT_RETRY_DELAY);
                            }
                        }
                    });
                }
                Ok(Claim::Second { notified }) => {
                    if notified {
                        log::info!("launcher is already running, leaving it to the open window");
                    } else {
                        log::warn!("launcher is already running but could not be reached");
                    }
                    app.cleanup_before_exit();
                    std::process::exit(0);
                }
                Err(error) => log::warn!("could not check for a running launcher: {error}"),
            }
            Ok(())
        })
        .build()
}

pub(crate) async fn forward_membership(
    app: AppHandle,
    mut changes: tokio::sync::watch::Receiver<Option<Membership>>,
) {
    while changes.changed().await.is_ok() {
        let membership = *changes.borrow_and_update();
        if let Some(membership) = membership {
            if let Err(error) = app.emit(MEMBERSHIP_EVENT, membership) {
                log::warn!("the window could not be told about the membership: {error}");
            }
        }
    }
}

pub(crate) fn log_panics() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        log::error!("launcher crashed: {panic}");
        if let Some(note) = CRASH_NOTE.get() {
            let at = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| since.as_secs());
            if let Err(error) = note.record(&panic.to_string(), at) {
                log::error!("could not note the crash for the next start: {error}");
            }
        }
        default_hook(panic);
    }));
}

pub(crate) fn note_crashes(note: CrashNote) {
    if CRASH_NOTE.set(note).is_err() {
        log::warn!("crashes are already noted");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_lines_are_written_only_for_the_launcher_and_only_when_verbose() {
        use log::Level::{Debug, Info, Trace, Warn};

        assert!(is_written(Info, "reqwest::connect", false));
        assert!(is_written(Warn, "launcher_install::download", false));
        assert!(!is_written(Debug, "launcher_install::download", false));
        assert!(is_written(Debug, "launcher_install::download", true));
        assert!(is_written(Debug, "createrington_launcher::commands", true));
        assert!(!is_written(Debug, "reqwest::connect", true));
        assert!(!is_written(Trace, "launcher_install::download", true));
    }
}
