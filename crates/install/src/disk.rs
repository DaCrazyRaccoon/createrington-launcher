use std::{io, path::Path};

/// The bytes the launcher may still write on the drive that holds `path`. The folder itself need not exist yet.
#[cfg(windows)]
pub(crate) fn free_space(path: &Path) -> io::Result<u64> {
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let folder = path
        .ancestors()
        .find(|folder| folder.is_dir())
        .ok_or(io::ErrorKind::NotFound)?;
    let name: Vec<u16> = folder.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: `name` ends with a zero and lives through the call, `free` takes the one answer that is asked for, the other two may be null.
    let known = unsafe {
        GetDiskFreeSpaceExW(
            name.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if known == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(free)
}

/// Not known on this system: the launcher installs without the check.
#[cfg(not(windows))]
pub(crate) fn free_space(_path: &Path) -> io::Result<u64> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Whether a write failed because the drive has no room left.
pub(crate) fn is_full(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn free_space_is_known_for_a_folder_that_does_not_exist_yet() {
        let folder = crate::testing::scratch_dir("disk-free");
        let free = free_space(&folder).unwrap();
        assert!(free > 0);
        assert!(free_space(&folder.join("not/there/yet")).unwrap() > 0);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn only_a_drive_without_room_counts_as_full() {
        assert!(is_full(&io::ErrorKind::StorageFull.into()));
        assert!(is_full(&io::ErrorKind::QuotaExceeded.into()));
        assert!(!is_full(&io::ErrorKind::PermissionDenied.into()));
        assert!(!is_full(&io::Error::other("anything else")));
    }

    #[cfg(windows)]
    #[test]
    fn full_drive_as_windows_reports_it_counts_as_full() {
        const ERROR_HANDLE_DISK_FULL: i32 = 39;
        const ERROR_DISK_FULL: i32 = 112;
        assert!(is_full(&io::Error::from_raw_os_error(ERROR_DISK_FULL)));
        assert!(is_full(&io::Error::from_raw_os_error(
            ERROR_HANDLE_DISK_FULL
        )));
    }
}
