//! Test support shared by the launcher's crates, taken only as a dev-dependency: a scratch folder that removes itself, a fake HTTP site and a wait for a condition.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test support fails the test that uses it"
)]

mod scratch;
mod site;

use std::{fs, io, path::Path, time::Duration};

pub use scratch::Scratch;
pub use site::{read_request, silent_url, unreachable_url, Request, Site};

const PATIENCE: Duration = Duration::from_secs(30);
const LOOK_AGAIN: Duration = Duration::from_millis(5);

/// Waits until `condition` holds, and fails the test when `what` has not happened within 30 s.
pub async fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let waiting = async {
        while !condition() {
            tokio::time::sleep(LOOK_AGAIN).await;
        }
    };
    if tokio::time::timeout(PATIENCE, waiting).await.is_err() {
        panic!("{what} did not happen within {} s", PATIENCE.as_secs());
    }
}

/// Removes the file or the folder for good: the discarder of a test, where the launcher passes the recycle bin.
pub fn remove(path: &Path) -> io::Result<()> {
    match path.is_dir() {
        true => fs::remove_dir_all(path),
        false => fs::remove_file(path),
    }
}

/// A discarder that takes nothing, as a recycle bin that refuses the file.
pub fn remove_nothing(_: &Path) -> io::Result<()> {
    Err(io::ErrorKind::PermissionDenied.into())
}

/// The first instance in `dir`, made on the way when there is none.
#[cfg(feature = "instances")]
pub async fn instance_in(dir: &std::path::Path) -> launcher_install::Instance {
    let instances = launcher_install::Instances::new(dir, launcher_core::config::Channel::Dev);
    instances.list().await.unwrap().remove(0)
}

#[cfg(test)]
mod tests;
