use std::io;

use tokio::process::{Child, Command};

/// Keeps a child process from outliving the launcher. While it is held the process runs. When it is dropped, or when the launcher ends in whatever way, the system ends the process.
#[cfg(windows)]
pub(crate) struct Job {
    handle: std::os::windows::io::OwnedHandle,
}

/// Keeps a child process from outliving the launcher: the kernel sends it SIGKILL when the thread that started it ends, which is when the launcher ends as long as the process is started from a thread that lives as long as the runtime (a worker of the multi-thread runtime, never `spawn_blocking`). Letting the job go ends nothing, the child's own `kill_on_drop` does that.
#[cfg(target_os = "linux")]
pub(crate) struct Job {
    launcher: u32,
}

/// Nothing ties a child to the launcher on this system.
#[cfg(not(any(windows, target_os = "linux")))]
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

    /// Settles what the process is started with. Windows ties it to the job once it runs, so there is nothing to prepare.
    #[cfg(windows)]
    pub(crate) fn prepare(&self, _command: &mut Command) {}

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

    #[cfg(target_os = "linux")]
    pub(crate) fn new() -> io::Result<Self> {
        Ok(Self {
            launcher: std::process::id(),
        })
    }

    /// Asks the kernel to end the process with the thread that spawns it. It is settled between fork and exec, so it has to be asked for before the process starts, and the spawn must happen on a thread that outlives the install: a short-lived thread would take the process with it.
    #[cfg(target_os = "linux")]
    pub(crate) fn prepare(&self, command: &mut Command) {
        let launcher = self.launcher;
        // SAFETY: the closure only calls prctl, getppid and _exit, which are safe between fork and exec.
        unsafe {
            command.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                    return Err(io::Error::last_os_error());
                }
                if libc::getppid() as u32 != launcher {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn hold(&self, _child: &Child) -> io::Result<()> {
        Ok(())
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    pub(crate) fn new() -> io::Result<Self> {
        Ok(Self)
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    pub(crate) fn prepare(&self, _command: &mut Command) {}

    #[cfg(not(any(windows, target_os = "linux")))]
    pub(crate) fn hold(&self, _child: &Child) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::{process::Stdio, time::Duration};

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

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::{process::Stdio, time::Duration};

    use super::*;

    #[tokio::test]
    async fn prepared_process_starts_and_runs() {
        let job = Job::new().unwrap();
        let mut sleeper = Command::new("sh");
        sleeper
            .args(["-c", "sleep 60"])
            .stdout(Stdio::null())
            .kill_on_drop(true);
        job.prepare(&mut sleeper);
        let mut child = sleeper.spawn().unwrap();
        job.hold(&child).unwrap();

        let running = tokio::time::timeout(Duration::from_millis(500), child.wait()).await;
        assert!(running.is_err());
        child.start_kill().unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(10), child.wait()).await;
        assert!(ended.is_ok());
    }
}
