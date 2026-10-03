use std::io;

use tokio::process::Child;

/// Keeps a child process from outliving the launcher. While it is held the process runs. When it is dropped, or when the launcher ends in whatever way, the system ends the process.
#[cfg(windows)]
pub(crate) struct Job {
    handle: std::os::windows::io::OwnedHandle,
}

#[cfg(not(windows))]
pub(crate) struct Job;

impl Job {
    /// An empty job, made before the process starts so that taking the process in is one call.
    #[cfg(windows)]
    pub(crate) fn new() -> io::Result<Self> {
        use std::{
            ffi::c_void,
            os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
        };

        use windows_sys::Win32::System::JobObjects::{
            CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };

        // SAFETY: both pointers may be null: default security and no name.
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `job` is a handle that was just created and that nothing else owns.
        let job = unsafe { OwnedHandle::from_raw_handle(job) };

        // SAFETY: the structure is plain data for which all zeroes means no limits.
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: `job` is live, and the pointer and the length describe `limits`, which outlives the call.
        let limited = unsafe {
            SetInformationJobObject(
                job.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                &limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION as *const c_void,
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        if limited == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { handle: job })
    }

    #[cfg(windows)]
    pub(crate) fn hold(&self, child: &Child) -> io::Result<()> {
        use std::os::windows::io::AsRawHandle;

        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;

        let process = child
            .raw_handle()
            .ok_or_else(|| io::Error::other("the process has already ended"))?;
        // SAFETY: the job is live, and `process` is the handle of a child that has not been waited for.
        if unsafe { AssignProcessToJobObject(self.handle.as_raw_handle(), process) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    #[cfg(not(windows))]
    pub(crate) fn new() -> io::Result<Self> {
        Ok(Self)
    }

    #[cfg(not(windows))]
    pub(crate) fn hold(&self, _child: &Child) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::{process::Stdio, time::Duration};

    use tokio::process::Command;

    use super::*;

    #[tokio::test]
    async fn process_ends_when_its_job_is_let_go() {
        let mut child = Command::new("ping")
            .args(["-n", "60", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let job = Job::new().unwrap();
        job.hold(&child).unwrap();

        let running = tokio::time::timeout(Duration::from_millis(500), child.wait()).await;
        assert!(running.is_err());
        drop(job);

        let ended = tokio::time::timeout(Duration::from_secs(10), child.wait()).await;
        assert!(ended.is_ok());
    }
}
