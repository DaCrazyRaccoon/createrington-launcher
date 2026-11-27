use std::sync::{atomic::Ordering, Mutex};

use launcher_api::{PackFileSource, PackFolder};
use serde_json::json;

use super::*;
use crate::{
    content::{AddedSource, ADDED_FILE},
    error::manual_names,
    instance::INSTANCE_FILE,
    pack::{
        complete_details, restore_manifest, tests::*, unkeep, MANIFEST_ENTRY, MAX_OVERRIDES_BYTES,
    },
    progress::ProgressSnapshot,
    project_key::ProjectKey,
    testing::{archive_of, Site},
};

mod failures;
mod fresh;
mod repair;
mod sources;
mod swap;
mod update;
mod worlds;
