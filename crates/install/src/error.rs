use std::{error::Error, io, time::Duration};

use serde::Serialize;

use launcher_api::{ApiError, ContentFile, ErrorCode, PackFolder, ProjectSource};
use launcher_content::ContentError;

use crate::{
    download::{file_names, ContentDownloadError, DownloadError},
    history::HistoryError,
    marker::Newer,
};

/// Why an install did not finish. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("An install is already running.")]
    InProgress,
    #[error("The install was cancelled.")]
    Cancelled,
    #[error("Could not reach the download servers. Check your connection and try again.")]
    Network(#[source] reqwest::Error),
    #[error(
        "The download servers answered with an unexpected error ({status}). Try again in a moment."
    )]
    Service { status: u16 },
    #[error("A download did not match its published hash. Try again.")]
    Mismatch,
    #[error("Could not download {}. Try again in a moment.", .0.join(", "))]
    Downloads(Vec<String>),
    /// Files offered from an address outside the hosts of their source: asking again cannot help.
    #[error("Could not download {}: this launcher does not download from that address. Check for a launcher update.", .0.join(", "))]
    Refused(Vec<String>),
    #[error("The download servers answered in a form this launcher does not understand. Check for a launcher update.")]
    Response(#[source] serde_json::Error),
    #[error("The download servers sent more data than this launcher accepts. Try again.")]
    Oversized,
    /// A pack whose overrides hold more than `limit` bytes together: `entry` is where they go past it.
    #[error("{pack} ships more than this launcher takes from one modpack: {entry} takes its files past {}.", at_most(.limit))]
    OversizedPack {
        pack: String,
        entry: String,
        limit: u64,
    },
    #[error("The download servers listed a file outside the game folder.")]
    UnsafePath,
    #[error("Minecraft {0} does not exist.")]
    UnknownVersion(String),
    #[error("Minecraft {0} is too old for this launcher.")]
    UnsupportedVersion(String),
    #[error("There is no Java for this system.")]
    NoRuntime,
    #[error("This launcher cannot install the mod loader \"{0}\".")]
    UnsupportedLoader(String),
    #[error("{0} does not exist.")]
    UnknownLoader(String),
    #[error("{loader} is not made for Minecraft {minecraft}.")]
    LoaderMismatch { loader: String, minecraft: String },
    /// `loader` is the loader's name without a version: no version of it exists for this Minecraft version.
    #[error("{loader} was never made for Minecraft {minecraft}.")]
    LoaderNeverMade { loader: String, minecraft: String },
    #[error("The mod loader's installer is in a form this launcher does not understand. Check for a launcher update.")]
    Profile,
    #[error("A downloaded file is damaged. Try again.")]
    Archive(#[source] zip::result::ZipError),
    #[error("Setting up the mod loader failed. Try again.")]
    Processor(#[source] io::Error),
    #[error("The game is not installed yet.")]
    NotInstalled,
    #[error("Could not write the game files. Check that the disk is not full.")]
    Disk(#[source] io::Error),
    /// `needed` is what the install still has to write with its margin, `free` what the drive has left, both in bytes.
    #[error("There is not enough free disk space: the install needs {} and only {} is free. Free up some space and try again.", at_least(.needed), at_most(.free))]
    DiskFull { needed: u64, free: u64 },
    #[error("The install stopped unexpectedly. Try again.")]
    Stopped,
    #[error("Your sign-in has expired. Sign in again to play.")]
    SignedOut,
    #[error("This Minecraft account is not a Createrington member. Apply on the website to join.")]
    NotAMember,
    #[error("This player is banned from Createrington.")]
    Banned,
    /// Not a member and no key of their own: nothing asks CurseForge for this player.
    #[error("CurseForge needs an API key. Add yours in Settings.")]
    CurseforgeUnavailable,
    #[error("Createrington cannot be reached right now, and the modpack is not ready to play yet. Try again in a moment.")]
    AppUnavailable,
    #[error("Createrington answered with an error. Try again in a moment.")]
    App(#[source] ApiError),
    /// The app is getting too many requests. `wait` is how long it asked for before the next one, when it said.
    #[error("{}", rate_limited_text(.wait))]
    RateLimited { wait: Option<Duration> },
    #[error("There is no modpack release to install yet.")]
    NoPack,
    #[error("Createrington no longer offers this modpack.")]
    PackGone,
    #[error("The modpack release is in a form this launcher does not understand. Check for a launcher update.")]
    Pack,
    #[error("This file is not a modpack.")]
    NotAPack,
    #[error("The modpack's file is no longer in the game folder. Add the modpack again.")]
    PackFileGone,
    /// A file the pack lists by its path and hash alone has no record for a choice about it yet.
    #[error("{0} belongs to the modpack and cannot be replaced or removed yet.")]
    PackFile(String),
    #[error("Release {0} of the modpack can no longer be downloaded. Install the newest release instead.")]
    ReleaseUnavailable(String),
    #[error("Createrington cannot be reached right now, so the game files cannot be checked. Try again in a moment.")]
    RepairUnavailable,
    #[error("Minecraft is running. Close the game first.")]
    GameRunning,
    #[error("A repair is checking the game files. Start the game once it is done.")]
    Repairing,
    #[error("The modpack could not be removed completely. Close programs that use its game folder and try again.")]
    Remove(#[source] io::Error),
    /// The install stopped before these files, which their authors do not let a launcher download: the player fetches them from their pages into the folders named, and installs again.
    #[error("The modpack needs files this launcher cannot download by itself: {}.", manual_names(.0))]
    ManualFiles(Vec<ManualFile>),
    /// A pack that is not the app's lists required files its site no longer hands out, or of a kind this launcher places nowhere. Named by their IDs in the manifest: nobody told their names.
    #[error("The modpack lists files that cannot be placed: {}. They may have been removed from CurseForge, or be of a kind this launcher does not install.", .0.join(", "))]
    PackFilesUnresolved(Vec<String>),
    #[error(
        "This was installed by a newer version of the launcher. Update the launcher to continue."
    )]
    NewerLauncher,
    #[error("This modpack is no longer on this computer.")]
    UnknownInstance,
    #[error(
        "This version of the launcher is no longer supported. Update the launcher to continue."
    )]
    UpdateRequired,
    #[error("There is no such file in this modpack.")]
    ContentMissing,
    #[error("A file with this name is already in the folder.")]
    ContentConflict,
    /// The switched on jar at `path` carries `mod_id` already.
    #[error("{} already carries this mod ({mod_id}). Switch it off first.", file_name(.path))]
    ContentDuplicateMod { mod_id: String, path: String },
    #[error("{0} is already part of the modpack.")]
    ContentInPack(String),
    /// The player added the same project from the other site.
    #[error("{name} is already added from {}.", site_name(.site))]
    ContentAddedFrom { name: String, site: ProjectSource },
    #[error("No file of {0} fits this modpack's Minecraft version and loader.")]
    ContentUnfit(String),
    #[error("This instance has no mod loader, so it cannot take mods.")]
    NoLoader,
    #[error("This version of the modpack does not run on this launcher.")]
    PackUnfit,
    #[error("This version of the modpack is for another Minecraft version or loader.")]
    PackForAnotherGame,
    /// `page_url` is where the player downloads the file by hand.
    #[error("{name} cannot be downloaded by the launcher. Download it from its page and drop it into the folder.")]
    ContentManual { name: String, page_url: String },
    #[error("{} has no such project or file.", site_name(.0))]
    ContentNotFound(ProjectSource),
    #[error("{} cannot be reached right now. Try again in a moment.", site_name(.0.site()))]
    ContentSite(#[source] ContentError),
    #[error("The download history is not available right now.")]
    History(#[from] HistoryError),
}

/// A file of a pack that the player downloads by hand: its author does not let a launcher do it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualFile {
    pub name: String,
    /// The file's page on its site, where the player downloads it. `None` when the site did not say.
    pub page_url: Option<String>,
    /// The folder of the game the file goes into.
    pub folder: PackFolder,
}

pub(crate) fn manual_names(files: &[ManualFile]) -> String {
    let names: Vec<&str> = files.iter().map(|file| file.name.as_str()).collect();
    names.join(", ")
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn rate_limited_text(wait: &Option<Duration>) -> &'static str {
    match wait {
        Some(_) => "Createrington is getting too many requests right now.",
        None => "Createrington is getting too many requests right now. Try again in a moment.",
    }
}

/// Whole seconds, with any part of one counted as a full second.
fn whole_seconds(wait: Duration) -> u64 {
    wait.as_secs() + u64::from(wait.subsec_nanos() > 0)
}

fn site_name(site: &ProjectSource) -> &'static str {
    match site {
        ProjectSource::Curseforge => "CurseForge",
        ProjectSource::Modrinth => "Modrinth",
        ProjectSource::Other(_) => "The content site",
    }
}

const BYTES_PER_MB: u64 = 1_000_000;
const BYTES_PER_GB: u64 = 1_000 * BYTES_PER_MB;

fn at_least(bytes: &u64) -> String {
    size(*bytes, u64::div_ceil)
}

fn at_most(bytes: &u64) -> String {
    size(*bytes, |bytes, unit| bytes / unit)
}

fn size(bytes: u64, rounded: fn(u64, u64) -> u64) -> String {
    if bytes < BYTES_PER_GB {
        return format!("{} MB", rounded(bytes, BYTES_PER_MB));
    }
    let tenths = rounded(bytes, BYTES_PER_GB / 10);
    format!("{}.{} GB", tenths / 10, tenths % 10)
}

impl InstallError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::InProgress => "in-progress",
            Self::Cancelled => "cancelled",
            Self::Network(_) => "network",
            Self::Service { .. } => "service",
            Self::Mismatch => "mismatch",
            Self::Downloads(_) => "download",
            Self::Refused(_) => "refused",
            Self::Response(_)
            | Self::Oversized
            | Self::UnsafePath
            | Self::Archive(_)
            | Self::Pack => "response",
            Self::OversizedPack { .. } => "oversized-pack",
            Self::UnknownVersion(_) => "unknown-version",
            Self::UnsupportedVersion(_) => "unsupported-version",
            Self::NoRuntime => "no-runtime",
            Self::UnknownLoader(_) => "unknown-loader",
            Self::LoaderMismatch { .. } | Self::LoaderNeverMade { .. } => "loader-mismatch",
            Self::UnsupportedLoader(_) | Self::Profile => "unsupported-loader",
            Self::Processor(_) => "processor",
            Self::NotInstalled => "not-installed",
            Self::Disk(_) => "disk",
            Self::DiskFull { .. } => "disk-full",
            Self::Stopped => "stopped",
            Self::SignedOut => "signed-out",
            Self::NotAMember => "not-a-member",
            Self::Banned => "banned",
            Self::CurseforgeUnavailable => "curseforge-unavailable",
            Self::AppUnavailable | Self::RepairUnavailable => "app-unavailable",
            Self::App(_) => "app",
            Self::RateLimited { .. } => "rate-limited",
            Self::NoPack => "no-pack",
            Self::PackGone => "pack-gone",
            Self::NotAPack => "not-a-pack",
            Self::PackFileGone => "pack-file-gone",
            Self::PackFile(_) => "pack-file",
            Self::ReleaseUnavailable(_) => "release-unavailable",
            Self::GameRunning => "game-running",
            Self::Repairing => "repairing",
            Self::Remove(_) => "remove",
            Self::ManualFiles(_) => "manual-files",
            Self::PackFilesUnresolved(_) => "pack-files-unresolved",
            Self::NewerLauncher => "newer-launcher",
            Self::UnknownInstance => "unknown-instance",
            Self::UpdateRequired => "update-required",
            Self::ContentMissing => "content-missing",
            Self::ContentConflict => "content-conflict",
            Self::ContentDuplicateMod { .. } => "content-duplicate-mod",
            Self::ContentInPack(_) => "content-in-pack",
            Self::ContentAddedFrom { .. } => "content-added-from",
            Self::ContentUnfit(_) => "content-unfit",
            Self::NoLoader => "no-loader",
            Self::PackUnfit => "pack-unfit",
            Self::PackForAnotherGame => "pack-for-another-game",
            Self::ContentManual { .. } => "content-manual",
            Self::ContentNotFound(_) => "content-not-found",
            Self::ContentSite(_) => "content-site",
            Self::History(_) => "history",
        }
    }
}

impl From<ContentError> for InstallError {
    fn from(error: ContentError) -> Self {
        match error {
            ContentError::NotFound { site } => Self::ContentNotFound(site),
            ContentError::UpdateRequired { .. } => Self::UpdateRequired,
            ContentError::NoAccess { .. } => Self::CurseforgeUnavailable,
            ContentError::Session { source, .. } => Self::from(source),
            other => Self::ContentSite(other),
        }
    }
}

impl InstallError {
    /// Why a content file cannot be brought in, told with the file it is about.
    pub(crate) fn content_download(file: &ContentFile, error: ContentDownloadError) -> Self {
        match error {
            ContentDownloadError::Manual => Self::ContentManual {
                name: file.file_name.clone(),
                page_url: file.page_url.clone(),
            },
            ContentDownloadError::Hash(_) => Self::Mismatch,
            ContentDownloadError::Name => Self::UnsafePath,
        }
    }
}

impl From<ApiError> for InstallError {
    fn from(error: ApiError) -> Self {
        match error.code() {
            Some(ErrorCode::PackUnavailable) => Self::NoPack,
            Some(ErrorCode::PackNotFound) => Self::PackGone,
            Some(ErrorCode::NotAMember) => Self::NotAMember,
            Some(ErrorCode::Banned) => Self::Banned,
            Some(ErrorCode::UpdateRequired) => Self::UpdateRequired,
            Some(
                ErrorCode::AuthRequired
                | ErrorCode::TokenExpired
                | ErrorCode::InvalidToken
                | ErrorCode::InvalidRefreshToken,
            ) => Self::SignedOut,
            _ => match error {
                ApiError::SignedOut { .. } => Self::SignedOut,
                ApiError::Network(_) | ApiError::NoSession => Self::AppUnavailable,
                ApiError::Response(_) => Self::Pack,
                ApiError::Refused {
                    status: 429,
                    retry_after,
                    ..
                } => Self::RateLimited { wait: retry_after },
                refused => Self::App(refused),
            },
        }
    }
}

impl From<Newer> for InstallError {
    fn from(_: Newer) -> Self {
        Self::NewerLauncher
    }
}

impl From<DownloadError> for InstallError {
    fn from(error: DownloadError) -> Self {
        match error {
            DownloadError::Network { source, .. } => Self::Network(source),
            DownloadError::Status { name, .. }
            | DownloadError::Mismatch { name }
            | DownloadError::TooSlow { name } => Self::Downloads(vec![name]),
            DownloadError::Address { name } => Self::Refused(vec![name]),
            DownloadError::Files(failed) => {
                let (refused, failed): (Vec<_>, Vec<_>) = failed
                    .into_iter()
                    .partition(|error| matches!(error, DownloadError::Address { .. }));
                let names = |failed: &[DownloadError]| {
                    file_names(failed).into_iter().map(str::to_owned).collect()
                };
                match refused.is_empty() {
                    true => Self::Downloads(names(&failed)),
                    false => Self::Refused(names(&refused)),
                }
            }
            DownloadError::Io { source, .. } => Self::Disk(source),
            DownloadError::Stopped(_) => Self::Stopped,
            DownloadError::Cancelled => Self::Cancelled,
        }
    }
}

/// What the UI receives when an install fails. Carries no download address and no path of this computer; the pages of files the player fetches by hand go along for a `manual-files` failure, the seconds to wait for a `rate-limited` one.
#[derive(Debug, Clone, Serialize)]
pub struct InstallFailure {
    pub kind: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub manual: Vec<ManualFile>,
    #[serde(rename = "retryAfter", skip_serializing_if = "Option::is_none")]
    pub retry_after: Option<u64>,
}

impl From<InstallError> for InstallFailure {
    fn from(error: InstallError) -> Self {
        let kind = error.kind();
        let message = error.to_string();
        let retry_after = match error {
            InstallError::RateLimited { wait } => wait.map(whole_seconds),
            _ => None,
        };
        let manual = match error {
            InstallError::ManualFiles(files) => files,
            _ => Vec::new(),
        };
        Self {
            kind,
            message,
            manual,
            retry_after,
        }
    }
}

pub(crate) fn with_causes(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        text.push_str(": ");
        text.push_str(&error.to_string());
        cause = error.source();
    }
    text
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn download_failure_becomes_what_the_player_can_act_on() {
        let status = || DownloadError::Status {
            name: "java.exe".into(),
            status: 503,
        };
        let mismatch = || DownloadError::Mismatch {
            name: "create.jar".into(),
        };
        let slow = || DownloadError::TooSlow {
            name: "pack.zip".into(),
        };
        for (failed, names) in [
            (status(), "java.exe"),
            (mismatch(), "create.jar"),
            (slow(), "pack.zip"),
            (
                DownloadError::Files(vec![status(), mismatch(), status()]),
                "create.jar, java.exe",
            ),
            (
                DownloadError::Files(vec![slow(), status()]),
                "java.exe, pack.zip",
            ),
        ] {
            let error = InstallError::from(failed);
            assert_eq!(error.kind(), "download");
            assert_eq!(
                error.to_string(),
                format!("Could not download {names}. Try again in a moment.")
            );
        }

        let address = || DownloadError::Address {
            name: "pack.zip".into(),
        };
        for failed in [
            address(),
            DownloadError::Files(vec![status(), address(), mismatch()]),
        ] {
            let error = InstallError::from(failed);
            assert_eq!(error.kind(), "refused");
            assert_eq!(
                error.to_string(),
                "Could not download pack.zip: this launcher does not download from that address. Check for a launcher update."
            );
        }

        let disk = DownloadError::Io {
            path: PathBuf::from("java.exe"),
            source: io::Error::other("disk full"),
        };
        assert!(matches!(InstallError::from(disk), InstallError::Disk(_)));
    }

    #[test]
    fn failure_serialises_kind_and_message_only() {
        let failure = InstallFailure::from(InstallError::UnknownVersion("1.99".into()));
        let value = serde_json::to_value(failure).unwrap();
        assert_eq!(value["kind"], "unknown-version");
        assert_eq!(value["message"], "Minecraft 1.99 does not exist.");
        assert_eq!(value.as_object().unwrap().len(), 2);
    }

    #[test]
    fn answer_of_the_app_becomes_what_the_player_can_act_on() {
        let refused = |status: u16, code: Option<ErrorCode>| ApiError::Refused {
            status,
            code,
            message: String::new(),
            retry_after: None,
        };
        assert!(matches!(
            InstallError::from(refused(404, Some(ErrorCode::PackUnavailable))),
            InstallError::NoPack
        ));
        let gone = InstallError::from(refused(404, Some(ErrorCode::PackNotFound)));
        assert!(matches!(gone, InstallError::PackGone));
        assert_eq!(gone.kind(), "pack-gone");
        for code in [ErrorCode::AuthRequired, ErrorCode::TokenExpired] {
            assert!(matches!(
                InstallError::from(refused(401, Some(code))),
                InstallError::SignedOut
            ));
        }
        assert!(matches!(
            InstallError::from(ApiError::SignedOut { code: None }),
            InstallError::SignedOut
        ));
        assert!(matches!(
            InstallError::from(refused(403, Some(ErrorCode::NotAMember))),
            InstallError::NotAMember
        ));
        let banned = InstallError::from(ApiError::SignedOut {
            code: Some(ErrorCode::Banned),
        });
        assert!(matches!(banned, InstallError::Banned));
        assert_eq!(banned.kind(), "banned");
        let no_access = InstallError::from(ContentError::NoAccess {
            site: ProjectSource::Curseforge,
        });
        assert!(matches!(no_access, InstallError::CurseforgeUnavailable));
        assert_eq!(no_access.kind(), "curseforge-unavailable");
        assert!(matches!(
            InstallError::from(refused(503, Some(ErrorCode::FileSourcesUnavailable))),
            InstallError::App(_)
        ));
        let limited = InstallError::from(refused(429, None));
        assert!(matches!(limited, InstallError::RateLimited { wait: None }));
        assert_eq!(limited.kind(), "rate-limited");
        assert!(limited.to_string().ends_with("Try again in a moment."));
        let failure = serde_json::to_value(InstallFailure::from(limited)).unwrap();
        assert!(failure.get("retryAfter").is_none(), "no wait travels");
        let limited = InstallError::from(ApiError::Refused {
            status: 429,
            code: None,
            message: String::new(),
            retry_after: Some(Duration::from_millis(6500)),
        });
        assert!(!limited.to_string().contains("Try again"));
        let failure = serde_json::to_value(InstallFailure::from(limited)).unwrap();
        assert_eq!(failure["kind"], "rate-limited");
        assert_eq!(failure["retryAfter"], 7);
        assert!(matches!(
            InstallError::from(ApiError::NoSession),
            InstallError::AppUnavailable
        ));
        let outdated = InstallError::from(ApiError::UpdateRequired);
        assert!(matches!(outdated, InstallError::UpdateRequired));
        assert_eq!(outdated.kind(), "update-required");

        let by_hand = |name: &str| ManualFile {
            name: name.into(),
            page_url: Some(format!("https://www.curseforge.com/files/{name}")),
            folder: PackFolder::Mods,
        };
        let manual = InstallError::ManualFiles(vec![by_hand("a.jar"), by_hand("b.jar")]);
        assert!(manual.to_string().ends_with("by itself: a.jar, b.jar."));
        assert_eq!(manual.kind(), "manual-files");
        let failure = InstallFailure::from(manual);
        assert_eq!(failure.kind, "manual-files");
        assert_eq!(failure.manual.len(), 2);
        assert_eq!(
            serde_json::to_value(&failure).unwrap()["manual"][1],
            serde_json::json!({
                "name": "b.jar",
                "pageUrl": "https://www.curseforge.com/files/b.jar",
                "folder": "mods",
            })
        );
        let plain = serde_json::to_value(InstallFailure::from(InstallError::NoPack)).unwrap();
        assert!(plain.get("manual").is_none(), "no empty list travels");
    }

    #[test]
    fn answer_of_a_content_site_becomes_what_the_player_can_act_on() {
        let modrinth = ProjectSource::Modrinth;
        let missing = InstallError::from(ContentError::NotFound {
            site: modrinth.clone(),
        });
        assert_eq!(missing.kind(), "content-not-found");
        assert_eq!(missing.to_string(), "Modrinth has no such project or file.");
        let down = InstallError::from(ContentError::Unavailable {
            site: ProjectSource::Curseforge,
            status: 503,
        });
        assert_eq!(down.kind(), "content-site");
        assert!(down.to_string().starts_with("CurseForge cannot be reached"));
        assert!(matches!(
            InstallError::from(ContentError::UpdateRequired {
                site: modrinth.clone()
            }),
            InstallError::UpdateRequired
        ));
        let signed_out = InstallError::from(ContentError::Session {
            site: modrinth,
            source: ApiError::NoSession,
        });
        assert!(matches!(signed_out, InstallError::AppUnavailable));
        let manual = InstallError::ContentManual {
            name: "x.jar".into(),
            page_url: "https://example.com/x".into(),
        };
        assert_eq!(manual.kind(), "content-manual");
        assert!(manual.to_string().starts_with("x.jar cannot be downloaded"));
        let duplicate = InstallError::ContentDuplicateMod {
            mod_id: "lithium".into(),
            path: "mods/lithium.jar".into(),
        };
        assert_eq!(duplicate.kind(), "content-duplicate-mod");
        assert_eq!(
            duplicate.to_string(),
            "lithium.jar already carries this mod (lithium). Switch it off first."
        );
    }

    #[test]
    fn full_drive_is_told_with_the_space_the_install_needs_and_the_space_that_is_free() {
        let full = |needed, free| InstallError::DiskFull { needed, free }.to_string();
        assert_eq!(
            full(1_540_000_001, 912_999_999),
            "There is not enough free disk space: the install needs 1.6 GB and only 912 MB is free. Free up some space and try again."
        );
        assert!(full(105_000_000, 0).contains("needs 105 MB and only 0 MB is free"));
        assert!(full(2_000_000_000, 1_999_999_999).contains("needs 2.0 GB and only 1.9 GB"));
        assert!(full(999_000_001, 999_000_000).contains("needs 1000 MB and only 999 MB"));
        assert_eq!(
            InstallError::DiskFull { needed: 1, free: 0 }.kind(),
            "disk-full"
        );
    }

    #[test]
    fn causes_are_listed_after_the_message() {
        let error = InstallError::Disk(io::Error::other("disk full"));
        assert!(with_causes(&error).ends_with(": disk full"));
    }
}
