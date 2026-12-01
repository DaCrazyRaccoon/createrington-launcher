#[cfg(windows)]
use std::collections::HashMap;
use std::io;

use tokio::process::Command;

use crate::process::First;
#[cfg(windows)]
use crate::process::Opened;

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
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }

    /// The tree of a process that was just started from a prepared command, or of one that was found running, with what it started so far, which blocks. When the system refuses to follow what it starts, the tree is that process alone, which is logged.
    pub(crate) fn of(first: &First) -> Self {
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
    pub(crate) async fn end(&self, first: &mut First) -> io::Result<()> {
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
        if let (Some(group), true) = (first.id(), first.is_held().await) {
            // SAFETY: the call takes two plain numbers. The process is a child that has not been waited for, or one that was just seen running, so its ID still names it and the group it leads.
            if unsafe { libc::killpg(group as libc::pid_t, libc::SIGKILL) } == 0 {
                return Ok(());
            }
        }
        first.kill().await
    }
}

#[cfg(windows)]
fn job_holding(first: &First) -> io::Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW};

    // SAFETY: both pointers may be null: default security and no name.
    let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if job.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `job` is a handle that was just created and that nothing else owns.
    let job = unsafe { OwnedHandle::from_raw_handle(job) };
    let process = match first {
        First::Child(child) => child
            .raw_handle()
            .ok_or_else(|| io::Error::other("the process has already ended"))?,
        First::Found(found) => found.handle().as_raw_handle(),
    };
    // SAFETY: the job is live, and `process` is the handle of a child that has not been waited for or of a process that was opened.
    if unsafe { AssignProcessToJobObject(job.as_raw_handle(), process) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if let First::Found(found) = first {
        hold_started_by(found, &job);
    }
    Ok(job)
}

#[cfg(windows)]
fn hold_started_by(found: &Opened, job: &std::os::windows::io::OwnedHandle) {
    use std::os::windows::io::AsRawHandle;

    use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;

    let mut held = HashMap::from([(found.id(), found.started_at())]);
    loop {
        let fresh: Vec<Opened> = started_processes()
            .into_iter()
            .filter(|(process, _)| !held.contains_key(process))
            .filter_map(|(process, parent)| {
                let parent_started = *held.get(&parent)?;
                // Windows keeps the ID of a parent that is gone, and gives it to another process: an older child is not the game's, and Stop would end it.
                Opened::of(process).filter(|child| child.started_at() >= parent_started)
            })
            .collect();
        if fresh.is_empty() {
            return;
        }
        for child in fresh {
            let process = child.handle().as_raw_handle();
            // SAFETY: both handles are live, and the process was opened with the rights a job asks for.
            if unsafe { AssignProcessToJobObject(job.as_raw_handle(), process) } == 0 {
                let error = io::Error::last_os_error();
                log::warn!("could not follow a process Minecraft started: {error}");
            }
            held.insert(child.id(), child.started_at());
        }
    }
}

#[cfg(windows)]
fn started_processes() -> Vec<(u32, u32)> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    use windows_sys::Win32::{
        Foundation::INVALID_HANDLE_VALUE,
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
    };

    // SAFETY: the call takes plain numbers.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Vec::new();
    }
    // SAFETY: `snapshot` was just made and nothing else owns it.
    let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
    // SAFETY: the entry is plain numbers and characters, for which all zeros is a value.
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut processes = Vec::new();
    // SAFETY: the snapshot is live and `entry` outlives the call, with its size set.
    let mut more = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) };
    while more != 0 {
        processes.push((entry.th32ProcessID, entry.th32ParentProcessID));
        // SAFETY: as for the first.
        more = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) };
    }
    processes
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

    use launcher_testing::{until, Scratch};

    use super::*;
    use crate::{
        hooks,
        testing::{hook_script, wrapper_script},
    };

    #[tokio::test]
    async fn the_tree_holds_what_its_first_process_starts_and_ends_all_of_it() {
        let dir = Scratch::new("process-tree");
        let mut command = Command::new(wrapper_script(&dir));
        command
            .args([&hook_script(&dir), "sleep"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        ProcessTree::prepare(&mut command);
        let mut first = First::Child(Box::new(hooks::spawn(&mut command).await.unwrap()));
        let tree = ProcessTree::of(&first);
        let wrapper = first.id().unwrap();

        let started = |tree: &ProcessTree| {
            let running = tree.processes();
            running.contains(&wrapper) && running.len() > 1
        };
        until("the wrapper and its child in the tree", || started(&tree)).await;

        tree.end(&mut first).await.unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(20), first.wait()).await;
        assert!(ended.is_ok());
        until("the tree to empty", || tree.processes().is_empty()).await;
    }

    #[tokio::test]
    async fn letting_the_tree_go_ends_nothing() {
        let dir = Scratch::new("process-tree-let-go");
        let mut command = Command::new(hook_script(&dir));
        command
            .arg("sleep")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        ProcessTree::prepare(&mut command);
        let mut first = First::Child(Box::new(hooks::spawn(&mut command).await.unwrap()));

        {
            let _let_go = ProcessTree::of(&first);
        }

        let running = tokio::time::timeout(Duration::from_millis(500), first.wait()).await;
        assert!(running.is_err());
        let again = ProcessTree::of(&first);
        again.end(&mut first).await.unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(20), first.wait()).await;
        assert!(ended.is_ok());
    }
}
