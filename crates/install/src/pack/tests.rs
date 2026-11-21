use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Mutex,
};

use launcher_api::{
    ApiError, AppContent, ContentCategory, ContentDownload, ContentFile, ContentFileBatch,
    ContentFiles, ContentFingerprints, ContentKind, ContentLoader, ContentPage,
    ContentProjectDetails, ContentProjects, ContentQuery, ContentSearch, ContentTarget, ErrorCode,
    PackFiles, PackFolder, PackLoader, PackZip, Pagination, Project, ProjectSource,
};
use serde_json::json;

use super::*;
use crate::{
    cache::ProjectCache,
    download::{Downloader, Hosts},
    error::manual_names,
    plan::{measure_overrides, plan_release, zip_hosts, Planning, Shipped},
    progress::{Progress, ProgressSnapshot},
    project_key::ProjectKey,
    testing::{archive_of, content_file, deflated_archive_of, pack_project, project, Site},
};

mod support;

mod failures;
mod fresh;
mod remove;
mod repair;
mod sources;
mod swap;
mod update;

pub(crate) use support::*;
