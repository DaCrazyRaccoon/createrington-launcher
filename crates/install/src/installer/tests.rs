use std::{
    collections::HashMap,
    fmt::Debug,
    future::Future,
    path::PathBuf,
    pin::Pin,
    sync::{atomic::AtomicUsize, Arc},
    time::Duration,
};

use launcher_api::{
    ContentFilters, ContentKind, ContentLoader, ContentPage, ErrorCode, PackFile, PackFileSource,
    PackFolder, Project, ProjectSource,
};
use launcher_content::{ContentSource, Modrinth};
use launcher_core::config::Channel;
pub(crate) use launcher_testing::until;
use launcher_testing::Scratch;
use serde_json::json;
use tokio::sync::Notify;

use super::*;
use crate::{
    cache::ProjectCache,
    catalog::PackFilePreview,
    content::{self, AddedFile, AddedSource, ContentOrigin},
    download::Downloader,
    error::{manual_names, InstallFailureKind},
    fabric,
    forge::tests::{forge_parts, publish, publish_forge_installer, FORGE_VERSION, VERSION},
    hash::Sha1,
    history::{DownloadAction, DownloadHistory, DownloadKind, DownloadStatus},
    installers::{Installers, PackSites, Shared, LATEST_FRESH_FOR},
    instance::{
        tests::{another_instance, first_instance, write_instance_file},
        InstanceProject, Instances,
    },
    java::{
        self,
        tests::{publish_runtime, COMPONENT},
    },
    latest::Latest,
    layout::Layout,
    loader::{Loader, LoaderKind, LoaderSources, LoaderVersion},
    lock::SharedLock,
    manage::tests::FakeContent,
    marker,
    minecraft::{
        self,
        tests::{publish_versions, version, ASSETS},
    },
    mojang::Mojang,
    mrpack,
    pack::{
        tests::{
            listed_with, publish_pack, released_as, set_aside, FakeSource, Listed, MODS,
            MODS_BYTES, OVERRIDES, OVERRIDES_BYTES,
        },
        InstallOutcome,
    },
    runtime::LOADER_WORK_BYTES,
    testing::{archive_of, project, Site},
    versions::{PackAction, PackState, ReleaseGame},
};

mod support;

mod aging;
mod busy;
mod cfpack;
mod contents;
mod custom;
mod failures;
mod fresh;
mod history;
mod instances;
mod latest;
mod loader;
mod modrinth_packs;
mod naming;
mod newer_launcher;
mod pack_file;
mod records;
mod remove;
mod repair;
mod space;
mod status;
mod update;
mod upkeep;
mod versions;

pub(crate) use support::*;
