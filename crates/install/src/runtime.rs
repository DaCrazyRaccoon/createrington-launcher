use std::{
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
    time::Instant,
};

use crate::{
    error::InstallError,
    installer::{Installer, Step, Waiting},
    java::{self, JavaPlan},
    loader::{self, GameVersion, LoaderPlan},
    lock::SharedLock,
    marker::Recorded,
    minecraft::{self, ClientPlan},
    pack::InstallOutcome,
    profile::{self, LaunchProfile},
    progress::Progress,
};

/// What a loader's installer needs on the drive next to what it downloads.
pub(crate) const LOADER_WORK_BYTES: u64 = 200_000_000;

/// What an install brings into the shared folder: each part that is not in place yet.
pub(crate) struct Plans {
    java: Option<JavaPlan>,
    java_component: String,
    client: Option<ClientPlan>,
    loader: Option<LoaderPlan>,
}

impl Plans {
    pub(crate) fn size(&self) -> u64 {
        self.java.as_ref().map_or(0, JavaPlan::size)
            + self.client.as_ref().map_or(0, ClientPlan::size)
            + self.loader.as_ref().map_or(0, |loader| loader.size())
    }

    /// What the plans take on the drive, the loader's working files included.
    pub(crate) fn space(&self) -> u64 {
        let loader_work = match self.loader {
            Some(_) => LOADER_WORK_BYTES,
            None => 0,
        };
        self.size() + loader_work
    }
}

/// The lock on the shared folder, counted among the ones this launcher holds for as long as it is held.
pub(crate) struct Held<'a> {
    _lock: SharedLock,
    holding: &'a AtomicUsize,
}

impl<'a> Held<'a> {
    pub(crate) fn new(lock: SharedLock, holding: &'a AtomicUsize) -> Self {
        holding.fetch_add(1, Ordering::AcqRel);
        Self {
            _lock: lock,
            holding,
        }
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.holding.fetch_sub(1, Ordering::AcqRel);
    }
}

/// What a game runs on, Java, Minecraft and the loader, in the shared folder: planned, checked and installed under the lock every launcher shares.
#[derive(Clone, Copy)]
pub(crate) struct Runtime<'a> {
    installer: &'a Installer,
}

impl<'a> Runtime<'a> {
    pub(crate) fn new(installer: &'a Installer) -> Self {
        Self { installer }
    }

    /// Installs what `game` runs on and nothing into the instance. A game that is in place is left as it is, unless `repair` checks every installed file against its hash first. `expected_java` is the Java the pack recommends, a cross-check only.
    pub(crate) async fn install(
        self,
        game: &GameVersion,
        progress: &Progress,
        repair: bool,
        expected_java: Option<u32>,
    ) -> Result<InstallOutcome, InstallError> {
        let shared = self.installer.shared.layout.shared();
        if !repair && is_ready(&shared, game).await? {
            return Ok(InstallOutcome::default());
        }
        let (lock, plans) = self
            .prepare(&shared, game, expected_java, progress, repair)
            .await?;
        self.installer.fits(plans.space()).await?;
        progress.expect(plans.size());
        let installed = self.execute(plans, &shared, progress).await;
        drop(lock);
        self.installer.told_when_full(installed, progress).await?;
        Ok(InstallOutcome::default())
    }

    /// Claims the lock on the shared folder, saying whose install is waited for meanwhile, and plans under it what `game` runs on and is not in place yet. With `repair`, every installed file is checked against its hash first, as `check` does. A loader installer the plan downloads counts into `progress`. `expected_java` is the Java the pack recommends, a cross-check only.
    pub(crate) async fn prepare(
        self,
        shared: &Path,
        game: &GameVersion,
        expected_java: Option<u32>,
        progress: &Progress,
        repair: bool,
    ) -> Result<(Held<'a>, Plans), InstallError> {
        let lock = self.lock(shared).await?;
        if repair {
            self.installer.update_step(Some(Step::Verify));
            self.check(shared, game, progress).await?;
        } else {
            self.installer.update_step(Some(Step::Prepare));
        }
        let plans = self.plan(shared, game, expected_java, progress).await?;
        Ok((lock, plans))
    }

    /// Checks every installed file of what `game` runs on against its hash, counting them into `progress`.
    pub(crate) async fn check(
        self,
        shared: &Path,
        game: &GameVersion,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        let mut parts = Vec::new();
        if let Some(version) = minecraft::installed(shared, &game.minecraft).await? {
            parts.extend(java::recorded(shared, &version.java_version.component).await?);
            parts.extend(minecraft::recorded(shared, &game.minecraft).await?);
        }
        if let Some(loader) = &game.loader {
            parts.extend(loader::recorded(shared, loader, &game.minecraft).await?);
        }
        progress.expect(parts.iter().map(Recorded::size).sum());
        progress.expect_files(parts.iter().map(|part| part.files.len()).sum());
        for part in parts {
            part.check(progress).await?;
        }
        Ok(())
    }

    async fn lock(self, shared: &Path) -> Result<Held<'a>, InstallError> {
        let holding = &self.installer.shared.holding;
        let lock = SharedLock::claim(shared, || {
            let waiting = match holding.load(Ordering::Acquire) {
                0 => Waiting::Launcher,
                _ => Waiting::Modpack,
            };
            self.installer.update_waiting(Some(waiting));
        })
        .await
        .map_err(InstallError::Disk)?;
        let held = Held::new(lock, holding);
        self.installer.update_waiting(None);
        Ok(held)
    }

    /// Installs the plans, one part after the other, telling the step.
    pub(crate) async fn execute(
        self,
        plans: Plans,
        shared: &Path,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        let downloader = &self.installer.shared.downloader;
        if let Some(java) = plans.java {
            self.installer.update_step(Some(Step::Java));
            java.install(downloader, progress).await?;
        }
        if let Some(client) = plans.client {
            self.installer.update_step(Some(Step::Minecraft));
            client.install(downloader, progress).await?;
        }
        if let Some(loader) = plans.loader {
            self.installer.update_step(Some(Step::Loader));
            let java = java::installed(shared, &plans.java_component)
                .await?
                .ok_or(InstallError::NotInstalled)?;
            loader
                .install(downloader, &java.executable(), progress)
                .await?;
        }
        Ok(())
    }

    async fn plan(
        self,
        shared: &Path,
        game: &GameVersion,
        expected_java: Option<u32>,
        progress: &Progress,
    ) -> Result<Plans, InstallError> {
        let started = Instant::now();
        let plans = self
            .plan_parts(shared, game, expected_java, progress)
            .await?;
        log::info!(
            "planned {game} in {:.1} s: {} MB to download",
            started.elapsed().as_secs_f64(),
            plans.size() / 1_000_000
        );
        Ok(plans)
    }

    async fn plan_parts(
        self,
        shared: &Path,
        game: &GameVersion,
        expected_java: Option<u32>,
        progress: &Progress,
    ) -> Result<Plans, InstallError> {
        let sources = &self.installer.shared;
        let downloader = &sources.downloader;
        let minecraft_version = game.minecraft.as_str();
        let (version, metadata) = match minecraft::installed(shared, minecraft_version).await? {
            Some(version) => (version, None),
            None => {
                let (version, metadata) = sources
                    .mojang
                    .version(downloader, minecraft_version)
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

        let java = java::plan(shared, downloader, &sources.mojang, &needed.component).await?;
        let client = match metadata {
            Some(metadata) => Some(
                minecraft::plan(
                    shared,
                    downloader,
                    &sources.mojang,
                    minecraft_version,
                    &version,
                    metadata,
                )
                .await?,
            ),
            None => None,
        };
        let loader = match &game.loader {
            Some(loader)
                if loader::installed(shared, loader, minecraft_version)
                    .await?
                    .is_none() =>
            {
                let plan = loader::plan(
                    shared,
                    downloader,
                    &sources.loaders,
                    loader,
                    minecraft_version,
                    &version,
                    progress,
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

    /// How to start `game` from what is installed. `NotInstalled` while a part is missing.
    pub(crate) async fn profile_of(
        self,
        game: &GameVersion,
    ) -> Result<LaunchProfile, InstallError> {
        let shared = self.installer.shared.layout.shared();
        let version = minecraft::installed(&shared, &game.minecraft)
            .await?
            .ok_or(InstallError::NotInstalled)?;
        let java = java::installed(&shared, &version.java_version.component)
            .await?
            .ok_or(InstallError::NotInstalled)?;
        let loader = match &game.loader {
            Some(loader) => Some(
                loader::installed(&shared, loader, &game.minecraft)
                    .await?
                    .ok_or(InstallError::NotInstalled)?,
            ),
            None => None,
        };
        profile::build(&shared, &game.minecraft, &version, &java, loader.as_ref())
    }
}

/// Whether everything `game` runs on is in place in `shared`.
pub(crate) async fn is_ready(shared: &Path, game: &GameVersion) -> Result<bool, InstallError> {
    let Some(version) = minecraft::installed(shared, &game.minecraft).await? else {
        return Ok(false);
    };
    if java::installed(shared, &version.java_version.component)
        .await?
        .is_none()
    {
        return Ok(false);
    }
    match &game.loader {
        Some(loader) => Ok(loader::installed(shared, loader, &game.minecraft)
            .await?
            .is_some()),
        None => Ok(true),
    }
}
