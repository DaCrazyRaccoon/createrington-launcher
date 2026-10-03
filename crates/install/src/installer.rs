use std::{
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use launcher_core::busy::Busy;
use serde::Serialize;

use crate::{
    download::Downloader,
    error::{with_causes, InstallError},
    java::{self, JavaPlan},
    layout::Layout,
    loader::{self, Loader, LoaderPlan, LoaderSources},
    lock::SharedLock,
    minecraft::{self, ClientPlan},
    mojang::Mojang,
    profile::{self, LaunchProfile},
    progress::{Progress, ProgressSnapshot},
};

/// The part of the install that is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    Java,
    Minecraft,
    Loader,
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

struct Plans {
    java: Option<JavaPlan>,
    java_component: String,
    client: Option<ClientPlan>,
    loader: Option<LoaderPlan>,
}

/// Installs what the game needs, one step after the other.
pub struct Installer {
    layout: Layout,
    downloader: Downloader,
    mojang: Mojang,
    loaders: LoaderSources,
    running: Busy,
    state: Mutex<State>,
}

impl Installer {
    /// `root` is the launcher's local data folder.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, reqwest::Error> {
        Ok(Self::with(
            root,
            Downloader::new()?,
            Mojang::default(),
            LoaderSources::default(),
        ))
    }

    fn with(
        root: impl Into<PathBuf>,
        downloader: Downloader,
        mojang: Mojang,
        loaders: LoaderSources,
    ) -> Self {
        Self {
            layout: Layout::new(root),
            downloader,
            mojang,
            loaders,
            running: Busy::new(),
            state: Mutex::default(),
        }
    }

    pub fn status(&self) -> InstallStatus {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        InstallStatus {
            running: self.running.is_claimed(),
            step: state.step,
            waiting: state.waiting,
            progress: state.progress.snapshot(),
        }
    }

    /// Installs whatever `minecraft_version` and the loader on top of it need and is not installed yet. Once everything is installed it asks the servers nothing. `expected_java` is the Java major version the app recommends for the pack: a cross-check, Mojang's metadata decides.
    pub async fn install(
        &self,
        minecraft_version: &str,
        loader: Option<&Loader>,
        expected_java: Option<u32>,
    ) -> Result<(), InstallError> {
        let _running = self.running.claim().ok_or(InstallError::InProgress)?;
        let progress = Progress::new();
        self.update(|state| {
            *state = State {
                progress: progress.clone(),
                ..State::default()
            }
        });

        let result = self
            .run(minecraft_version, loader, expected_java, &progress)
            .await;
        self.update(|state| {
            state.step = None;
            state.waiting = false;
        });
        if let Err(error) = &result {
            log::error!("install failed: {}", with_causes(error));
        }
        result
    }

    /// How to start `minecraft_version`, with `loader` when one is given. Both have to be installed: call `install` first, which also checks that no file went missing.
    pub async fn profile(
        &self,
        minecraft_version: &str,
        loader: Option<&Loader>,
    ) -> Result<LaunchProfile, InstallError> {
        let shared = self.layout.shared();
        let version = minecraft::installed(&shared, minecraft_version)
            .await?
            .ok_or(InstallError::NotInstalled)?;
        let java = java::installed(&shared, &version.java_version.component)
            .await?
            .ok_or(InstallError::NotInstalled)?;
        let loader = match loader {
            Some(loader) => Some(
                loader::installed(&shared, loader, minecraft_version)
                    .await?
                    .ok_or(InstallError::NotInstalled)?,
            ),
            None => None,
        };
        profile::build(&shared, minecraft_version, &version, &java, loader.as_ref())
    }

    async fn run(
        &self,
        minecraft_version: &str,
        loader: Option<&Loader>,
        expected_java: Option<u32>,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        let shared = self.layout.shared();
        if is_ready(&shared, minecraft_version, loader).await? {
            return Ok(());
        }
        let _lock = SharedLock::claim(&shared, || self.update(|state| state.waiting = true))
            .await
            .map_err(InstallError::Disk)?;
        self.update(|state| state.waiting = false);

        let plans = self
            .plan(&shared, minecraft_version, loader, expected_java)
            .await?;
        progress.expect(
            plans.java.as_ref().map_or(0, JavaPlan::size)
                + plans.client.as_ref().map_or(0, ClientPlan::size)
                + plans.loader.as_ref().map_or(0, LoaderPlan::size),
        );
        if let Some(java) = plans.java {
            self.update(|state| state.step = Some(Step::Java));
            java.install(&self.downloader, progress).await?;
        }
        if let Some(client) = plans.client {
            self.update(|state| state.step = Some(Step::Minecraft));
            client.install(&self.downloader, progress).await?;
        }
        if let Some(loader) = plans.loader {
            self.update(|state| state.step = Some(Step::Loader));
            let java = java::installed(&shared, &plans.java_component)
                .await?
                .ok_or(InstallError::NotInstalled)?;
            loader
                .install(&self.downloader, &java.executable(), progress)
                .await?;
        }
        Ok(())
    }

    async fn plan(
        &self,
        shared: &Path,
        minecraft_version: &str,
        loader: Option<&Loader>,
        expected_java: Option<u32>,
    ) -> Result<Plans, InstallError> {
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
        let loader = match loader {
            Some(loader)
                if loader::installed(shared, loader, minecraft_version)
                    .await?
                    .is_none() =>
            {
                let plan = loader::plan(
                    shared,
                    &self.downloader,
                    &self.loaders,
                    loader,
                    minecraft_version,
                    &version,
                )
                .await?;
                Some(plan)
            }
            _ => None,
        };
        Ok(Plans {
            java,
            java_component: needed.component.clone(),
            client,
            loader,
        })
    }

    fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

async fn is_ready(
    shared: &Path,
    minecraft_version: &str,
    loader: Option<&Loader>,
) -> Result<bool, InstallError> {
    let Some(version) = minecraft::installed(shared, minecraft_version).await? else {
        return Ok(false);
    };
    if java::installed(shared, &version.java_version.component)
        .await?
        .is_none()
    {
        return Ok(false);
    }
    match loader {
        Some(loader) => Ok(loader::installed(shared, loader, minecraft_version)
            .await?
            .is_some()),
        None => Ok(true),
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use serde_json::json;

    use super::*;
    use crate::{
        java::tests::{publish_runtime, COMPONENT},
        minecraft::tests::{publish_versions, version, ASSETS},
        neoforge::tests::{publish, VERSION},
        testing::{scratch_dir, Site},
    };

    const JAVA_BYTES: u64 = 5;
    const CLIENT_BYTES: u64 = 58;

    async fn installer(test: &str) -> (Installer, Site, PathBuf, u64) {
        let root = scratch_dir(test);
        let site = Site::open().await;
        let mojang = publish_runtime(&site, &[("bin/javaw.exe", b"javaw")]);
        publish_versions(&site, &[version(&site, "1.21.1", ASSETS)]);
        let maven = publish(&site, VERSION, "1.21.1", json!([]));
        let loaders = LoaderSources {
            neoforge_maven_url: maven.url,
        };
        let installer = Installer::with(&root, Downloader::for_tests(), mojang, loaders);
        (installer, site, root, maven.size)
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
        let (installer, site, root, _) = installer("installer-all").await;
        assert_eq!(installer.status(), idle(0, 0));

        installer.install("1.21.1", None, Some(21)).await.unwrap();

        let shared = root.join("shared");
        let javaw = shared.join("java").join(COMPONENT).join("bin/javaw.exe");
        assert_eq!(std::fs::read(javaw).unwrap(), b"javaw");
        assert!(shared.join("minecraft/1.21.1/client.jar").is_file());
        let all = JAVA_BYTES + CLIENT_BYTES;
        assert_eq!(installer.status(), idle(all, all));

        let requests = site.requests().len();
        installer.install("1.21.1", None, None).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert_eq!(installer.status(), idle(0, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn only_the_missing_part_is_installed() {
        let (installer, site, root, _) = installer("installer-part").await;
        installer.install("1.21.1", None, None).await.unwrap();
        let shared = root.join("shared");
        std::fs::remove_file(shared.join("java").join(format!("{COMPONENT}.json"))).unwrap();
        let requests = site.requests().len();

        installer.install("1.21.1", None, None).await.unwrap();

        assert_eq!(installer.status(), idle(JAVA_BYTES, JAVA_BYTES));
        let asked: Vec<_> = site.requests().split_off(requests);
        assert_eq!(asked, ["/all.json", "/runtime/manifest.json"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn installed_game_has_a_launch_profile() {
        let (installer, _site, root, _) = installer("installer-profile").await;
        assert!(matches!(
            installer.profile("1.21.1", None).await,
            Err(InstallError::NotInstalled)
        ));

        installer.install("1.21.1", None, None).await.unwrap();
        let profile = installer.profile("1.21.1", None).await.unwrap();

        let shared = root.join("shared");
        assert!(profile
            .java
            .starts_with(shared.join("java").join(COMPONENT)));
        assert_eq!(profile.main_class, "net.minecraft.client.main.Main");
        assert_eq!(profile.jvm_arguments, ["-cp", "${classpath}"]);
        assert_eq!(profile.game_arguments, ["--version", "${version_name}"]);
        assert!(profile.values["classpath"].ends_with("client.jar"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn damaged_game_is_repaired_by_the_next_install() {
        let (installer, _site, root, _) = installer("installer-damaged").await;
        installer.install("1.21.1", None, None).await.unwrap();
        let client = root.join("shared/minecraft/1.21.1/client.jar");
        std::fs::remove_file(&client).unwrap();

        assert!(matches!(
            installer.profile("1.21.1", None).await,
            Err(InstallError::NotInstalled)
        ));
        installer.install("1.21.1", None, None).await.unwrap();

        assert!(client.is_file());
        assert!(installer.profile("1.21.1", None).await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn version_mojang_does_not_know_is_reported() {
        let (installer, _site, root, _) = installer("installer-unknown").await;

        let result = installer.install("1.99", None, None).await;

        assert!(matches!(result, Err(InstallError::UnknownVersion(id)) if id == "1.99"));
        assert_eq!(installer.status(), idle(0, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn second_install_is_refused_while_one_runs() {
        let (installer, _site, root, _) = installer("installer-twice").await;
        let running = installer.running.claim().unwrap();

        let result = installer.install("1.21.1", None, None).await;

        assert!(matches!(result, Err(InstallError::InProgress)));
        assert!(installer.status().running);
        drop(running);
        assert!(!installer.status().running);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn install_waits_for_another_launcher_and_says_so() {
        let (installer, site, root, _) = installer("installer-wait").await;
        let installer = Arc::new(installer);
        let other = SharedLock::try_claim(&root.join("shared"))
            .unwrap()
            .unwrap();

        let install = tokio::spawn({
            let installer = installer.clone();
            async move { installer.install("1.21.1", None, None).await }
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

    fn neoforge() -> Loader {
        Loader::NeoForge(VERSION.into())
    }

    #[tokio::test]
    async fn loader_is_installed_after_the_game_and_changes_how_it_starts() {
        let (installer, site, root, loader_bytes) = installer("installer-loader").await;
        let loader = neoforge();

        installer
            .install("1.21.1", Some(&loader), None)
            .await
            .unwrap();

        let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes;
        assert_eq!(installer.status(), idle(all, all));
        assert!(root
            .join("shared/neoforge")
            .join(format!("{VERSION}.json"))
            .is_file());
        let with_loader = installer.profile("1.21.1", Some(&loader)).await.unwrap();
        assert_eq!(
            with_loader.main_class,
            "cpw.mods.bootstraplauncher.BootstrapLauncher"
        );
        assert_eq!(
            with_loader.values["version_name"],
            format!("neoforge-{VERSION}")
        );
        let plain = installer.profile("1.21.1", None).await.unwrap();
        assert_eq!(plain.main_class, "net.minecraft.client.main.Main");

        let requests = site.requests().len();
        installer
            .install("1.21.1", Some(&loader), None)
            .await
            .unwrap();
        assert_eq!(site.requests().len(), requests);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn loader_is_added_to_a_game_that_is_already_installed() {
        let (installer, site, root, loader_bytes) = installer("installer-loader-later").await;
        let loader = neoforge();
        installer.install("1.21.1", None, None).await.unwrap();
        assert!(matches!(
            installer.profile("1.21.1", Some(&loader)).await,
            Err(InstallError::NotInstalled)
        ));
        let requests = site.requests().len();

        installer
            .install("1.21.1", Some(&loader), None)
            .await
            .unwrap();

        assert_eq!(installer.status(), idle(loader_bytes, loader_bytes));
        let asked: Vec<_> = site.requests().split_off(requests);
        assert!(asked.iter().all(|page| page.starts_with("/maven/")));
        assert!(installer.profile("1.21.1", Some(&loader)).await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn loader_made_for_another_minecraft_version_is_refused() {
        let (installer, site, root, _) = installer("installer-loader-mismatch").await;
        publish_versions(
            &site,
            &[
                version(&site, "1.21.1", ASSETS),
                version(&site, "1.21.4", ASSETS),
            ],
        );
        let loader = neoforge();

        let planned = installer.install("1.21.4", Some(&loader), None).await;
        assert!(matches!(
            planned,
            Err(InstallError::LoaderMismatch { loader, minecraft })
                if loader == format!("NeoForge {VERSION}") && minecraft == "1.21.4"
        ));

        installer
            .install("1.21.1", Some(&loader), None)
            .await
            .unwrap();
        installer.install("1.21.4", None, None).await.unwrap();
        let installed = installer.install("1.21.4", Some(&loader), None).await;
        assert!(matches!(
            installed,
            Err(InstallError::LoaderMismatch { .. })
        ));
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
        assert_eq!(serde_json::to_string(&Step::Loader).unwrap(), r#""loader""#);
    }
}
