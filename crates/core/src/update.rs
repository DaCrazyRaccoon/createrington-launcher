use std::{
    fmt,
    future::{poll_fn, Future},
    io,
    path::{Path, PathBuf},
    pin::pin,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    task::Poll,
    time::{Duration, Instant},
};

use tokio::sync::Notify;

use crate::files;

const SIZE_LIMIT: u64 = 512 * 1024 * 1024;

const APPIMAGE_SUFFIX: &str = ".AppImage";
const DEB_SUFFIX: &str = ".deb";
const PACKAGE_NAME: &str = "createrington-launcher";
const STARTS: [(Package, &[u8]); 4] = [
    (Package::Setup, b"MZ"),
    (Package::AppImage, b"\x7fELF"),
    (Package::Deb, b"!<arch>\ndebian-binary"),
    (Package::Bundle, &[0x1f, 0x8b]),
];
#[cfg(feature = "http")]
const SIGNATURE_SUFFIX: &str = ".sig";
#[cfg(feature = "http")]
const SIGNATURE_LIMIT: usize = 4096;
#[cfg(feature = "http")]
const SIGNATURE_TIMEOUT: Duration = Duration::from_secs(30);

/// Lets through one of the many steps of something that moves fast, at most once per `every`: the first one, and then each one that comes that long after the last one let through.
#[derive(Debug)]
pub struct Pace {
    every: Duration,
    last: Option<Instant>,
}

impl Pace {
    pub fn new(every: Duration) -> Self {
        Self { every, last: None }
    }

    /// Whether the step at `now` goes through. One that does counts as the last one let through.
    pub fn is_due(&mut self, now: Instant) -> bool {
        let due = self
            .last
            .is_none_or(|last| now.saturating_duration_since(last) >= self.every);
        if due {
            self.last = Some(now);
        }
        due
    }
}

/// Why the download of an update was dropped before it ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Halted {
    #[error("the update is larger than the {limit} bytes an update may be")]
    TooLarge { limit: u64 },
    #[error("the update was stopped")]
    Stopped,
}

/// The download of an update as it runs: what arrived of it, the most it may be, and the stop the player may ask for.
#[derive(Debug)]
pub struct Downloading {
    limit: u64,
    arrived: AtomicU64,
    too_large: AtomicBool,
    stop: Notify,
}

impl Downloading {
    pub fn new(limit: u64) -> Self {
        Self {
            limit,
            arrived: AtomicU64::new(0),
            too_large: AtomicBool::new(false),
            stop: Notify::new(),
        }
    }

    /// Counts a chunk of a download that says it is `announced` bytes in all, and answers how much arrived so far.
    pub fn count(&self, chunk: usize, announced: Option<u64>) -> u64 {
        let chunk = chunk as u64;
        let arrived = self
            .arrived
            .fetch_add(chunk, Ordering::Relaxed)
            .saturating_add(chunk);
        if arrived > self.limit || announced.is_some_and(|all| all > self.limit) {
            self.too_large.store(true, Ordering::Relaxed);
        }
        arrived
    }

    /// Asks the download to end. One that has not begun ends as it begins.
    pub fn stop(&self) {
        self.stop.notify_one();
    }

    /// Runs `download`, which counts its chunks here, and drops it as soon as it was stopped or said or brought more than it may be. What a dropped download held in memory goes with it.
    pub async fn run<T>(&self, download: impl Future<Output = T>) -> Result<T, Halted> {
        let mut stopped = pin!(self.stop.notified());
        let mut download = pin!(download);
        poll_fn(|context| {
            if stopped.as_mut().poll(context).is_ready() {
                return Poll::Ready(Err(Halted::Stopped));
            }
            let polled = download.as_mut().poll(context);
            if self.too_large.load(Ordering::Relaxed) {
                return Poll::Ready(Err(Halted::TooLarge { limit: self.limit }));
            }
            polled.map(Ok)
        })
        .await
    }
}

/// The address of the `.deb` published next to the AppImage an update names, for a launcher installed from a package that cannot replace itself. `None` when the address does not name an AppImage.
pub fn deb_next_to(appimage_url: &str) -> Option<String> {
    appimage_url
        .strip_suffix(APPIMAGE_SUFFIX)
        .map(|stem| format!("{stem}{DEB_SUFFIX}"))
}

/// The file a build of the launcher is updated from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Package {
    Setup,
    AppImage,
    Deb,
    Bundle,
}

impl fmt::Display for Package {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Setup => "a Windows installer",
            Self::AppImage => "an AppImage",
            Self::Deb => "a Debian package",
            Self::Bundle => "a macOS app archive",
        })
    }
}

/// A downloaded update is not the file this build of the launcher is updated from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotThePackage {
    #[error("the update is {found}, and this launcher is updated from {wanted}")]
    Another { wanted: Package, found: Package },
    #[error(
        "the update is no package the launcher knows, and this launcher is updated from {wanted}"
    )]
    Unknown { wanted: Package },
}

impl Package {
    /// The package `bytes` are, by how the published file of each begins. Only that beginning is looked at, so any program of Windows is a setup and any program of Linux an AppImage. `None` for what begins as none of the four.
    pub fn of(bytes: &[u8]) -> Option<Self> {
        let begun = STARTS.iter().find(|(_, start)| bytes.starts_with(start));
        begun.map(|(package, _)| *package)
    }

    /// The most the download of this package may be when the update names `named` bytes. What an update names is the size of the file it names, so it says nothing of the `.deb` next to that, and it never raises the limit every package has, five times the largest one published. A download is kept in memory until its signature is checked, so one that goes on past its limit is refused before that.
    pub fn size_limit(self, named: Option<u64>) -> u64 {
        match (self, named) {
            (Self::Deb, _) | (_, None | Some(0)) => SIZE_LIMIT,
            (_, Some(size)) => size.min(SIZE_LIMIT),
        }
    }

    /// Refuses a downloaded update that is not this package. Its signature says who published it and for which version, not which of the files of that version it is, so one that passed the signature check can still be the package of another system.
    pub fn check(self, bytes: &[u8]) -> Result<(), NotThePackage> {
        match Self::of(bytes) {
            Some(found) if found == self => Ok(()),
            Some(found) => Err(NotThePackage::Another {
                wanted: self,
                found,
            }),
            None => Err(NotThePackage::Unknown { wanted: self }),
        }
    }

    /// The name the package of `version` is published under. Of `version` only what a version is written with is taken, so the name is never a path.
    pub fn file_name(self, version: &str) -> String {
        let version: String = version
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
            .collect();
        let ending = match self {
            Self::Setup => "x64-setup.exe",
            Self::AppImage => "amd64.AppImage",
            Self::Deb => "amd64.deb",
            Self::Bundle => "x64.app.tar.gz",
        };
        format!("{PACKAGE_NAME}_{version}_{ending}")
    }

    /// Saves a downloaded package whole into `folder` under its published name and answers where it is. An AppImage is saved as a program that can be started. Blocks.
    pub fn save(self, folder: &Path, version: &str, bytes: &[u8]) -> io::Result<PathBuf> {
        let path = folder.join(self.file_name(version));
        files::write_whole(&path, bytes)?;
        #[cfg(unix)]
        if self == Self::AppImage {
            use std::os::unix::fs::PermissionsExt;

            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        }
        Ok(path)
    }
}

/// Why the package next to an update's AppImage has no signature to check it against.
#[cfg(feature = "http")]
#[derive(Debug, thiserror::Error)]
pub enum SignatureError {
    #[error("the update names no AppImage, so the package next to it is not known")]
    NoPackage,
    #[error("the signature of the package did not arrive")]
    Http(#[from] reqwest::Error),
    #[error("the request for the signature of the package was answered with status {0}")]
    Refused(u16),
    #[error("what is published as the signature of the package is longer than a signature")]
    TooLong,
    #[error("what is published as the signature of the package is not text")]
    NotText,
}

/// A package and the signature published next to it. Nothing here says the signature is the channel's: whoever downloads the package checks that.
#[cfg(feature = "http")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    pub url: String,
    pub signature: String,
}

/// The `.deb` next to the AppImage an update names, with its published signature.
#[cfg(feature = "http")]
pub async fn published_deb_next_to(appimage_url: &str) -> Result<Published, SignatureError> {
    let url = deb_next_to(appimage_url).ok_or(SignatureError::NoPackage)?;
    let client = crate::http::client_builder()
        .timeout(SIGNATURE_TIMEOUT)
        .build()?;
    let mut response = client
        .get(format!("{url}{SIGNATURE_SUFFIX}"))
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(SignatureError::Refused(response.status().as_u16()));
    }
    let mut text = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if text.len() + chunk.len() > SIGNATURE_LIMIT {
            return Err(SignatureError::TooLong);
        }
        text.extend_from_slice(&chunk);
    }
    let signature = String::from_utf8(text).map_err(|_| SignatureError::NotText)?;
    Ok(Published {
        url,
        signature: signature.trim().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;

    use super::*;

    #[test]
    fn a_pace_lets_the_first_step_through_and_then_one_per_interval() {
        let mut pace = Pace::new(Duration::from_millis(100));
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);

        assert!(pace.is_due(at(0)));
        assert!(!pace.is_due(at(40)));
        assert!(!pace.is_due(at(99)));
        assert!(pace.is_due(at(100)));
        assert!(!pace.is_due(at(180)));
        assert!(pace.is_due(at(230)));
    }

    async fn arriving(downloading: &Downloading, chunks: &[usize], announced: Option<u64>) -> u64 {
        let mut arrived = 0;
        for chunk in chunks {
            tokio::task::yield_now().await;
            arrived = downloading.count(*chunk, announced);
        }
        arrived
    }

    #[tokio::test]
    async fn a_download_within_its_limit_ends_with_what_it_brought() {
        let downloading = Downloading::new(10);

        let ended = downloading
            .run(arriving(&downloading, &[4, 4, 2], Some(10)))
            .await;

        assert_eq!(ended, Ok(10));
    }

    #[tokio::test]
    async fn a_download_is_dropped_at_the_chunk_that_takes_it_over_its_limit() {
        let downloading = Downloading::new(10);

        let ended = downloading
            .run(arriving(&downloading, &[4, 4, 4, 4, 4], None))
            .await;

        assert_eq!(ended, Err(Halted::TooLarge { limit: 10 }));
        assert_eq!(downloading.count(0, None), 12);
    }

    #[tokio::test]
    async fn a_download_that_says_it_is_too_large_is_dropped_at_its_first_chunk() {
        let downloading = Downloading::new(10);

        let ended = downloading
            .run(arriving(&downloading, &[1, 1, 1], Some(11)))
            .await;

        assert_eq!(ended, Err(Halted::TooLarge { limit: 10 }));
        assert_eq!(downloading.count(0, None), 1);
    }

    #[tokio::test]
    async fn a_download_that_ends_over_its_limit_is_refused_all_the_same() {
        let downloading = Downloading::new(10);

        let ended = downloading.run(async { downloading.count(11, None) }).await;

        assert_eq!(ended, Err(Halted::TooLarge { limit: 10 }));
    }

    #[tokio::test]
    async fn a_stopped_download_is_dropped_while_nothing_arrives() {
        let downloading = Downloading::new(10);
        let stalled = std::future::pending::<()>();

        let (ended, ()) = tokio::join!(downloading.run(stalled), async {
            tokio::task::yield_now().await;
            downloading.stop();
        });

        assert_eq!(ended, Err(Halted::Stopped));
    }

    #[tokio::test]
    async fn a_download_stopped_before_it_began_ends_as_it_begins() {
        let downloading = Downloading::new(10);
        downloading.stop();

        let ended = downloading.run(arriving(&downloading, &[1], None)).await;

        assert_eq!(ended, Err(Halted::Stopped));
        assert_eq!(downloading.count(0, None), 0);
    }

    #[test]
    fn a_download_may_be_as_large_as_the_update_names_and_never_larger_than_a_package() {
        for package in [Package::Setup, Package::AppImage, Package::Bundle] {
            assert_eq!(package.size_limit(Some(7_400_000)), 7_400_000);
            assert_eq!(package.size_limit(Some(SIZE_LIMIT + 1)), SIZE_LIMIT);
        }
    }

    #[test]
    fn a_download_whose_size_is_not_named_may_be_as_large_as_a_package() {
        assert_eq!(Package::Setup.size_limit(None), SIZE_LIMIT);
        assert_eq!(Package::Setup.size_limit(Some(0)), SIZE_LIMIT);
        assert_eq!(Package::Deb.size_limit(Some(7_400_000)), SIZE_LIMIT);
    }

    #[test]
    fn the_deb_is_named_like_the_appimage() {
        assert_eq!(
            deb_next_to(
                "https://maven.createrington.com/launcher/staging/0.2.0/createrington-launcher_0.2.0_amd64.AppImage"
            )
            .as_deref(),
            Some(
                "https://maven.createrington.com/launcher/staging/0.2.0/createrington-launcher_0.2.0_amd64.deb"
            )
        );
    }

    #[test]
    fn only_an_appimage_has_a_deb_next_to_it() {
        assert_eq!(
            deb_next_to("https://example.com/launcher_0.2.0_x64-setup.exe"),
            None
        );
        assert_eq!(deb_next_to("https://example.com/launcher.appimage"), None);
    }

    const PUBLISHED_SETUP: [u8; 16] = [
        0x4d, 0x5a, 0x90, 0x00, 0x03, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0xff, 0xff, 0x00,
        0x00,
    ];
    const PUBLISHED_APPIMAGE: [u8; 16] = [
        0x7f, 0x45, 0x4c, 0x46, 0x02, 0x01, 0x01, 0x00, 0x41, 0x49, 0x02, 0x00, 0x00, 0x00, 0x00,
        0x00,
    ];
    const PUBLISHED_DEB: &[u8; 32] = b"!<arch>\ndebian-binary   17956973";
    const GZIPPED: [u8; 4] = [0x1f, 0x8b, 0x08, 0x00];

    #[test]
    fn a_package_is_known_by_how_the_published_files_begin() {
        assert_eq!(Package::of(&PUBLISHED_SETUP), Some(Package::Setup));
        assert_eq!(Package::of(&PUBLISHED_APPIMAGE), Some(Package::AppImage));
        assert_eq!(Package::of(PUBLISHED_DEB), Some(Package::Deb));
        assert_eq!(Package::of(&GZIPPED), Some(Package::Bundle));
    }

    #[test]
    fn what_is_no_package_is_none() {
        for bytes in [
            &b""[..],
            b"M",
            b"\x7fEL",
            b"!<arch>\n",
            b"!<arch>\nlibfoo.o",
            b"PK\x03\x04",
            b"<!doctype html>",
            b" MZ",
        ] {
            assert_eq!(Package::of(bytes), None, "{bytes:?}");
        }
    }

    #[test]
    fn a_build_takes_its_own_package_and_refuses_every_other_one() {
        let published = [
            (Package::Setup, &PUBLISHED_SETUP[..]),
            (Package::AppImage, &PUBLISHED_APPIMAGE[..]),
            (Package::Deb, &PUBLISHED_DEB[..]),
            (Package::Bundle, &GZIPPED[..]),
        ];
        for (wanted, _) in published {
            for (found, bytes) in published {
                let checked = wanted.check(bytes);
                if wanted == found {
                    assert_eq!(checked, Ok(()), "{wanted:?}");
                } else {
                    assert_eq!(checked, Err(NotThePackage::Another { wanted, found }));
                }
            }
        }
    }

    #[test]
    fn a_refused_package_says_what_it_is_and_what_was_wanted() {
        let deb = Package::AppImage.check(PUBLISHED_DEB).unwrap_err();
        let page = Package::Setup.check(b"<!doctype html>").unwrap_err();

        assert_eq!(
            deb.to_string(),
            "the update is a Debian package, and this launcher is updated from an AppImage"
        );
        assert_eq!(
            page,
            NotThePackage::Unknown {
                wanted: Package::Setup
            }
        );
        assert_eq!(
            page.to_string(),
            "the update is no package the launcher knows, and this launcher is updated from a Windows installer"
        );
    }

    #[test]
    fn a_package_is_named_as_it_is_published() {
        assert_eq!(
            Package::Setup.file_name("0.5.1"),
            "createrington-launcher_0.5.1_x64-setup.exe"
        );
        assert_eq!(
            Package::AppImage.file_name("0.5.1"),
            "createrington-launcher_0.5.1_amd64.AppImage"
        );
        assert_eq!(
            Package::Deb.file_name("0.5.1-rc.1+build"),
            "createrington-launcher_0.5.1-rc.1+build_amd64.deb"
        );
    }

    #[test]
    fn a_version_never_turns_the_name_of_a_package_into_a_path() {
        let name = Package::Setup.file_name("..\\../0.5.1:evil ");

        assert_eq!(name, "createrington-launcher_....0.5.1evil_x64-setup.exe");
    }

    #[test]
    fn a_saved_package_is_whole_in_the_folder_under_its_name() {
        let folder = Scratch::new("update-saved");

        let saved = Package::Setup.save(&folder, "0.5.1", b"installer").unwrap();

        assert_eq!(
            saved,
            folder.join("createrington-launcher_0.5.1_x64-setup.exe")
        );
        assert_eq!(std::fs::read(&saved).unwrap(), b"installer");
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_package_saved_again_replaces_the_one_before() {
        let folder = Scratch::new("update-saved-again");
        Package::Deb.save(&folder, "0.5.1", b"first").unwrap();

        let saved = Package::Deb.save(&folder, "0.5.1", b"second").unwrap();

        assert_eq!(std::fs::read(saved).unwrap(), b"second");
    }

    #[cfg(unix)]
    #[test]
    fn a_saved_appimage_can_be_started() {
        use std::os::unix::fs::PermissionsExt;

        let folder = Scratch::new("update-saved-appimage");

        let saved = Package::AppImage
            .save(&folder, "0.5.1", b"program")
            .unwrap();

        let mode = std::fs::metadata(saved).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0o111);
    }
}

#[cfg(all(test, feature = "http"))]
mod published_tests {
    use launcher_testing::{unreachable_url, Site};

    use super::*;

    const APPIMAGE: &str = "/launcher/staging/0.5.1/createrington-launcher_0.5.1_amd64.AppImage";
    const DEB: &str = "/launcher/staging/0.5.1/createrington-launcher_0.5.1_amd64.deb";
    const DEB_SIGNATURE: &str =
        "/launcher/staging/0.5.1/createrington-launcher_0.5.1_amd64.deb.sig";

    #[tokio::test]
    async fn the_deb_comes_with_the_signature_published_next_to_it() {
        let site = Site::open().await;
        site.page(DEB_SIGNATURE, "c2lnbmF0dXJl\n");

        let published = published_deb_next_to(&site.url(APPIMAGE)).await.unwrap();

        assert_eq!(
            published,
            Published {
                url: site.url(DEB),
                signature: "c2lnbmF0dXJl".to_owned(),
            }
        );
        assert_eq!(site.targets(), [DEB_SIGNATURE]);
    }

    #[tokio::test]
    async fn an_update_that_names_no_appimage_has_no_deb_and_asks_nothing() {
        let site = Site::open().await;

        let refused = published_deb_next_to(&site.url("/launcher_0.5.1_x64-setup.exe")).await;

        assert!(
            matches!(refused, Err(SignatureError::NoPackage)),
            "{refused:?}"
        );
        assert!(site.targets().is_empty());
    }

    #[tokio::test]
    async fn a_deb_without_a_published_signature_is_not_offered() {
        let site = Site::open().await;

        let missing = published_deb_next_to(&site.url(APPIMAGE)).await;

        assert!(
            matches!(missing, Err(SignatureError::Refused(404))),
            "{missing:?}"
        );
    }

    #[tokio::test]
    async fn a_signature_that_is_refused_is_told_apart_from_a_host_that_is_not_reached() {
        let site = Site::open().await;
        site.answer(DEB_SIGNATURE, 403, "", "no");
        let refused = published_deb_next_to(&site.url(APPIMAGE)).await;
        let unreached = published_deb_next_to(&format!("{}{APPIMAGE}", unreachable_url())).await;

        assert!(
            matches!(refused, Err(SignatureError::Refused(403))),
            "{refused:?}"
        );
        assert!(
            matches!(unreached, Err(SignatureError::Http(_))),
            "{unreached:?}"
        );
    }

    #[tokio::test]
    async fn a_file_too_long_or_not_text_is_no_signature() {
        let site = Site::open().await;
        site.page(DEB_SIGNATURE, "A".repeat(SIGNATURE_LIMIT + 1));
        let long = published_deb_next_to(&site.url(APPIMAGE)).await;
        site.page(DEB_SIGNATURE, [0xff, 0xfe, 0x00]);
        let binary = published_deb_next_to(&site.url(APPIMAGE)).await;

        assert!(matches!(long, Err(SignatureError::TooLong)), "{long:?}");
        assert!(matches!(binary, Err(SignatureError::NotText)), "{binary:?}");
    }
}
