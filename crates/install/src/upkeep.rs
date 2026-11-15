use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::{download::PART_SUFFIX, error::InstallError, installers::Shared, java, layout::Layout};

const WEBVIEW_MARKER: &str = "webview.clear";
const SQLITE_SIDE_FILES: [&str; 2] = ["-wal", "-shm"];
const SKIPPED_FOLDERS: [&str; 1] = ["saves"];

/// What the cache holds, in bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct CacheUsage {
    /// What the app and the content sites said about projects.
    pub projects: u64,
    /// The web cache of the window: pictures from the content sites, mostly.
    pub webview: u64,
    /// Downloads an interrupted install left behind.
    pub leftovers: u64,
    /// What the launcher made of the player's own files: the thumbnails of screenshots and schematics, and what the schematic viewer draws them from.
    pub previews: u64,
    /// The four together.
    pub total: u64,
    /// Whether the web cache is already due to go when the launcher starts next.
    pub webview_clearing: bool,
}

pub(crate) async fn usage(layout: &Layout) -> CacheUsage {
    let layout = layout.clone();
    tokio::task::spawn_blocking(move || measure(&layout))
        .await
        .unwrap_or_default()
}

fn measure(layout: &Layout) -> CacheUsage {
    let projects = sqlite_size(&layout.projects());
    let webview = folder_size(&layout.webview());
    let leftovers = leftovers(layout).iter().map(|(_, size)| size).sum();
    let previews = kept_folders(layout)
        .iter()
        .map(|folder| folder_size(folder))
        .sum();
    CacheUsage {
        projects,
        webview,
        leftovers,
        previews,
        total: projects + webview + leftovers + previews,
        webview_clearing: marker(layout).exists(),
    }
}

/// Empties the cache. The project cache is emptied through its connection, and the leftover downloads and the folders the launcher keeps what it made in go now; the web cache is in use by the window, so it is marked to go when the launcher starts next. The caller holds the shared folder with nothing running.
pub(crate) async fn clear(shared: &Shared) -> Result<(), InstallError> {
    shared
        .cache
        .clear()
        .await
        .map_err(|error| InstallError::Disk(io::Error::other(error)))?;
    let layout = shared.layout.clone();
    tokio::task::spawn_blocking(move || clear_files(&layout))
        .await
        .map_err(|error| InstallError::Disk(io::Error::other(error)))?
        .map_err(InstallError::Disk)
}

fn clear_files(layout: &Layout) -> io::Result<()> {
    for (path, _) in leftovers(layout) {
        fs::remove_file(&path)?;
    }
    for folder in kept_folders(layout) {
        match fs::remove_dir_all(&folder) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    fs::write(marker(layout), b"")
}

/// Deletes the web cache of the window when `clear` marked it: at the start of the launcher, before the window is built. Answers whether it went.
pub fn clear_marked_webview(layout: &Layout) -> io::Result<bool> {
    let marker = marker(layout);
    if !marker.exists() {
        return Ok(false);
    }
    match fs::remove_dir_all(layout.webview()) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    fs::remove_file(&marker)?;
    Ok(true)
}

/// Removes every Java runtime, so the next install or game start downloads it anew. The caller holds the shared folder with nothing running.
pub(crate) async fn remove_java(shared: &Shared) -> Result<(), InstallError> {
    let java = shared.layout.shared().join(java::JAVA_DIR);
    match tokio::fs::remove_dir_all(&java).await {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(InstallError::Disk(error)),
        _ => Ok(()),
    }
}

fn marker(layout: &Layout) -> PathBuf {
    layout.cache().join(WEBVIEW_MARKER)
}

fn file_size(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |metadata| metadata.len())
}

fn sqlite_size(path: &Path) -> u64 {
    let mut name = path.as_os_str().to_owned();
    let mut size = file_size(path);
    for suffix in SQLITE_SIDE_FILES {
        name.push(suffix);
        size += file_size(Path::new(&name));
        name = path.as_os_str().to_owned();
    }
    size
}

fn folder_size(folder: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => folder_size(&entry.path()),
            Ok(kind) if kind.is_file() => file_size(&entry.path()),
            _ => 0,
        })
        .sum()
}

fn kept_folders(layout: &Layout) -> Vec<PathBuf> {
    let webview = layout.webview();
    let Ok(entries) = fs::read_dir(layout.cache()) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .filter(|folder| *folder != webview)
        .collect()
}

fn leftovers(layout: &Layout) -> Vec<(PathBuf, u64)> {
    let mut found = Vec::new();
    for folder in [layout.shared(), layout.instances()] {
        collect_parts(&folder, &mut found);
    }
    found
}

fn collect_parts(folder: &Path, found: &mut Vec<(PathBuf, u64)>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => {
                let skipped = entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| SKIPPED_FOLDERS.contains(&name));
                if !skipped {
                    collect_parts(&path, found);
                }
            }
            Ok(kind) if kind.is_file() => {
                let part = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.ends_with(PART_SUFFIX));
                if part {
                    found.push((path.clone(), file_size(&path)));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::scratch_dir;

    fn written(path: &Path, bytes: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![0; bytes]).unwrap();
    }

    #[test]
    fn the_usage_counts_the_project_cache_the_web_cache_the_leftovers_and_what_was_made() {
        let dir = scratch_dir("upkeep-usage");
        let layout = Layout::new(&dir);
        written(&layout.projects(), 100);
        written(&dir.join("cache").join("projects.sqlite-wal"), 20);
        written(&layout.webview().join("Cache").join("data_0"), 300);
        written(
            &layout.shared().join("minecraft").join("client.jar.part"),
            7,
        );
        written(&layout.shared().join("minecraft").join("client.jar"), 50);
        written(
            &layout
                .instances()
                .join("pack")
                .join("mods")
                .join("a.jar.part"),
            5,
        );
        written(
            &layout
                .instances()
                .join("pack")
                .join("saves")
                .join("w")
                .join("x.part"),
            9,
        );
        written(&layout.cache().join("thumbnails").join("a.jpg"), 40);
        written(&layout.cache().join("schematic-meshes").join("b.bin"), 2);
        written(&layout.cache().join("servers.sqlite"), 1000);

        let usage = measure(&layout);

        assert_eq!(
            usage,
            CacheUsage {
                projects: 120,
                webview: 300,
                leftovers: 12,
                previews: 42,
                total: 474,
                webview_clearing: false,
            }
        );
        assert_eq!(
            measure(&Layout::new(dir.join("missing"))),
            CacheUsage::default()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_clear_removes_what_the_launcher_made_and_the_leftovers_and_marks_the_web_cache() {
        let dir = scratch_dir("upkeep-clear");
        let layout = Layout::new(&dir);
        let cache = layout.cache();
        written(&cache.join("thumbnails").join("a.jpg"), 40);
        written(&cache.join("schematic-atlases").join("b.png"), 30);
        written(&cache.join("schematic-meshes").join("c.bin"), 2);
        written(&cache.join("servers.sqlite"), 1000);
        written(&layout.webview().join("Cache").join("data_0"), 300);
        written(&layout.shared().join("minecraft").join("client.jar"), 50);
        written(
            &layout.shared().join("minecraft").join("client.jar.part"),
            7,
        );
        assert_eq!(measure(&layout).previews, 72);

        clear_files(&layout).unwrap();

        assert_eq!(
            measure(&layout),
            CacheUsage {
                webview: 300,
                total: 300,
                webview_clearing: true,
                ..CacheUsage::default()
            }
        );
        for gone in ["thumbnails", "schematic-atlases", "schematic-meshes"] {
            assert!(!cache.join(gone).exists(), "{gone}");
        }
        assert!(cache.join("servers.sqlite").is_file());
        assert!(layout
            .shared()
            .join("minecraft")
            .join("client.jar")
            .is_file());
        clear_files(&layout).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_marked_web_cache_goes_once_and_the_marker_with_it() {
        let dir = scratch_dir("upkeep-webview");
        let layout = Layout::new(&dir);
        written(&layout.webview().join("Cache").join("data_0"), 3);
        assert!(!clear_marked_webview(&layout).unwrap());
        assert!(layout.webview().exists());

        fs::write(marker(&layout), b"").unwrap();
        assert!(measure(&layout).webview_clearing);
        assert!(clear_marked_webview(&layout).unwrap());

        assert!(!layout.webview().exists());
        assert!(!marker(&layout).exists());
        assert!(!clear_marked_webview(&layout).unwrap());
        let _ = fs::remove_dir_all(&dir);
    }
}
