use std::path::PathBuf;

use launcher_api::{ContentKind, ContentLoader};

use super::*;
use crate::{
    installer::tests::{installer, pack, InstallerSetup},
    manage::tests::*,
    testing::Site,
};

mod installing;
mod placing;
