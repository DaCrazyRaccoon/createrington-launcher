use std::{
    path::PathBuf,
    sync::{Mutex, PoisonError},
};

use serde::Serialize;

use crate::{
    download::Downloader,
    error::{with_causes, InstallError},
    java,
    layout::Layout,
    lock::SharedLock,
    mojang::Mojang,
    progress::{Progress, ProgressSnapshot},
};

/// The part of the install that is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    Java,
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

    /// Installs whatever `minecraft_version` needs and is not installed yet. `expected_java` is the Java major version the app recommends for the pack: a cross-check, Mojang's metadata decides.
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
        let metadata = self
            .mojang
            .version(&self.downloader, minecraft_version)
            .await?;
        let java = metadata.java_version;
        if let Some(expected) = expected_java.filter(|expected| *expected != java.major_version) {
            log::warn!(
                "the app recommends Java {expected} for the pack, Minecraft {minecraft_version} asks for Java {}",
                java.major_version
            );
        }

        self.update(|state| state.step = Some(Step::Java));
        let shared = self.layout.shared();
        if java::installed(&shared, &java.component).await?.is_some() {
            return Ok(());
        }
        let _lock = SharedLock::claim(&shared, || self.update(|state| state.waiting = true))
            .await
            .map_err(InstallError::Disk)?;
        self.update(|state| state.waiting = false);
        java::install(
            &shared,
            &self.downloader,
            &self.mojang,
            &java.component,
            progress,
        )
        .await?;
        Ok(())
    }

    fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use serde_json::json;

    use super::*;
    use crate::{
        hash::Sha1,
        java::tests::{publish_runtime, COMPONENT},
        testing::{scratch_dir, Site},
    };

    fn publish_version(site: &Site, id: &str, component: &str) {
        let page = format!("/versions/{id}.json");
        let metadata = serde_json::to_vec(&json!({
            "id": id,
            "javaVersion": {"component": component, "majorVersion": 21},
        }))
        .unwrap();
        site.page(&page, &metadata);
        let manifest = json!({"versions": [
            {"id": "1.20.1", "url": site.url("/versions/other.json"), "sha1": Sha1::of(b"other").to_string()},
            {"id": id, "url": site.url(&page), "sha1": Sha1::of(&metadata).to_string()},
        ]});
        site.page(
            "/version_manifest_v2.json",
            &serde_json::to_vec(&manifest).unwrap(),
        );
    }

    async fn installer(test: &str) -> (Installer, Site, PathBuf) {
        let root = scratch_dir(test);
        let site = Site::open().await;
        let mojang = publish_runtime(&site, &[("bin/javaw.exe", b"javaw")]);
        publish_version(&site, "1.21.1", COMPONENT);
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
    async fn install_brings_the_java_the_minecraft_version_asks_for() {
        let (installer, site, root) = installer("installer-java").await;
        assert_eq!(installer.status(), idle(0, 0));

        installer.install("1.21.1", Some(21)).await.unwrap();

        let javaw = root
            .join("shared/java")
            .join(COMPONENT)
            .join("bin/javaw.exe");
        assert_eq!(std::fs::read(javaw).unwrap(), b"javaw");
        assert_eq!(installer.status(), idle(5, 5));

        let requests = site.requests().len();
        installer.install("1.21.1", None).await.unwrap();
        assert_eq!(site.requests().len(), requests + 2);
        assert_eq!(installer.status(), idle(0, 0));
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
        let (installer, _site, root) = installer("installer-wait").await;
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
        assert_eq!(installer.status().step, Some(Step::Java));
        assert!(installer.status().running);
        drop(other);

        install.await.unwrap().unwrap();
        assert_eq!(installer.status(), idle(5, 5));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn status_serialises_for_the_ui() {
        let status = InstallStatus {
            running: true,
            step: Some(Step::Java),
            waiting: true,
            progress: ProgressSnapshot { done: 1, total: 2 },
        };
        assert_eq!(
            serde_json::to_string(&status).unwrap(),
            r#"{"running":true,"step":"java","waiting":true,"progress":{"done":1,"total":2}}"#
        );
    }
}
