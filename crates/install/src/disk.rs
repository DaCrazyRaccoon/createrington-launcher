use std::{io, path::Path};

/// Every byte at `path`: a file's own, or everything under a folder, links not followed. Nothing for what is not there.
pub(crate) fn size_of(path: &Path) -> u64 {
    let Ok(found) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if !found.is_dir() {
        return found.len();
    }
    std::fs::read_dir(path).map_or(0, |entries| {
        entries.flatten().map(|entry| size_of(&entry.path())).sum()
    })
}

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

/// The bytes the launcher may still write on the file system that holds `path`. The folder itself need not exist yet.
#[cfg(unix)]
pub(crate) fn free_space(path: &Path) -> io::Result<u64> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};

    let folder = path
        .ancestors()
        .find(|folder| folder.is_dir())
        .ok_or(io::ErrorKind::NotFound)?;
    let name = CString::new(folder.as_os_str().as_bytes())
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    // SAFETY: the structure is plain data that the call fills in.
    let mut stats: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `name` ends with a zero and lives through the call, and `stats` is a live structure of the type the call writes.
    if unsafe { libc::statvfs(name.as_ptr(), &mut stats) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(stats.f_bavail as u64 * stats.f_frsize as u64)
}

/// Not known on this system: the launcher installs without the check.
#[cfg(not(any(windows, unix)))]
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

    #[cfg(any(windows, unix))]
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
