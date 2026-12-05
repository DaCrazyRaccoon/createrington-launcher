#[cfg(windows)]
pub(crate) fn has_window(processes: &[u32]) -> bool {
    use windows_sys::Win32::{
        Foundation::{BOOL, HWND, LPARAM},
        UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible},
    };

    struct Search<'a> {
        processes: &'a [u32],
        found: bool,
    }

    unsafe extern "system" fn visit(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: `search` is the pointer to the `Search` below, which outlives the enumeration.
        let search = unsafe { &mut *(search as *mut Search<'_>) };
        let mut owner = 0;
        // SAFETY: `window` comes from the enumeration and `owner` is a live u32.
        let visible = unsafe {
            GetWindowThreadProcessId(window, &mut owner);
            IsWindowVisible(window) != 0
        };
        if visible && search.processes.contains(&owner) {
            search.found = true;
            return 0;
        }
        1
    }

    let mut search = Search {
        processes,
        found: false,
    };
    // SAFETY: `visit` only reads the pointer during this call, while `search` is alive.
    unsafe { EnumWindows(Some(visit), &mut search as *mut Search as LPARAM) };
    search.found
}

#[cfg(target_os = "linux")]
pub(crate) fn has_window(processes: &[u32]) -> bool {
    processes.iter().any(|process| {
        std::fs::read_to_string(format!("/proc/{process}/maps")).is_ok_and(|maps| {
            maps.lines()
                .any(|line| WINDOW_LIBRARIES.iter().any(|name| line.contains(name)))
        })
    })
}

// Minecraft maps these once it opens its window: a library it maps earlier would count as the window.
#[cfg(target_os = "linux")]
const WINDOW_LIBRARIES: [&str; 2] = ["libglfw", "liblwjgl_opengl"];

#[cfg(not(any(windows, target_os = "linux")))]
pub(crate) fn has_window(_processes: &[u32]) -> bool {
    true
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use super::*;

    #[test]
    fn process_that_does_not_exist_has_no_window() {
        assert!(!has_window(&[u32::MAX - 1]));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn process_without_a_game_window_has_none() {
        assert!(!has_window(&[std::process::id()]));
    }
}
