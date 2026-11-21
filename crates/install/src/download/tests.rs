use std::{
    net::SocketAddr,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    time::Instant,
};

use launcher_api::{ContentDownload, PackFileSource, ProjectSource, ReleaseType};
use launcher_core::causes::with_causes;
use launcher_testing::Scratch;
use launcher_testing::{read_request, unreachable_url, until};
use tokio::{
    io::AsyncWriteExt,
    net::{TcpListener, TcpStream},
};

use super::*;
use crate::{
    progress::{Progress, ProgressSnapshot},
    retry::RETRIES,
    testing::{build, NoSession, Site},
};

mod support;

mod app_session;
mod batch;
mod content_files;
mod hosts;
mod pace;
mod resume;
mod retries;
mod verify;

pub(crate) use support::*;
