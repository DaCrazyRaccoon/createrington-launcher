mod download;
mod hash;
mod layout;
mod lock;
pub mod marker;
mod progress;

pub use download::{Download, DownloadError, Downloader};
pub use hash::{InvalidSha1, Sha1};
pub use layout::Layout;
pub use lock::SharedLock;
pub use progress::{Progress, ProgressSnapshot};

#[cfg(test)]
pub(crate) mod testing {
    use std::path::PathBuf;

    pub(crate) fn scratch_dir(test: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("launcher-install-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
