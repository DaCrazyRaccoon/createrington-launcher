use std::{path::Path, sync::Mutex};

use launcher_api::{
    ContentCategory, ContentDownload, ContentFiles, ContentQuery, ContentSearch, LatestFile,
    PackFileSource, Pagination, ProjectSource, ReleaseType,
};
use launcher_content::{ContentError, HashedFile, IdentifiedFile, PackFit, ProjectDetails};

use super::*;
use crate::{
    adding::{DependencyState, Placement},
    content::{AddedSource, ContentItem, Identified, CONTENT_STAGING_DIR},
    hash::Sha1,
    history::DownloadAction,
    identify::UNKNOWN_FOR_SECS,
    installer::tests::{
        custom_installer, installer, pack, pack_file_installer, pack_of, InstallerSetup,
    },
    pack::tests::{Listed, MODS},
    testing::{archive_of, content_file, dependencies_on, project, Site},
};

mod support;

mod adding;
mod fit;
mod matching;
mod placing;
mod switch;
mod updates;

pub(crate) use support::*;
