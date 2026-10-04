use std::{
    future::Future,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use launcher_api::{ApiError, ErrorCode, Pack, PackSource};
use launcher_core::{
    busy::{Busy, Claimed},
    config::Channel,
};
use serde::Serialize;
use tokio::sync::watch;

use crate::{
    download::Downloader,
    error::{with_causes, InstallError},
    java::{self, JavaPlan},
    layout::Layout,
    loader::{self, Loader, LoaderPlan, LoaderSources},
    lock::SharedLock,
    marker::Recorded,
    minecraft::{self, ClientPlan},
    mojang::Mojang,
    pack::{self, PackRecord},
    profile::{self, LaunchProfile},
    progress::{Progress, ProgressSnapshot},
};

/// The part of the install that is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// A repair is hashing what is installed.
    Verify,
    Java,
    Minecraft,
    Loader,
    Pack,
    /// The game folder of the modpack is being deleted.
    Remove,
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
    /// `cancel` would stop the run. No longer the case once the run replaces the installed release.
    pub cancellable: bool,
    /// Counts every step of the run. The total is known before the first step starts.
    pub progress: ProgressSnapshot,
}

/// What the main action does to the modpack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PackAction {
    Install,
    Update,
    Play,
}

/// The release that is installed next to the newest one, for the UI to name its main action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackState {
    pub action: PackAction,
    pub installed: Option<String>,
    /// `None` while the app could not be asked.
    pub latest: Option<String>,
}

impl PackState {
    fn of(installed: Option<PackRecord>, latest: Option<Pack>) -> Self {
        let action = match (&installed, &latest) {
            (None, _) => PackAction::Install,
            (Some(record), Some(pack)) if !record.is_release(pack) => PackAction::Update,
            (Some(_), _) => PackAction::Play,
        };
        Self {
            action,
            installed: installed.map(|record| record.version),
            latest: latest.map(|pack| pack.version),
        }
    }
}

#[derive(Default)]
struct State {
    step: Option<Step>,
    waiting: bool,
    progress: Progress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Possible,
    Asked,
    TooLate,
}

struct Plans {
    java: Option<JavaPlan>,
    java_component: String,
    client: Option<ClientPlan>,
    loader: Option<LoaderPlan>,
}

impl Plans {
    fn size(&self) -> u64 {
        self.java.as_ref().map_or(0, JavaPlan::size)
            + self.client.as_ref().map_or(0, ClientPlan::size)
            + self.loader.as_ref().map_or(0, LoaderPlan::size)
    }
}

/// Installs what the game needs, one step after the other.
pub struct Installer {
    layout: Layout,
    channel: Channel,
    downloader: Downloader,
    mojang: Mojang,
    loaders: LoaderSources,
    running: Busy,
    state: Mutex<State>,
    stop: watch::Sender<Stop>,
}

impl Installer {
    /// `root` is the launcher's local data folder. The pack goes into the instance of `channel`.
    pub fn new(root: impl Into<PathBuf>, channel: Channel) -> Result<Self, reqwest::Error> {
        Ok(Self::with(
            root,
            channel,
            Downloader::new()?,
            Mojang::default(),
            LoaderSources::default(),
        ))
    }

    fn with(
        root: impl Into<PathBuf>,
        channel: Channel,
        downloader: Downloader,
        mojang: Mojang,
        loaders: LoaderSources,
    ) -> Self {
        Self {
            layout: Layout::new(root),
            channel,
            downloader,
            mojang,
            loaders,
            running: Busy::new(),
            state: Mutex::default(),
            stop: watch::Sender::new(Stop::Possible),
        }
    }

    pub fn status(&self) -> InstallStatus {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let running = self.running.is_claimed();
        InstallStatus {
            running,
            step: state.step,
            waiting: state.waiting,
            cancellable: running && *self.stop.borrow() == Stop::Possible,
            progress: state.progress.snapshot(),
        }
    }

    /// Stops the running install or repair, which then ends with `InstallError::Cancelled`. What it has downloaded stays, and the next run continues from there. `false` when nothing is running or when the run is already replacing the installed release, which it finishes.
    pub fn cancel(&self) -> bool {
        if !self.running.is_claimed() {
            return false;
        }
        self.stop.send_if_modified(|stop| {
            let possible = *stop == Stop::Possible;
            if possible {
                *stop = Stop::Asked;
            }
            possible
        });
        *self.stop.borrow() == Stop::Asked
    }

    /// Compares the installed release with the newest one and downloads nothing. When the app cannot be asked, an installed release is offered as it is.
    pub async fn pack_state(&self, source: &impl PackSource) -> Result<PackState, InstallError> {
        let instance = self.layout.instance(self.channel);
        let installed = pack::record(&instance).await;
        let latest = match source.latest_pack().await {
            Ok(pack) => Some(pack),
            Err(error) if is_definite(&error) => return Err(error.into()),
            Err(error) => {
                log::warn!(
                    "the app did not say which release is the newest: {}",
                    with_causes(&error)
                );
                None
            }
        };
        Ok(PackState::of(installed, latest))
    }

    /// The main action for what is installed, without asking the app which release is the newest.
    pub async fn installed_state(&self) -> PackState {
        let instance = self.layout.instance(self.channel);
        PackState::of(pack::record(&instance).await, None)
    }

    /// Installs the newest release of the modpack and whatever it runs on: Java, Minecraft and the loader. A release that is already installed is updated to the newest one. Once all of it is installed, the only question left is which release is the newest. When the app cannot be asked, a release that is completely installed counts as ready.
    pub async fn install(&self, source: &impl PackSource) -> Result<(), InstallError> {
        let (_running, progress) = self.begin(Stop::Possible)?;
        let result = self
            .unless_cancelled(self.run(source, &progress, false))
            .await;
        self.finish(result)
    }

    /// Checks every installed file against its hash and installs again whatever is damaged. The files the pack ships next to its mods go back to the pack's version, except the ones that belong to the player.
    pub async fn repair(&self, source: &impl PackSource) -> Result<(), InstallError> {
        let (_running, progress) = self.begin(Stop::Possible)?;
        let result = self
            .unless_cancelled(self.run(source, &progress, true))
            .await;
        self.finish(result)
    }

    /// Deletes the game folder of the modpack with everything in it: the pack's files and the player's own worlds, settings and screenshots. What the game runs on stays in the shared folder. Cannot be cancelled.
    pub async fn remove(&self) -> Result<(), InstallError> {
        let _running = self.begin(Stop::TooLate)?;
        self.update(|state| state.step = Some(Step::Remove));
        let instance = self.layout.instance(self.channel);
        let result = pack::remove(&instance).await;
        self.update(|state| state.step = None);
        match &result {
            Ok(()) => log::info!("removed the game folder of the modpack"),
            Err(error) => log::error!("removal failed: {}", with_causes(error)),
        }
        result
    }

    /// How to start the installed release of the modpack. Call `install` first, which also checks that no file went missing.
    pub async fn profile(&self) -> Result<LaunchProfile, InstallError> {
        let instance = self.layout.instance(self.channel);
        let record = pack::record(&instance)
            .await
            .ok_or(InstallError::NotInstalled)?;
        let loader = Loader::parse(&record.loader)?;
        self.profile_of(&record.minecraft_version, Some(&loader))
            .await
    }

    #[cfg(test)]
    async fn install_game(
        &self,
        minecraft_version: &str,
        loader: Option<&Loader>,
        expected_java: Option<u32>,
    ) -> Result<(), InstallError> {
        let (_running, progress) = self.begin(Stop::Possible)?;
        let shared = self.layout.shared();
        let run = async {
            if is_ready(&shared, minecraft_version, loader).await? {
                return Ok(());
            }
            let _lock = self.lock(&shared).await?;
            let plans = self
                .plan(&shared, minecraft_version, loader, expected_java)
                .await?;
            progress.expect(plans.size());
            self.execute(plans, &shared, &progress).await
        };
        let result = self.unless_cancelled(run).await;
        self.finish(result)
    }

    fn begin(&self, stop: Stop) -> Result<(Claimed<'_>, Progress), InstallError> {
        let running = self.running.claim().ok_or(InstallError::InProgress)?;
        self.stop.send_replace(stop);
        let progress = Progress::new();
        self.update(|state| {
            *state = State {
                progress: progress.clone(),
                ..State::default()
            }
        });
        Ok((running, progress))
    }

    fn finish(&self, result: Result<(), InstallError>) -> Result<(), InstallError> {
        self.update(|state| {
            state.step = None;
            state.waiting = false;
        });
        match &result {
            Ok(()) => {}
            Err(InstallError::Cancelled) => log::info!("install cancelled"),
            Err(error) => log::error!("install failed: {}", with_causes(error)),
        }
        result
    }

    async fn unless_cancelled(
        &self,
        run: impl Future<Output = Result<(), InstallError>>,
    ) -> Result<(), InstallError> {
        let mut stop = self.stop.subscribe();
        tokio::select! {
            biased;
            _ = stop.wait_for(|stop| *stop == Stop::Asked) => Err(InstallError::Cancelled),
            result = run => result,
        }
    }

    fn pass_the_last_stop(&self) -> Result<(), InstallError> {
        let passed = self.stop.send_if_modified(|stop| {
            let possible = *stop == Stop::Possible;
            if possible {
                *stop = Stop::TooLate;
            }
            possible
        });
        if passed {
            Ok(())
        } else {
            Err(InstallError::Cancelled)
        }
    }

    async fn profile_of(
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
        source: &impl PackSource,
        progress: &Progress,
        repair: bool,
    ) -> Result<(), InstallError> {
        let shared = self.layout.shared();
        let instance = self.layout.instance(self.channel);
        let installed = pack::record(&instance).await;
        let pack = match source.latest_pack().await {
            Ok(pack) => pack,
            Err(error) if is_definite(&error) => return Err(error.into()),
            Err(error) => {
                log::warn!(
                    "the app did not say which release is the newest: {}",
                    with_causes(&error)
                );
                if repair {
                    return Err(match InstallError::from(error) {
                        InstallError::AppUnavailable => InstallError::RepairUnavailable,
                        other => other,
                    });
                }
                if installed_is_ready(&shared, &instance, installed).await? {
                    return Ok(());
                }
                return Err(error.into());
            }
        };
        let loader = Loader::parse(&pack.mod_loader.id)?;
        let minecraft_version = pack.minecraft_version.as_str();
        if let Some(record) = installed.filter(|_| !repair) {
            if record.is_release(&pack)
                && !pack::under_way(&instance).await
                && record.intact(&instance).await
                && is_ready(&shared, minecraft_version, Some(&loader)).await?
            {
                return Ok(());
            }
            if !record.is_release(&pack) {
                log::info!(
                    "release {} is installed and release {} is out",
                    record.version,
                    pack.version
                );
            }
        }

        let _lock = self.lock(&shared).await?;
        if repair {
            self.update(|state| state.step = Some(Step::Verify));
            self.check(&shared, minecraft_version, &loader, progress)
                .await?;
        }
        let game = self
            .plan(
                &shared,
                minecraft_version,
                Some(&loader),
                Some(pack.java_major_version),
            )
            .await?;
        if !repair {
            self.update(|state| state.step = Some(Step::Pack));
        }
        let checked = repair.then_some(progress);
        let pack = pack::plan(&instance, &self.downloader, source, &pack, checked).await?;
        progress.expect(game.size() + pack.size());
        self.execute(game, &shared, progress).await?;
        self.update(|state| state.step = Some(Step::Pack));
        pack.install(&self.downloader, progress, || self.pass_the_last_stop())
            .await
    }

    async fn check(
        &self,
        shared: &Path,
        minecraft_version: &str,
        loader: &Loader,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        let mut parts = Vec::new();
        if let Some(version) = minecraft::installed(shared, minecraft_version).await? {
            parts.extend(java::recorded(shared, &version.java_version.component).await?);
            parts.extend(minecraft::recorded(shared, minecraft_version).await?);
        }
        parts.extend(loader::recorded(shared, loader).await?);
        progress.expect(parts.iter().map(Recorded::size).sum());
        for part in parts {
            part.check(progress).await.map_err(InstallError::Disk)?;
        }
        Ok(())
    }

    async fn lock(&self, shared: &Path) -> Result<SharedLock, InstallError> {
        let lock = SharedLock::claim(shared, || self.update(|state| state.waiting = true))
            .await
            .map_err(InstallError::Disk)?;
        self.update(|state| state.waiting = false);
        Ok(lock)
    }

    async fn execute(
        &self,
        plans: Plans,
        shared: &Path,
        progress: &Progress,
    ) -> Result<(), InstallError> {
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
            let java = java::installed(shared, &plans.java_component)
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

fn is_definite(error: &ApiError) -> bool {
    matches!(error, ApiError::SignedOut { .. })
        || matches!(
            error.code(),
            Some(
                ErrorCode::PackUnavailable
                    | ErrorCode::AuthRequired
                    | ErrorCode::TokenExpired
                    | ErrorCode::InvalidToken
                    | ErrorCode::InvalidRefreshToken
                    | ErrorCode::NotAMember
                    | ErrorCode::Banned
            )
        )
}

async fn installed_is_ready(
    shared: &Path,
    instance: &Path,
    installed: Option<PackRecord>,
) -> Result<bool, InstallError> {
    let Some(record) = installed else {
        return Ok(false);
    };
    let loader = Loader::parse(&record.loader)?;
    let ready = record.intact(instance).await
        && is_ready(shared, &record.minecraft_version, Some(&loader)).await?;
    if ready {
        log::warn!(
            "release {} is installed and is started without asking the app",
            record.version
        );
    }
    Ok(ready)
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
        pack::tests::{
            publish_pack, released_as, FakeSource, Listed, MODS, MODS_BYTES, OVERRIDES,
            OVERRIDES_BYTES,
        },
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
        let installer = Installer::with(
            &root,
            Channel::Dev,
            Downloader::for_tests(),
            mojang,
            loaders,
        );
        (installer, site, root, maven.size)
    }

    async fn until(condition: impl Fn() -> bool) {
        let waiting = async {
            while !condition() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(10), waiting)
            .await
            .expect("the condition must come true");
    }

    fn idle(done: u64, total: u64) -> InstallStatus {
        InstallStatus {
            running: false,
            step: None,
            waiting: false,
            cancellable: false,
            progress: ProgressSnapshot { done, total },
        }
    }

    #[tokio::test]
    async fn install_brings_java_and_the_client_and_then_asks_the_servers_nothing() {
        let (installer, site, root, _) = installer("installer-all").await;
        assert_eq!(installer.status(), idle(0, 0));

        installer
            .install_game("1.21.1", None, Some(21))
            .await
            .unwrap();

        let shared = root.join("shared");
        let javaw = shared.join("java").join(COMPONENT).join("bin/javaw.exe");
        assert_eq!(std::fs::read(javaw).unwrap(), b"javaw");
        assert!(shared.join("minecraft/1.21.1/client.jar").is_file());
        let all = JAVA_BYTES + CLIENT_BYTES;
        assert_eq!(installer.status(), idle(all, all));

        let requests = site.requests().len();
        installer.install_game("1.21.1", None, None).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert_eq!(installer.status(), idle(0, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn only_the_missing_part_is_installed() {
        let (installer, site, root, _) = installer("installer-part").await;
        installer.install_game("1.21.1", None, None).await.unwrap();
        let shared = root.join("shared");
        std::fs::remove_file(shared.join("java").join(format!("{COMPONENT}.json"))).unwrap();
        let requests = site.requests().len();

        installer.install_game("1.21.1", None, None).await.unwrap();

        assert_eq!(installer.status(), idle(JAVA_BYTES, JAVA_BYTES));
        let asked: Vec<_> = site.requests().split_off(requests);
        assert_eq!(asked, ["/all.json", "/runtime/manifest.json"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn installed_game_has_a_launch_profile() {
        let (installer, _site, root, _) = installer("installer-profile").await;
        assert!(matches!(
            installer.profile_of("1.21.1", None).await,
            Err(InstallError::NotInstalled)
        ));

        installer.install_game("1.21.1", None, None).await.unwrap();
        let profile = installer.profile_of("1.21.1", None).await.unwrap();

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
        installer.install_game("1.21.1", None, None).await.unwrap();
        let client = root.join("shared/minecraft/1.21.1/client.jar");
        std::fs::remove_file(&client).unwrap();

        assert!(matches!(
            installer.profile_of("1.21.1", None).await,
            Err(InstallError::NotInstalled)
        ));
        installer.install_game("1.21.1", None, None).await.unwrap();

        assert!(client.is_file());
        assert!(installer.profile_of("1.21.1", None).await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn version_mojang_does_not_know_is_reported() {
        let (installer, _site, root, _) = installer("installer-unknown").await;

        let result = installer.install_game("1.99", None, None).await;

        assert!(matches!(result, Err(InstallError::UnknownVersion(id)) if id == "1.99"));
        assert_eq!(installer.status(), idle(0, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn second_install_is_refused_while_one_runs() {
        let (installer, _site, root, _) = installer("installer-twice").await;
        let running = installer.running.claim().unwrap();

        let result = installer.install_game("1.21.1", None, None).await;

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
            async move { installer.install_game("1.21.1", None, None).await }
        });
        until(|| installer.status().waiting).await;
        assert_eq!(
            installer.status(),
            InstallStatus {
                running: true,
                step: None,
                waiting: true,
                cancellable: true,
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

    #[tokio::test]
    async fn cancel_ends_an_install_that_waits_for_another_launcher() {
        let (installer, site, root, _) = installer("installer-cancel-wait").await;
        let other = SharedLock::try_claim(&root.join("shared"))
            .unwrap()
            .unwrap();
        assert!(!installer.cancel());

        let (result, cancelled) =
            tokio::join!(installer.install_game("1.21.1", None, None), async {
                until(|| installer.status().waiting).await;
                assert!(installer.status().cancellable);
                installer.cancel()
            });

        assert!(cancelled);
        assert!(matches!(result, Err(InstallError::Cancelled)));
        assert_eq!(installer.status(), idle(0, 0));
        assert!(site.requests().is_empty());
        assert!(!installer.cancel());

        drop(other);
        installer.install_game("1.21.1", None, None).await.unwrap();
        let all = JAVA_BYTES + CLIENT_BYTES;
        assert_eq!(installer.status(), idle(all, all));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn cancel_is_refused_once_the_installed_release_is_being_replaced() {
        let (installer, _site, root, _) = installer("installer-cancel-late").await;
        {
            let _running = installer.begin(Stop::Possible).unwrap();
            assert!(installer.status().cancellable);
            installer.pass_the_last_stop().unwrap();

            assert!(!installer.status().cancellable);
            assert!(!installer.cancel());
            assert!(installer.status().running);
        }

        let _running = installer.begin(Stop::Possible).unwrap();
        assert!(installer.cancel());
        assert!(installer.cancel());
        assert!(!installer.status().cancellable);
        assert!(matches!(
            installer.pass_the_last_stop(),
            Err(InstallError::Cancelled)
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn neoforge() -> Loader {
        Loader::NeoForge(VERSION.into())
    }

    const PACK_BYTES: u64 = MODS_BYTES + OVERRIDES_BYTES;

    fn pack(site: &Site) -> FakeSource {
        let loader = format!("neoforge-{VERSION}");
        publish_pack(site, "1.21.1", &loader, &MODS, OVERRIDES)
    }

    fn asked(source: &FakeSource) -> usize {
        source.asked.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn unreachable(source: &FakeSource, unreachable: bool) {
        source
            .unreachable
            .store(unreachable, std::sync::atomic::Ordering::SeqCst);
    }

    #[tokio::test]
    async fn pack_is_installed_with_what_it_runs_on_and_then_only_the_app_is_asked() {
        let (installer, site, root, loader_bytes) = installer("installer-pack").await;
        let source = pack(&site);
        assert!(matches!(
            installer.profile().await,
            Err(InstallError::NotInstalled)
        ));

        installer.install(&source).await.unwrap();

        let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes + PACK_BYTES;
        assert_eq!(installer.status(), idle(all, all));
        let instance = root.join("instances").join("dev");
        assert!(instance.join("mods/create.jar").is_file());
        assert!(instance.join("pack.json").is_file());
        let profile = installer.profile().await.unwrap();
        assert_eq!(
            profile.main_class,
            "cpw.mods.bootstraplauncher.BootstrapLauncher"
        );
        assert_eq!(
            profile.values["version_name"],
            format!("neoforge-{VERSION}")
        );

        let requests = site.requests().len();
        let questions = asked(&source);
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert_eq!(asked(&source), questions + 1);
        assert_eq!(installer.status(), idle(0, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn cancelled_install_keeps_its_downloads_and_the_next_one_brings_only_the_rest() {
        let (installer, site, root, _) = installer("installer-cancel-download").await;
        let source = pack(&site);
        let instance = root.join("instances/dev");
        let staged = instance.join("pack.new");
        let asked_for = |page: &str| {
            let requests = site.requests();
            requests.iter().filter(|request| *request == page).count()
        };
        site.hold("/files/13");

        let (result, cancelled) = tokio::join!(installer.install(&source), async {
            until(|| {
                asked_for("/files/13") == 1
                    && staged.join("mods/create.jar").is_file()
                    && staged.join("mods/optional.jar.disabled").is_file()
                    && staged.join("shaderpacks/shader.zip").is_file()
            })
            .await;
            let status = installer.status();
            assert_eq!(status.step, Some(Step::Pack));
            assert!(status.cancellable);
            installer.cancel()
        });

        assert!(cancelled);
        assert!(matches!(result, Err(InstallError::Cancelled)));
        assert!(!installer.status().running);
        assert!(matches!(
            installer.profile().await,
            Err(InstallError::NotInstalled)
        ));
        assert!(staged.join("mods/create.jar").is_file());
        assert!(!instance.join("mods").exists());

        site.release("/files/13");
        let requests = site.requests().len();
        installer.install(&source).await.unwrap();

        assert_eq!(site.requests().split_off(requests), ["/files/13"]);
        assert!(instance.join("resourcepacks/faithful.zip").is_file());
        assert!(instance.join("mods/create.jar").is_file());
        assert!(!staged.exists());
        assert!(installer.profile().await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn removed_modpack_leaves_what_it_runs_on_and_is_installed_again_from_the_pack_alone() {
        let (installer, site, root, _) = installer("installer-remove").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        std::fs::create_dir_all(instance.join("saves/world")).unwrap();
        std::fs::write(instance.join("saves/world/level.dat"), b"a world").unwrap();

        installer.remove().await.unwrap();

        assert!(!instance.exists());
        assert_eq!(installer.status(), idle(0, 0));
        assert!(matches!(
            installer.profile().await,
            Err(InstallError::NotInstalled)
        ));
        assert_eq!(
            installer.installed_state().await.action,
            PackAction::Install
        );
        assert!(root.join("shared/minecraft/1.21.1/client.jar").is_file());

        let requests = site.requests().len();
        installer.install(&source).await.unwrap();

        let asked = site.requests().split_off(requests);
        assert!(!asked.is_empty());
        assert!(
            asked
                .iter()
                .all(|page| page.starts_with("/files/") || page == "/pack/pack.zip"),
            "{asked:?}"
        );
        assert!(installer.profile().await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn remove_is_refused_while_an_install_runs_and_cannot_be_cancelled() {
        let (installer, _site, root, _) = installer("installer-remove-busy").await;
        {
            let _running = installer.running.claim().unwrap();
            assert!(matches!(
                installer.remove().await,
                Err(InstallError::InProgress)
            ));
        }

        let _running = installer.begin(Stop::TooLate).unwrap();
        assert!(!installer.status().cancellable);
        assert!(!installer.cancel());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn installed_release_is_ready_while_the_app_cannot_be_asked() {
        let (installer, site, root, _) = installer("installer-pack-offline").await;
        let source = pack(&site);

        unreachable(&source, true);
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::AppUnavailable)
        ));
        assert!(site.requests().is_empty());

        unreachable(&source, false);
        installer.install(&source).await.unwrap();
        let requests = site.requests().len();

        unreachable(&source, true);
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert!(installer.profile().await.is_ok());

        unreachable(&source, false);
        for status in [502, 503, 429] {
            *source.refusal.lock().unwrap() = Some((status, None));
            installer.install(&source).await.unwrap();
        }
        assert_eq!(site.requests().len(), requests);

        std::fs::remove_file(root.join("instances/dev/mods/create.jar")).unwrap();
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::App(_))
        ));
        *source.refusal.lock().unwrap() = None;
        unreachable(&source, true);
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::AppUnavailable)
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn pack_state_names_the_main_action_and_downloads_nothing() {
        let (installer, site, root, _) = installer("installer-pack-state").await;
        let source = pack(&site);
        let release = source.pack.lock().unwrap().version.clone();
        let state = |action, installed: Option<&str>, latest: Option<&str>| PackState {
            action,
            installed: installed.map(str::to_owned),
            latest: latest.map(str::to_owned),
        };

        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Install, None, Some(&release))
        );
        unreachable(&source, true);
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Install, None, None)
        );
        let questions = asked(&source);
        assert_eq!(
            installer.installed_state().await,
            state(PackAction::Install, None, None)
        );
        assert_eq!(asked(&source), questions);
        assert!(site.requests().is_empty());

        unreachable(&source, false);
        installer.install(&source).await.unwrap();
        let requests = site.requests().len();
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Play, Some(&release), Some(&release))
        );
        unreachable(&source, true);
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Play, Some(&release), None)
        );

        let questions = asked(&source);
        assert_eq!(
            installer.installed_state().await,
            state(PackAction::Play, Some(&release), None)
        );
        assert_eq!(asked(&source), questions);

        unreachable(&source, false);
        let source = released_as(source, &release, 9020000);
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Update, Some(&release), Some(&release))
        );
        let source = released_as(source, "1.3.4", 9020000);
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Update, Some(&release), Some("1.3.4"))
        );
        *source.refusal.lock().unwrap() = Some((404, Some(ErrorCode::PackUnavailable)));
        assert!(matches!(
            installer.pack_state(&source).await,
            Err(InstallError::NoPack)
        ));
        assert_eq!(site.requests().len(), requests);
        assert!(!root.join("instances/dev/pack.new").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn newer_release_is_installed_over_the_one_that_is_there() {
        let (installer, site, root, _) = installer("installer-pack-update").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let mods = root.join("instances/dev/mods");

        let loader = format!("neoforge-{VERSION}");
        let files = [
            Listed::new(11, "create.jar", b"create mod"),
            Listed::new(41, "added.jar", b"added"),
        ];
        let source = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);
        let source = released_as(source, "1.3.4", 9020000);
        site.remove("/files/41");
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::Service { status: 404 })
        ));
        assert!(!mods.join("added.jar").exists());

        unreachable(&source, true);
        installer.install(&source).await.unwrap();
        assert!(installer.profile().await.is_ok());
        assert!(mods.join("optional.jar.disabled").is_file());

        unreachable(&source, false);
        site.page("/files/41", b"added");
        installer.install(&source).await.unwrap();

        assert_eq!(
            installer.status(),
            idle(5 + OVERRIDES_BYTES, 5 + OVERRIDES_BYTES)
        );
        assert!(mods.join("added.jar").is_file());
        assert!(mods.join("create.jar").is_file());
        assert!(!mods.join("optional.jar.disabled").exists());
        assert!(installer.profile().await.is_ok());

        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn release_that_was_withdrawn_leaves_nothing_next_to_the_installed_one() {
        let (installer, site, root, _) = installer("installer-pack-withdrawn").await;
        installer.install(&pack(&site)).await.unwrap();
        let instance = root.join("instances/dev");

        let loader = format!("neoforge-{VERSION}");
        let files = [
            Listed::new(11, "create.jar", b"create mod"),
            Listed::new(41, "added.jar", b"added"),
            Listed {
                served: false,
                ..Listed::new(21, "blocked.jar", b"blocked mod")
            },
        ];
        let withdrawn = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);
        let withdrawn = released_as(withdrawn, "1.3.4", 9020000);
        assert!(matches!(
            installer.install(&withdrawn).await,
            Err(InstallError::ManualFiles(_))
        ));
        std::fs::write(instance.join("mods/blocked.jar"), b"blocked mod").unwrap();
        assert!(instance.join("pack.new/mods/added.jar").is_file());

        let source = pack(&site);
        installer.install(&source).await.unwrap();

        assert!(!instance.join("mods/blocked.jar").exists());
        assert!(!instance.join("mods/added.jar").exists());
        assert!(!instance.join("pack.installing.json").exists());
        assert!(!instance.join("pack.new").exists());
        assert!(instance.join("mods/optional.jar.disabled").is_file());
        assert!(installer.profile().await.is_ok());

        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert_eq!(installer.status(), idle(0, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn repair_finds_the_files_that_kept_their_size_in_every_part() {
        let (installer, site, root, _) = installer("installer-repair").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let javaw = root
            .join("shared/java")
            .join(COMPONENT)
            .join("bin/javaw.exe");
        let client = root.join("shared/minecraft/1.21.1/client.jar");
        let create = root.join("instances/dev/mods/create.jar");
        let sound: Vec<_> = [&javaw, &client, &create]
            .map(|file| std::fs::read(file).unwrap())
            .into();
        for (file, contents) in [&javaw, &client, &create].into_iter().zip(&sound) {
            std::fs::write(file, vec![b'x'; contents.len()]).unwrap();
        }

        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert_eq!(std::fs::read(&javaw).unwrap(), b"xxxxx");

        installer.repair(&source).await.unwrap();

        for (file, contents) in [&javaw, &client, &create].into_iter().zip(&sound) {
            assert_eq!(&std::fs::read(file).unwrap(), contents);
        }
        let status = installer.status();
        assert!(!status.running);
        assert_eq!(status.step, None);
        assert_eq!(status.progress.done, status.progress.total);
        assert!(status.progress.total > JAVA_BYTES + CLIENT_BYTES + PACK_BYTES);
        assert!(installer.profile().await.is_ok());

        let requests = site.requests().len();
        installer.repair(&source).await.unwrap();
        let asked: Vec<_> = site.requests().split_off(requests);
        assert!(asked.is_empty(), "{asked:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn repair_needs_the_app_even_when_a_release_is_installed() {
        let (installer, site, root, _) = installer("installer-repair-offline").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();

        unreachable(&source, true);
        let result = installer.repair(&source).await;

        assert!(matches!(result, Err(InstallError::RepairUnavailable)));
        assert_eq!(result.unwrap_err().kind(), "app-unavailable");
        assert!(installer.profile().await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn refusal_of_the_app_is_told_apart_from_an_app_that_is_down() {
        let (installer, site, root, _) = installer("installer-pack-refused").await;
        let source = pack(&site);

        *source.refusal.lock().unwrap() = Some((401, Some(ErrorCode::AuthRequired)));
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::SignedOut)
        ));
        *source.refusal.lock().unwrap() = Some((403, Some(ErrorCode::Banned)));
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::Banned)
        ));
        *source.refusal.lock().unwrap() = Some((404, Some(ErrorCode::PackUnavailable)));
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::NoPack)
        ));
        *source.refusal.lock().unwrap() = None;

        source.pack.lock().unwrap().mod_loader.id = "fabric-0.16.5".into();
        let result = installer.install(&source).await;
        assert!(
            matches!(result, Err(InstallError::UnsupportedLoader(name)) if name == "fabric-0.16.5")
        );
        assert!(site.requests().is_empty());
        assert_eq!(installer.status(), idle(0, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn file_the_player_has_to_fetch_stops_the_install_after_the_game_is_there() {
        let (installer, site, root, _) = installer("installer-pack-manual").await;
        let loader = format!("neoforge-{VERSION}");
        let files = [
            Listed::new(11, "create.jar", b"create mod"),
            Listed {
                served: false,
                ..Listed::new(21, "blocked.jar", b"blocked mod")
            },
        ];
        let source = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);

        let result = installer.install(&source).await;

        assert!(
            matches!(&result, Err(InstallError::ManualFiles(names)) if names == &["blocked.jar"])
        );
        assert!(root.join("shared/minecraft/1.21.1/client.jar").is_file());
        assert!(matches!(
            installer.profile().await,
            Err(InstallError::NotInstalled)
        ));
        assert_eq!(installer.status().step, None);

        let mods = root.join("instances/dev/mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("blocked.jar"), b"blocked mod").unwrap();
        installer.install(&source).await.unwrap();
        assert!(installer.profile().await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn loader_is_installed_after_the_game_and_changes_how_it_starts() {
        let (installer, site, root, loader_bytes) = installer("installer-loader").await;
        let loader = neoforge();

        installer
            .install_game("1.21.1", Some(&loader), None)
            .await
            .unwrap();

        let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes;
        assert_eq!(installer.status(), idle(all, all));
        assert!(root
            .join("shared/neoforge")
            .join(format!("{VERSION}.json"))
            .is_file());
        let with_loader = installer.profile_of("1.21.1", Some(&loader)).await.unwrap();
        assert_eq!(
            with_loader.main_class,
            "cpw.mods.bootstraplauncher.BootstrapLauncher"
        );
        assert_eq!(
            with_loader.values["version_name"],
            format!("neoforge-{VERSION}")
        );
        let plain = installer.profile_of("1.21.1", None).await.unwrap();
        assert_eq!(plain.main_class, "net.minecraft.client.main.Main");

        let requests = site.requests().len();
        installer
            .install_game("1.21.1", Some(&loader), None)
            .await
            .unwrap();
        assert_eq!(site.requests().len(), requests);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn loader_is_added_to_a_game_that_is_already_installed() {
        let (installer, site, root, loader_bytes) = installer("installer-loader-later").await;
        let loader = neoforge();
        installer.install_game("1.21.1", None, None).await.unwrap();
        assert!(matches!(
            installer.profile_of("1.21.1", Some(&loader)).await,
            Err(InstallError::NotInstalled)
        ));
        let requests = site.requests().len();

        installer
            .install_game("1.21.1", Some(&loader), None)
            .await
            .unwrap();

        assert_eq!(installer.status(), idle(loader_bytes, loader_bytes));
        let asked: Vec<_> = site.requests().split_off(requests);
        assert!(asked.iter().all(|page| page.starts_with("/maven/")));
        assert!(installer.profile_of("1.21.1", Some(&loader)).await.is_ok());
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

        let planned = installer.install_game("1.21.4", Some(&loader), None).await;
        assert!(matches!(
            planned,
            Err(InstallError::LoaderMismatch { loader, minecraft })
                if loader == format!("NeoForge {VERSION}") && minecraft == "1.21.4"
        ));

        installer
            .install_game("1.21.1", Some(&loader), None)
            .await
            .unwrap();
        installer.install_game("1.21.4", None, None).await.unwrap();
        let installed = installer.install_game("1.21.4", Some(&loader), None).await;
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
            cancellable: true,
            progress: ProgressSnapshot { done: 1, total: 2 },
        };
        assert_eq!(
            serde_json::to_string(&status).unwrap(),
            r#"{"running":true,"step":"minecraft","waiting":true,"cancellable":true,"progress":{"done":1,"total":2}}"#
        );
        assert_eq!(serde_json::to_string(&Step::Loader).unwrap(), r#""loader""#);
        assert_eq!(serde_json::to_string(&Step::Verify).unwrap(), r#""verify""#);
        assert_eq!(serde_json::to_string(&Step::Pack).unwrap(), r#""pack""#);
        assert_eq!(serde_json::to_string(&Step::Remove).unwrap(), r#""remove""#);
    }
}
