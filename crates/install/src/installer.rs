use std::{
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use serde::Serialize;

use crate::{
    download::Downloader,
    error::{with_causes, InstallError},
    java::{self, JavaPlan},
    layout::Layout,
    lock::SharedLock,
    minecraft::{self, ClientPlan},
    mojang::Mojang,
    progress::{Progress, ProgressSnapshot},
};

/// The part of the install that is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    Java,
    Minecraft,
}

/// What an install is doing right now, for the UI to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallStatus {
    pub running: bool,
    /// `None` before the first step of a run has started.
    pub step: Option<Step>,
    /// A launcher of another channel is installing and this one waits for it.
    pub waiting: bool,
    /// Counts every step of the run. The total is known before the first step starts.
    pub progress: ProgressSnapshot,
}

#[derive(Default)]
struct State {
    step: Option<Step>,
    waiting: bool,
    progress: Progress,
}

/// Installs what the game needs, one step after the other.
pub struct Installer {
    layout: Layout,
    downloader: Downloader,
    mojang: Mojang,
    running: tokio::sync::Mutex<()>,
    state: Mutex<State>,
}

impl Installer {
    /// `root` is the launcher's local data folder.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, reqwest::Error> {
        Ok(Self::with(root, Downloader::new()?, Mojang::default()))
    }

    fn with(root: impl Into<PathBuf>, downloader: Downloader, mojang: Mojang) -> Self {
        Self {
            layout: Layout::new(root),
            downloader,
            mojang,
            running: tokio::sync::Mutex::new(()),
            state: Mutex::default(),
        }
    }

    pub fn status(&self) -> InstallStatus {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        InstallStatus {
            running: self.running.try_lock().is_err(),
            step: state.step,
            waiting: state.waiting,
            progress: state.progress.snapshot(),
        }
    }

    /// Installs whatever `minecraft_version` needs and is not installed yet. Once everything is installed it asks the servers nothing. `expected_java` is the Java major version the app recommends for the pack: a cross-check, Mojang's metadata decides.
    pub async fn install(
        &self,
        minecraft_version: &str,
        expected_java: Option<u32>,
    ) -> Result<(), InstallError> {
        let _running = self
            .running
            .try_lock()
            .map_err(|_| InstallError::InProgress)?;
        let progress = Progress::new();
        self.update(|state| {
            *state = State {
                progress: progress.clone(),
                ..State::default()
            }
        });

        let result = self.run(minecraft_version, expected_java, &progress).await;
        self.update(|state| {
            state.step = None;
            state.waiting = false;
        });
        if let Err(error) = &result {
            log::error!("install failed: {}", with_causes(error));
        }
        result
    }

    async fn run(
        &self,
        minecraft_version: &str,
        expected_java: Option<u32>,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        let shared = self.layout.shared();
        if is_ready(&shared, minecraft_version).await? {
            return Ok(());
        }
        let _lock = SharedLock::claim(&shared, || self.update(|state| state.waiting = true))
            .await
            .map_err(InstallError::Disk)?;
        self.update(|state| state.waiting = false);

        let (java, client) = self.plan(&shared, minecraft_version, expected_java).await?;
        progress.expect(
            java.as_ref().map_or(0, JavaPlan::size) + client.as_ref().map_or(0, ClientPlan::size),
        );
        if let Some(java) = java {
            self.update(|state| state.step = Some(Step::Java));
            java.install(&self.downloader, progress).await?;
        }
        if let Some(client) = client {
            self.update(|state| state.step = Some(Step::Minecraft));
            client.install(&self.downloader, progress).await?;
        }
        Ok(())
    }

    async fn plan(
        &self,
        shared: &Path,
        minecraft_version: &str,
        expected_java: Option<u32>,
    ) -> Result<(Option<JavaPlan>, Option<ClientPlan>), InstallError> {
        let (version, metadata) = match minecraft::installed(shared, minecraft_version).await? {
            Some(version) => (version, None),
            None => {
                let (version, metadata) = self
                    .mojang
                    .version(&self.downloader, minecraft_version)
                    .await?;
                (version, Some(metadata))
            }
        };
        let needed = &version.java_version;
        if let Some(expected) = expected_java.filter(|expected| *expected != needed.major_version) {
            log::warn!(
                "the app recommends Java {expected} for the pack, Minecraft {minecraft_version} asks for Java {}",
                needed.major_version
            );
        }

        let java = java::plan(shared, &self.downloader, &self.mojang, &needed.component).await?;
        let client = match metadata {
            Some(metadata) => Some(
                minecraft::plan(
                    shared,
                    &self.downloader,
                    &self.mojang,
                    minecraft_version,
                    &version,
                    metadata,
                )
                .await?,
            ),
            None => None,
        };
        Ok((java, client))
    }

    fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

async fn is_ready(shared: &Path, minecraft_version: &str) -> Result<bool, InstallError> {
    let Some(version) = minecraft::installed(shared, minecraft_version).await? else {
        return Ok(false);
    };
    let java = java::installed(shared, &version.java_version.component).await?;
    Ok(java.is_some())
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use super::*;
    use crate::{
        java::tests::{publish_runtime, COMPONENT},
        minecraft::tests::{publish_versions, version, ASSETS},
        testing::{scratch_dir, Site},
    };

    const JAVA_BYTES: u64 = 5;
    const CLIENT_BYTES: u64 = 58;

    async fn installer(test: &str) -> (Installer, Site, PathBuf) {
        let root = scratch_dir(test);
        let site = Site::open().await;
        let mojang = publish_runtime(&site, &[("bin/javaw.exe", b"javaw")]);
        publish_versions(&site, &[version(&site, "1.21.1", ASSETS)]);
        let installer = Installer::with(&root, Downloader::for_tests(), mojang);
        (installer, site, root)
    }

    fn idle(done: u64, total: u64) -> InstallStatus {
        InstallStatus {
            running: false,
            step: None,
            waiting: false,
            progress: ProgressSnapshot { done, total },
        }
    }

    #[tokio::test]
    async fn install_brings_java_and_the_client_and_then_asks_the_servers_nothing() {
        let (installer, site, root) = installer("installer-all").await;
        assert_eq!(installer.status(), idle(0, 0));

        installer.install("1.21.1", Some(21)).await.unwrap();

        let shared = root.join("shared");
        let javaw = shared.join("java").join(COMPONENT).join("bin/javaw.exe");
        assert_eq!(std::fs::read(javaw).unwrap(), b"javaw");
        assert!(shared.join("minecraft/1.21.1/client.jar").is_file());
        let all = JAVA_BYTES + CLIENT_BYTES;
        assert_eq!(installer.status(), idle(all, all));

        let requests = site.requests().len();
        installer.install("1.21.1", None).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert_eq!(installer.status(), idle(0, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn only_the_missing_part_is_installed() {
        let (installer, site, root) = installer("installer-part").await;
        installer.install("1.21.1", None).await.unwrap();
        let shared = root.join("shared");
        std::fs::remove_file(shared.join("java").join(format!("{COMPONENT}.json"))).unwrap();
        let requests = site.requests().len();

        installer.install("1.21.1", None).await.unwrap();

        assert_eq!(installer.status(), idle(JAVA_BYTES, JAVA_BYTES));
        let asked: Vec<_> = site.requests().split_off(requests);
        assert_eq!(asked, ["/all.json", "/runtime/manifest.json"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn version_mojang_does_not_know_is_reported() {
        let (installer, _site, root) = installer("installer-unknown").await;

        let result = installer.install("1.99", None).await;

        assert!(matches!(result, Err(InstallError::UnknownVersion(id)) if id == "1.99"));
        assert_eq!(installer.status(), idle(0, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn second_install_is_refused_while_one_runs() {
        let (installer, _site, root) = installer("installer-twice").await;
        let running = installer.running.lock().await;

        let result = installer.install("1.21.1", None).await;

        assert!(matches!(result, Err(InstallError::InProgress)));
        assert!(installer.status().running);
        drop(running);
        assert!(!installer.status().running);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn install_waits_for_another_launcher_and_says_so() {
        let (installer, site, root) = installer("installer-wait").await;
        let installer = Arc::new(installer);
        let other = SharedLock::try_claim(&root.join("shared"))
            .unwrap()
            .unwrap();

        let install = tokio::spawn({
            let installer = installer.clone();
            async move { installer.install("1.21.1", None).await }
        });
        let waiting = async {
            while !installer.status().waiting {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(10), waiting)
            .await
            .unwrap();
        assert_eq!(
            installer.status(),
            InstallStatus {
                running: true,
                step: None,
                waiting: true,
                progress: ProgressSnapshot { done: 0, total: 0 },
            }
        );
        assert!(site.requests().is_empty());
        drop(other);

        install.await.unwrap().unwrap();
        let all = JAVA_BYTES + CLIENT_BYTES;
        assert_eq!(installer.status(), idle(all, all));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn status_serialises_for_the_ui() {
        let status = InstallStatus {
            running: true,
            step: Some(Step::Minecraft),
            waiting: true,
            progress: ProgressSnapshot { done: 1, total: 2 },
        };
        assert_eq!(
            serde_json::to_string(&status).unwrap(),
            r#"{"running":true,"step":"minecraft","waiting":true,"progress":{"done":1,"total":2}}"#
        );
    }
}
