use std::io;

use tokio::process::{Child, Command};

/// The process the game is started as and every process that one starts. With a wrapper command the first is the wrapper and the game is one of the others. Letting the tree go ends nothing: the game may outlive the launcher.
pub(crate) struct ProcessTree {
    first: Option<u32>,
    #[cfg(windows)]
    job: Option<std::os::windows::io::OwnedHandle>,
}

impl ProcessTree {
    /// Settles what the first process is started with, before it starts: on Unix a process group of its own, on Windows no console window, which would be taken for the window of the game.
    pub(crate) fn prepare(command: &mut Command) {
        #[cfg(unix)]
        command.process_group(0);
        #[cfg(windows)]
        command.creation_flags(crate::hooks::CREATE_NO_WINDOW);
    }

    /// The tree of a process that was just started from a prepared command. When the system refuses to follow what it starts, the tree is that process alone, which is logged.
    pub(crate) fn of(first: &Child) -> Self {
        Self {
            first: first.id(),
            #[cfg(windows)]
            job: job_holding(first)
                .map_err(|error| {
                    log::warn!("could not follow the processes Minecraft starts: {error}")
                })
                .ok(),
        }
    }

    /// The processes of the tree that are running.
    pub(crate) fn processes(&self) -> Vec<u32> {
        #[cfg(windows)]
        if let Some(listed) = self.job.as_ref().and_then(processes_in) {
            return listed;
        }
        #[cfg(target_os = "linux")]
        if let Some(listed) = self.first.and_then(processes_in_group) {
            return listed;
        }
        self.first.into_iter().collect()
    }

    /// Ends every process of the tree. `first` is the process the tree was made of, which is still to be waited for.
    pub(crate) fn end(&self, first: &mut Child) -> io::Result<()> {
        #[cfg(windows)]
        if let Some(job) = &self.job {
            use std::os::windows::io::AsRawHandle;

            use windows_sys::Win32::System::JobObjects::TerminateJobObject;

            // SAFETY: the job is live for as long as the tree holds it.
            if unsafe { TerminateJobObject(job.as_raw_handle(), 1) } != 0 {
                return Ok(());
            }
        }
        #[cfg(unix)]
        if let Some(group) = first.id() {
            // SAFETY: the call takes two plain numbers. The process has not been waited for, so its ID still names it and the group it leads.
            if unsafe { libc::killpg(group as libc::pid_t, libc::SIGKILL) } == 0 {
                return Ok(());
            }
        }
        first.start_kill()
    }
}

#[cfg(windows)]
fn job_holding(process: &Child) -> io::Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW};

    // SAFETY: both pointers may be null: default security and no name.
    let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if job.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `job` is a handle that was just created and that nothing else owns.
    let job = unsafe { OwnedHandle::from_raw_handle(job) };
    let process = process
        .raw_handle()
        .ok_or_else(|| io::Error::other("the process has already ended"))?;
    // SAFETY: the job is live, and `process` is the handle of a child that has not been waited for.
    if unsafe { AssignProcessToJobObject(job.as_raw_handle(), process) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(job)
}

#[cfg(windows)]
const LISTED_AT_MOST: usize = 256;

#[cfg(windows)]
#[repr(C)]
struct Listed {
    assigned: u32,
    listed: u32,
    processes: [usize; LISTED_AT_MOST],
}

#[cfg(windows)]
fn processes_in(job: &std::os::windows::io::OwnedHandle) -> Option<Vec<u32>> {
    use std::{ffi::c_void, os::windows::io::AsRawHandle};

    use windows_sys::Win32::{
        Foundation::ERROR_MORE_DATA,
        System::JobObjects::{JobObjectBasicProcessIdList, QueryInformationJobObject},
    };

    let mut listed = Listed {
        assigned: 0,
        listed: 0,
        processes: [0; LISTED_AT_MOST],
    };
    // SAFETY: the job is live, and the pointer and the length describe `listed`, which has the layout of the system's list and outlives the call.
    let asked = unsafe {
        QueryInformationJobObject(
            job.as_raw_handle(),
            JobObjectBasicProcessIdList,
            &mut listed as *mut Listed as *mut c_void,
            size_of::<Listed>() as u32,
            std::ptr::null_mut(),
        )
    };
    let cut_short = || io::Error::last_os_error().raw_os_error() == Some(ERROR_MORE_DATA as i32);
    if asked == 0 && !cut_short() {
        return None;
    }
    let count = (listed.listed as usize).min(LISTED_AT_MOST);
    Some(
        listed.processes[..count]
            .iter()
            .map(|process| *process as u32)
            .collect(),
    )
}

#[cfg(target_os = "linux")]
fn processes_in_group(group: u32) -> Option<Vec<u32>> {
    let is_running_in_group = |process: &u32| {
        std::fs::read_to_string(format!("/proc/{process}/stat")).is_ok_and(|stat| {
            let after_name = stat.rsplit_once(')').map_or("", |(_, rest)| rest);
            let mut fields = after_name.split_ascii_whitespace();
            let state = fields.next();
            let its_group = fields.nth(1).and_then(|group| group.parse::<u32>().ok());
            state != Some("Z") && its_group == Some(group)
        })
    };
    let listed = std::fs::read_dir("/proc").ok()?;
    Some(
        listed
            .flatten()
            .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
            .filter(is_running_in_group)
            .collect(),
    )
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use std::{process::Stdio, time::Duration};

    use super::*;
    use crate::{
        hooks,
        testing::{hook_script, scratch_dir, wrapper_script},
    };

    async fn until(mut reached: impl FnMut() -> bool) -> bool {
        let waited = async {
            while !reached() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(20), waited)
            .await
            .is_ok()
    }

    #[tokio::test]
    async fn the_tree_holds_what_its_first_process_starts_and_ends_all_of_it() {
        let dir = scratch_dir("process-tree");
        let mut command = Command::new(wrapper_script(&dir));
        command
            .args([&hook_script(&dir), "sleep"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        ProcessTree::prepare(&mut command);
        let mut first = hooks::spawn(&mut command).await.unwrap();
        let tree = ProcessTree::of(&first);
        let wrapper = first.id().unwrap();

        let started = |tree: &ProcessTree| {
            let running = tree.processes();
            running.contains(&wrapper) && running.len() > 1
        };
        assert!(until(|| started(&tree)).await, "{:?}", tree.processes());

        tree.end(&mut first).unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(20), first.wait()).await;
        assert!(ended.is_ok());
        assert!(
            until(|| tree.processes().is_empty()).await,
            "{:?}",
            tree.processes()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn letting_the_tree_go_ends_nothing() {
        let dir = scratch_dir("process-tree-let-go");
        let mut command = Command::new(hook_script(&dir));
        command
            .arg("sleep")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        ProcessTree::prepare(&mut command);
        let mut first = hooks::spawn(&mut command).await.unwrap();

        {
            let _let_go = ProcessTree::of(&first);
        }

        let running = tokio::time::timeout(Duration::from_millis(500), first.wait()).await;
        assert!(running.is_err());
        let again = ProcessTree::of(&first);
        again.end(&mut first).unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(20), first.wait()).await;
        assert!(ended.is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
