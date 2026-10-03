#[cfg(windows)]
pub(crate) fn has_window(process: u32) -> bool {
    use windows_sys::Win32::{
        Foundation::{BOOL, HWND, LPARAM},
        UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible},
    };

    struct Search {
        process: u32,
        found: bool,
    }

    unsafe extern "system" fn visit(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: `search` is the pointer to the `Search` below, which outlives the enumeration.
        let search = unsafe { &mut *(search as *mut Search) };
        let mut owner = 0;
        // SAFETY: `window` comes from the enumeration and `owner` is a live u32.
        let visible = unsafe {
            GetWindowThreadProcessId(window, &mut owner);
            IsWindowVisible(window) != 0
        };
        if owner == search.process && visible {
            search.found = true;
            return 0;
        }
        1
    }

    let mut search = Search {
        process,
        found: false,
    };
    // SAFETY: `visit` only reads the pointer during this call, while `search` is alive.
    unsafe { EnumWindows(Some(visit), &mut search as *mut Search as LPARAM) };
    search.found
}

#[cfg(not(windows))]
pub(crate) fn has_window(_process: u32) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn process_that_does_not_exist_has_no_window() {
        assert!(!has_window(u32::MAX - 1));
    }
}
