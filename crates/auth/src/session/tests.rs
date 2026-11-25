use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Mutex as StdMutex,
};

use launcher_api::{ApiError, AppSession, ErrorCode, PackSource};
use launcher_testing::{silent_url, unreachable_url, Site};
use tokio::{sync::oneshot, task::JoinHandle};

use super::{app_calls::turned_away, *};
use crate::{error::XstsError, kept::Kept};

mod support;

mod accounts;
mod app_calls;
mod earlier_launcher;
mod kept_tokens;
mod membership;
mod player;
mod renewal_hold;
mod restore;
mod sign_in;
mod sign_out;
mod skin;
mod steps;

pub(crate) use support::*;
