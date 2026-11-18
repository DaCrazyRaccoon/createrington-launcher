use std::{collections::HashMap, sync::Arc, time::Duration};

use serde::Serialize;

use crate::{
    installer::{InstallStatus, Installer, RunningDownload},
    installers::Installers,
    instance::InstanceId,
};

const PROGRESS_READ_EVERY: Duration = Duration::from_millis(250);

/// What the installer of one instance is doing, told when it changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct InstanceStatus {
    pub instance: InstanceId,
    pub status: InstallStatus,
}

/// The runs that are on and said what they download, with the revision of the history that holds the ended ones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RunningDownloads {
    pub runs: Vec<RunningDownload>,
    /// `DownloadHistory::revision`.
    pub revision: u64,
}

/// One thing that changed about the runs, as `Installers::follow` tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunsChange {
    /// A run of this instance began, moved on or ended.
    Status(InstanceStatus),
    /// The list of the runs that download, or the history of the ended ones, is another.
    Downloads(RunningDownloads),
}

struct Told {
    statuses: HashMap<InstanceId, InstallStatus>,
    downloads: RunningDownloads,
}

impl Told {
    fn report(
        &mut self,
        statuses: Vec<InstanceStatus>,
        downloads: RunningDownloads,
        tell: &mut impl FnMut(RunsChange),
    ) -> bool {
        let any_running = statuses.iter().any(|now| now.status.running);
        self.statuses.retain(|instance, before| {
            let kept = statuses.iter().any(|now| now.instance == *instance);
            if !kept && before.running {
                tell(RunsChange::Status(InstanceStatus {
                    instance: instance.clone(),
                    status: InstallStatus::idle(),
                }));
            }
            kept
        });
        for now in statuses {
            let before = self.statuses.get(&now.instance);
            let was_running = before.is_some_and(|before| before.running);
            if (now.status.running || was_running) && before != Some(&now.status) {
                self.statuses
                    .insert(now.instance.clone(), now.status.clone());
                tell(RunsChange::Status(now));
            }
        }
        if downloads != self.downloads {
            self.downloads = downloads.clone();
            tell(RunsChange::Downloads(downloads));
        }
        any_running
    }
}

impl Installers {
    /// The runs of every instance that are on and said what they download, with the revision of the history.
    pub fn downloads(&self) -> RunningDownloads {
        RunningDownloads {
            runs: self.running(),
            revision: self.history().revision(),
        }
    }

    fn statuses(&self) -> Vec<InstanceStatus> {
        let installers: Vec<Arc<Installer>> = self.installers().values().cloned().collect();
        installers
            .iter()
            .map(|installer| InstanceStatus {
                instance: installer.instance.id.clone(),
                status: installer.status(),
            })
            .collect()
    }

    /// Follows the runs of every instance for as long as it is polled, and tells `tell` what changed: the status of an instance when its run begins, moves to another step, waits, can no longer be stopped or ends, and `downloads` when it is another. The bytes and files of a run that is on are read four times a second and told when they moved; while nothing runs, nothing is read. It never returns.
    pub async fn follow(&self, mut tell: impl FnMut(RunsChange)) {
        let mut revisions = self.shared.history.revisions();
        let mut told = Told {
            statuses: HashMap::new(),
            downloads: self.downloads(),
        };
        loop {
            let any_running = told.report(self.statuses(), self.downloads(), &mut tell);
            tokio::select! {
                () = self.shared.changes.notified() => {}
                _ = revisions.changed() => {}
                () = tokio::time::sleep(PROGRESS_READ_EVERY), if any_running => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::{
        history::{DownloadAction, DownloadItem, DownloadKind},
        installer::{
            tests::{installers, until, InstallersSetup},
            Step, Stop,
        },
        instance::tests::first_instance,
        progress::ProgressSnapshot,
    };

    fn status(running: bool, step: Option<Step>, done: u64) -> InstallStatus {
        InstallStatus {
            running,
            step,
            waiting: None,
            cancellable: running,
            progress: ProgressSnapshot {
                done,
                total: 10,
                files_done: 0,
                files_total: 0,
            },
        }
    }

    fn of(instance: &InstanceId, status: InstallStatus) -> InstanceStatus {
        InstanceStatus {
            instance: instance.clone(),
            status,
        }
    }

    fn no_downloads(revision: u64) -> RunningDownloads {
        RunningDownloads {
            runs: Vec::new(),
            revision,
        }
    }

    fn told_nothing() -> Told {
        Told {
            statuses: HashMap::new(),
            downloads: no_downloads(0),
        }
    }

    fn item() -> DownloadItem {
        DownloadItem {
            kind: DownloadKind::Mod,
            action: DownloadAction::Install,
            name: "Jade".into(),
            file: "jade.jar".into(),
            icon_url: None,
        }
    }

    #[test]
    fn a_status_is_told_when_a_run_is_on_and_once_more_when_it_ends() {
        let instance: InstanceId = "one".parse().unwrap();
        let mut told = told_nothing();
        let mut changes = Vec::new();
        let mut tell = |change| changes.push(change);

        let resting = of(&instance, status(false, None, 0));
        assert!(!told.report(vec![resting], no_downloads(0), &mut tell));
        let preparing = of(&instance, status(true, Some(Step::Prepare), 0));
        assert!(told.report(vec![preparing.clone()], no_downloads(0), &mut tell));
        assert!(told.report(vec![preparing.clone()], no_downloads(0), &mut tell));
        let downloading = of(&instance, status(true, Some(Step::Pack), 4));
        assert!(told.report(vec![downloading.clone()], no_downloads(0), &mut tell));
        let ended = of(&instance, status(false, None, 10));
        assert!(!told.report(vec![ended.clone()], no_downloads(0), &mut tell));
        assert!(!told.report(vec![ended.clone()], no_downloads(0), &mut tell));

        assert_eq!(
            changes,
            [
                RunsChange::Status(preparing),
                RunsChange::Status(downloading),
                RunsChange::Status(ended),
            ]
        );
    }

    #[test]
    fn an_instance_that_is_gone_while_its_run_was_on_is_told_as_idle() {
        let instance: InstanceId = "one".parse().unwrap();
        let mut told = told_nothing();
        let mut changes = Vec::new();
        let mut tell = |change| changes.push(change);
        let removing = of(&instance, status(true, Some(Step::Remove), 0));
        told.report(vec![removing.clone()], no_downloads(0), &mut tell);

        assert!(!told.report(Vec::new(), no_downloads(0), &mut tell));
        assert!(!told.report(Vec::new(), no_downloads(0), &mut tell));

        assert_eq!(
            changes,
            [
                RunsChange::Status(removing),
                RunsChange::Status(of(&instance, InstallStatus::idle())),
            ]
        );
    }

    #[test]
    fn the_downloads_are_told_when_the_runs_or_the_history_changed() {
        let mut told = told_nothing();
        let mut changes = Vec::new();
        let mut tell = |change| changes.push(change);

        told.report(Vec::new(), no_downloads(0), &mut tell);
        told.report(Vec::new(), no_downloads(1), &mut tell);
        told.report(Vec::new(), no_downloads(1), &mut tell);

        assert_eq!(changes, [RunsChange::Downloads(no_downloads(1))]);
    }

    #[tokio::test]
    async fn a_run_is_followed_from_its_start_to_its_end() {
        let InstallersSetup {
            installers,
            site: _site,
            root,
            ..
        } = installers("runs-followed").await;
        let installers = Arc::new(installers);
        let instance = first_instance(&root).await;
        let installer = installers.of(&instance);
        let changes = Arc::new(Mutex::new(Vec::new()));
        let following = tokio::spawn({
            let (installers, changes) = (installers.clone(), changes.clone());
            async move {
                installers
                    .follow(|change| changes.lock().unwrap().push(change))
                    .await
            }
        });
        let statuses = || -> Vec<InstallStatus> {
            let changes = changes.lock().unwrap();
            let statuses = changes.iter().filter_map(|change| match change {
                RunsChange::Status(now) if now.instance == instance.id => Some(now.status.clone()),
                _ => None,
            });
            statuses.collect()
        };
        let downloads = || -> Vec<RunningDownloads> {
            let changes = changes.lock().unwrap();
            let downloads = changes.iter().filter_map(|change| match change {
                RunsChange::Downloads(now) => Some(now.clone()),
                RunsChange::Status(_) => None,
            });
            downloads.collect()
        };
        let last_status = || statuses().last().cloned();
        let last_downloads = || downloads().last().cloned();
        tokio::time::sleep(PROGRESS_READ_EVERY * 2).await;
        assert!(changes.lock().unwrap().is_empty());

        let (running, progress) = installer.begin(Stop::Possible).unwrap();
        until("a running install", || {
            last_status().is_some_and(|now| now.running)
        })
        .await;
        assert_eq!(statuses().len(), 1);
        assert_eq!(statuses()[0].step, None);
        installer.update_step(Some(Step::Content));
        until("the content step", || {
            last_status().is_some_and(|now| now.step == Some(Step::Content))
        })
        .await;
        installer.declare(vec![item()]).await;
        until("one run", || {
            last_downloads().is_some_and(|now| now.runs.len() == 1)
        })
        .await;
        let declared = downloads()[0].clone();
        assert_eq!(declared.runs[0].instance, instance.id);
        assert_eq!(declared.runs[0].item, item());
        progress.expect(10);
        progress.advance(4);
        until("four bytes done", || {
            last_status().is_some_and(|now| now.progress.done == 4)
        })
        .await;
        assert_eq!(last_status().unwrap().progress.total, 10);
        let _ = installer.finish(running, Ok(())).await;
        until("the install to end", || {
            last_status().is_some_and(|now| !now.running)
        })
        .await;
        until("no run left", || {
            last_downloads().is_some_and(|now| now.runs.is_empty())
        })
        .await;
        tokio::time::sleep(PROGRESS_READ_EVERY * 2).await;
        following.abort();

        let told = statuses();
        assert!(told.windows(2).all(|pair| pair[0] != pair[1]));
        assert!(!told.last().unwrap().running);
        assert_eq!(told.iter().filter(|now| !now.running).count(), 1);
        let stepless = told.iter().filter(|now| now.running && now.step.is_none());
        assert_eq!(stepless.count(), 1, "only the start of the run");
        let listed = downloads();
        assert!(listed.windows(2).all(|pair| pair[0] != pair[1]));
        assert!(listed.last().unwrap().runs.is_empty());
        assert!(listed.last().unwrap().revision > declared.revision);
    }
}
