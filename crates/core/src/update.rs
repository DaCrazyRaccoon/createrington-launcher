use std::{
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use crate::files;

const APPIMAGE_SUFFIX: &str = ".AppImage";
const DEB_SUFFIX: &str = ".deb";
const PACKAGE_NAME: &str = "createrington-launcher";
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

impl Package {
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
