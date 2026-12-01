use std::{io, process::ExitStatus, sync::Arc, time::Duration};

use launcher_core::files::{blocking, blocking_or_none};
use serde::{Deserialize, Serialize};
use tokio::process::Child;

const LOOK_AGAIN: Duration = Duration::from_millis(500);

/// A process as a note can hold it: its ID and when it started, which tells it from another process that gets the ID later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ProcessMark {
    id: u32,
    started: String,
}

impl ProcessMark {
    /// The mark of the process that has this ID now. `None` when there is none, and on a system that does not say when a process started. Blocks.
    pub(crate) fn of(id: u32) -> Option<Self> {
        Opened::of(id).map(|opened| opened.mark)
    }

    /// The process of the mark, when it is still running. Blocks.
    pub(crate) fn find(&self) -> Option<Opened> {
        Opened::of(self.id).filter(|opened| opened.mark == *self)
    }
}

/// A process this launcher did not start, found running.
pub(crate) struct Opened {
    mark: ProcessMark,
    #[cfg(windows)]
    handle: std::os::windows::io::OwnedHandle,
}

impl Opened {
    pub(crate) fn id(&self) -> u32 {
        self.mark.id
    }

    async fn ended(self: &Arc<Self>) {
        while self.is_running_still().await {
            tokio::time::sleep(LOOK_AGAIN).await;
        }
    }

    async fn is_running_still(self: &Arc<Self>) -> bool {
        let looked_at = Arc::clone(self);
        blocking_or_none("the look whether the game still runs", move || {
            looked_at.is_running()
        })
        .await
        .unwrap_or(true)
    }
}

#[cfg(windows)]
impl Opened {
    pub(crate) fn of(id: u32) -> Option<Self> {
        use std::os::windows::io::{FromRawHandle, OwnedHandle};

        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA, PROCESS_SYNCHRONIZE,
            PROCESS_TERMINATE,
        };

        let rights = PROCESS_QUERY_LIMITED_INFORMATION
            | PROCESS_SET_QUOTA
            | PROCESS_SYNCHRONIZE
            | PROCESS_TERMINATE;
        // SAFETY: the call takes plain numbers.
        let handle = unsafe { OpenProcess(rights, 0, id) };
        if handle.is_null() {
            return None;
        }
        // SAFETY: `handle` was just opened and nothing else owns it.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        let started = started_at(&handle)?;
        let opened = Self {
            mark: ProcessMark {
                id,
                started: started.to_string(),
            },
            handle,
        };
        opened.is_running().then_some(opened)
    }

    pub(crate) fn handle(&self) -> &std::os::windows::io::OwnedHandle {
        &self.handle
    }

    pub(crate) fn started_at(&self) -> u64 {
        started_at(&self.handle).unwrap_or_default()
    }

    fn is_running(&self) -> bool {
        use std::os::windows::io::AsRawHandle;

        use windows_sys::Win32::{
            Foundation::WAIT_TIMEOUT, System::Threading::WaitForSingleObject,
        };

        // SAFETY: the handle is live and was opened with the right to wait for it.
        unsafe { WaitForSingleObject(self.handle.as_raw_handle(), 0) == WAIT_TIMEOUT }
    }

    fn kill(&self) -> io::Result<()> {
        use std::os::windows::io::AsRawHandle;

        use windows_sys::Win32::System::Threading::TerminateProcess;

        // SAFETY: the handle is live and was opened with the right to end its process.
        match unsafe { TerminateProcess(self.handle.as_raw_handle(), 1) } {
            0 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        }
    }
}

#[cfg(windows)]
fn started_at(process: &std::os::windows::io::OwnedHandle) -> Option<u64> {
    use std::os::windows::io::AsRawHandle;

    use windows_sys::Win32::{Foundation::FILETIME, System::Threading::GetProcessTimes};

    const NONE: FILETIME = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut started, mut ended, mut kernel, mut user) = (NONE, NONE, NONE, NONE);
    // SAFETY: the handle is live and the four times outlive the call.
    let asked = unsafe {
        GetProcessTimes(
            process.as_raw_handle(),
            &mut started,
            &mut ended,
            &mut kernel,
            &mut user,
        )
    };
    (asked != 0).then(|| u64::from(started.dwHighDateTime) << 32 | u64::from(started.dwLowDateTime))
}

#[cfg(not(windows))]
impl Opened {
    pub(crate) fn of(id: u32) -> Option<Self> {
        let started = started(id)?;
        Some(Self {
            mark: ProcessMark { id, started },
        })
    }

    fn is_running(&self) -> bool {
        started(self.mark.id).is_some_and(|started| started == self.mark.started)
    }

    fn kill(&self) -> io::Result<()> {
        if !self.is_running() {
            return Ok(());
        }
        // SAFETY: the call takes two plain numbers.
        match unsafe { libc::kill(self.mark.id as libc::pid_t, libc::SIGKILL) } {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

#[cfg(target_os = "linux")]
fn started(id: u32) -> Option<String> {
    const START_AFTER_STATE: usize = 18;

    let stat = std::fs::read_to_string(format!("/proc/{id}/stat")).ok()?;
    let (_, after_name) = stat.rsplit_once(')')?;
    let mut fields = after_name.split_ascii_whitespace();
    if matches!(fields.next()?, "Z" | "X") {
        return None;
    }
    let ticks = fields.nth(START_AFTER_STATE)?;
    // The ticks count from the boot: without its ID, a process of a later boot can pass for the game and be stopped.
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    Some(format!("{} {ticks}", boot.trim()))
}

#[cfg(not(any(windows, target_os = "linux")))]
fn started(_id: u32) -> Option<String> {
    None
}

/// The process a game was started as: a child of this launcher, or one a launcher before this one left running.
pub(crate) enum First {
    Child(Box<Child>),
    Found(Arc<Opened>),
}

impl First {
    /// `None` once it has ended and was waited for.
    pub(crate) fn id(&self) -> Option<u32> {
        match self {
            Self::Child(child) => child.id(),
            Self::Found(found) => Some(found.id()),
        }
    }

    /// Whether `id` still names the process, so that what it leads can be ended by it.
    #[cfg(unix)]
    pub(crate) async fn is_held(&self) -> bool {
        match self {
            Self::Child(child) => child.id().is_some(),
            Self::Found(found) => found.is_running_still().await,
        }
    }

    /// Waits for it to end and answers how it did, which only a child says.
    pub(crate) async fn wait(&mut self) -> io::Result<Option<ExitStatus>> {
        match self {
            Self::Child(child) => child.wait().await.map(Some),
            Self::Found(found) => {
                found.ended().await;
                Ok(None)
            }
        }
    }

    pub(crate) async fn kill(&mut self) -> io::Result<()> {
        match self {
            Self::Child(child) => child.start_kill(),
            Self::Found(found) => {
                let ended = Arc::clone(found);
                blocking(|lost| lost, move || ended.kill()).await
            }
        }
    }
}
