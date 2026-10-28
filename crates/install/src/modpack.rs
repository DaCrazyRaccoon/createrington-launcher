use std::path::Path;

use launcher_api::{ApiError, AppContent, ErrorCode, PackSource};

use crate::{
    catalog::fits_target,
    cfpack,
    error::{with_causes, InstallError},
    history::{DownloadAction, DownloadItem, DownloadKind},
    installer::{Installer, Step, Stop, DETAILS_TIMEOUT},
    instance::Origin,
    kept::KeptPack,
    loader::GameVersion,
    manage, mrpack,
    pack::{self, InstallOutcome, PackRecord},
    plan,
    progress::Progress,
    runtime::is_ready,
};

/// Which release a run brings.
#[derive(Clone, Copy)]
enum Wanted<'a> {
    Followed,
    Newest,
    Release(&'a str),
}

/// The modpack of one instance and what it runs on: installed, repaired and removed, as the runs the instance's installer shows the progress of.
#[derive(Clone, Copy)]
pub struct Modpack<'a> {
    installer: &'a Installer,
}

impl<'a> Modpack<'a> {
    pub(crate) fn new(installer: &'a Installer) -> Self {
        Self { installer }
    }

    /// Installs the newest release of the modpack and whatever it runs on: Java, Minecraft and the loader. A release that is already installed is updated to the newest one, unless the player picked it with `install_release`: then it stays. Once all of it is installed, the only question left is which release is the newest. When the app cannot be asked, a release that is completely installed counts as ready. Files of another launcher's instance that wait, as `Carrying::prepare` noted them, are copied in last.
    pub async fn install(
        self,
        source: &(impl PackSource + AppContent),
    ) -> Result<InstallOutcome, InstallError> {
        let (_running, progress) = self.installer.begin(Stop::Possible)?;
        let result = self
            .installer
            .unless_cancelled(self.run_then_carry(source, &progress, Wanted::Followed))
            .await;
        self.installer.finish(result).await
    }

    /// Installs the release with this version in place of the installed one. A release older than the newest is kept from then on: `install` and `repair` stay on it until `install_newest`. Waiting files are copied in last, as in `install`.
    pub async fn install_release(
        self,
        source: &(impl PackSource + AppContent),
        version: &str,
    ) -> Result<InstallOutcome, InstallError> {
        let (_running, progress) = self.installer.begin(Stop::Possible)?;
        let wanted = Wanted::Release(version);
        let result = self
            .installer
            .unless_cancelled(self.run_then_carry(source, &progress, wanted))
            .await;
        self.installer.finish(result).await
    }

    /// Installs the newest release in place of the installed one, also when that one is kept. Waiting files are copied in last, as in `install`.
    pub async fn install_newest(
        self,
        source: &(impl PackSource + AppContent),
    ) -> Result<InstallOutcome, InstallError> {
        let (_running, progress) = self.installer.begin(Stop::Possible)?;
        let result = self
            .installer
            .unless_cancelled(self.run_then_carry(source, &progress, Wanted::Newest))
            .await;
        self.installer.finish(result).await
    }

    /// An install, then the files of another launcher's instance that wait: after the release, so the player's own configs take the place of the pack's.
    async fn run_then_carry(
        self,
        source: &(impl PackSource + AppContent),
        progress: &Progress,
        wanted: Wanted<'_>,
    ) -> Result<InstallOutcome, InstallError> {
        let outcome = self.run(source, progress, false, wanted).await?;
        self.installer.carrying().carry_pending(progress).await?;
        Ok(outcome)
    }

    /// Checks every installed file against its hash and installs again whatever is damaged. The files the pack ships next to its mods go back to the pack's version, except the ones that belong to the player.
    pub async fn repair(
        self,
        source: &(impl PackSource + AppContent),
    ) -> Result<InstallOutcome, InstallError> {
        self.repair_when(source, || Ok(())).await
    }

    /// Repairs as `repair` does, once `allowed` lets it. `allowed` is asked after the repair counts in `Installers::repairing`, so a game that asks `Installers::game_allowed` before it starts cannot start next to this repair.
    pub async fn repair_when(
        self,
        source: &(impl PackSource + AppContent),
        allowed: impl FnOnce() -> Result<(), InstallError>,
    ) -> Result<InstallOutcome, InstallError> {
        let (_running, progress) = self.installer.begin(Stop::Possible)?;
        self.installer.mark_repair(true);
        if let Err(refused) = allowed() {
            self.installer.mark_repair(false);
            return Err(refused);
        }
        let result = self
            .installer
            .unless_cancelled(self.run(source, &progress, true, Wanted::Followed))
            .await;
        self.installer.finish(result).await
    }

    /// Deletes the game folder of the modpack with everything in it: the pack's files and the player's own worlds, settings and screenshots. What the game runs on stays in the shared folder. Cannot be cancelled.
    pub async fn remove(self) -> Result<(), InstallError> {
        let _running = self.installer.begin(Stop::TooLate)?;
        self.installer.update_step(Some(Step::Remove));
        let result = pack::remove(self.installer.instance.folder()).await;
        self.installer.update_step(None);
        match &result {
            Ok(()) => log::info!("removed the game folder of the modpack"),
            Err(error) => log::error!("removal failed: {}", with_causes(error)),
        }
        result
    }

    #[cfg(test)]
    pub(crate) async fn install_game(
        self,
        minecraft_version: &str,
        loader: Option<&crate::loader::Loader>,
        expected_java: Option<u32>,
    ) -> Result<(), InstallError> {
        let (_running, progress) = self.installer.begin(Stop::Possible)?;
        let game = GameVersion {
            minecraft: minecraft_version.to_owned(),
            loader: loader.cloned(),
        };
        let runtime = self.installer.runtime();
        let result = self
            .installer
            .unless_cancelled(runtime.install(&game, &progress, false, expected_java))
            .await;
        self.installer.finish(result).await.map(|_| ())
    }

    async fn run(
        self,
        source: &(impl PackSource + AppContent),
        progress: &Progress,
        repair: bool,
        wanted: Wanted<'_>,
    ) -> Result<InstallOutcome, InstallError> {
        let installer = self.installer;
        let slug = match &installer.instance.origin {
            Origin::Createrington { slug } => slug,
            Origin::Custom {
                minecraft_version,
                loader,
            } => {
                installer.instance.usable()?;
                let game = GameVersion::parse(minecraft_version, loader.as_deref())?;
                return installer
                    .runtime()
                    .install(&game, progress, repair, None)
                    .await;
            }
            Origin::Modrinth { .. } | Origin::Curseforge { .. } => {
                return self.run_pack_file(source, progress, repair, wanted).await
            }
        };
        let shared = installer.shared.layout.shared();
        let instance = installer.instance.folder();
        let installed = installer.record().await?;
        let follows = matches!(wanted, Wanted::Followed);
        let versions = installer.versions();
        let latest = match versions.latest_pack(source, slug).await {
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
                if let Some(record) = installed.filter(|_| follows) {
                    if is_complete(&shared, instance, &record).await? {
                        log::warn!(
                            "release {} is installed and is started without asking the app",
                            record.version
                        );
                        pack::restore_manifest(instance, &record).await;
                        return Ok(InstallOutcome::default());
                    }
                }
                return Err(error.into());
            }
        };
        installer.describe(&latest).await;
        installer.keep_folder().await;
        let kept = match wanted {
            Wanted::Newest => None,
            Wanted::Release(version) => Some(version).filter(|version| *version != latest.version),
            Wanted::Followed => installed
                .as_ref()
                .filter(|record| record.stays_behind(&latest))
                .map(|record| record.version.as_str()),
        };
        let kept = kept.map(str::to_owned);
        if let Some(record) = installed.as_ref().filter(|_| !repair) {
            let there = match &kept {
                Some(version) => record.kept && record.version == *version,
                None => record.is_release(&latest),
            };
            if there
                && !pack::under_way(instance).await
                && is_complete(&shared, instance, record).await?
            {
                let mut record = record.clone();
                if record.kept && kept.is_none() {
                    log::info!(
                        "release {} is the newest again and no longer kept",
                        record.version
                    );
                    pack::unkeep(instance, &record)
                        .await
                        .map_err(InstallError::Disk)?;
                    record.kept = false;
                }
                pack::restore_manifest(instance, &record).await;
                if record.lacks_details() && !installer.asked_about(&record.version) {
                    let completed = tokio::time::timeout(
                        DETAILS_TIMEOUT,
                        pack::complete_details(instance, &record, source, &installer.shared.cache),
                    )
                    .await;
                    match completed {
                        Ok(Ok(())) => installer.remember_asked(&record.version),
                        Ok(Err(error)) => log::warn!(
                            "the project and the source of the installed files stay unknown: {}",
                            with_causes(&error)
                        ),
                        Err(_) => log::warn!(
                            "the app did not place the installed files within {} s, their project and source stay unknown until the next start",
                            DETAILS_TIMEOUT.as_secs()
                        ),
                    }
                }
                return Ok(InstallOutcome::default());
            }
            if !there {
                log::info!(
                    "release {} is installed and release {} is wanted",
                    record.version,
                    kept.as_deref().unwrap_or(&latest.version)
                );
            }
        }
        let pack = match &kept {
            None => latest,
            Some(version) => match source.pack_release(slug, version).await? {
                Some(pack) => pack,
                None => {
                    log::warn!("release {version} is no longer in the list of the app");
                    if let Some(record) = installed.filter(|_| follows && !repair) {
                        if is_complete(&shared, instance, &record).await? {
                            pack::restore_manifest(instance, &record).await;
                            return Ok(InstallOutcome::default());
                        }
                    }
                    return Err(InstallError::ReleaseUnavailable(version.clone()));
                }
            },
        };
        let game = GameVersion::parse(&pack.minecraft_version, Some(&pack.mod_loader.id))?;

        let action = match &installed {
            _ if repair => DownloadAction::Repair,
            None => DownloadAction::Install,
            Some(record) if record.version != pack.version => DownloadAction::Update,
            Some(_) => DownloadAction::Repair,
        };
        let (name, icon_url) = installer.instance.shown_now().await;
        installer
            .declare(vec![DownloadItem {
                kind: DownloadKind::Modpack,
                action,
                name,
                file: pack.zip.file_name.clone(),
                icon_url,
            }])
            .await;

        let runtime = installer.runtime();
        let lock = runtime.lock(&shared).await?;
        if repair {
            installer.update_step(Some(Step::Verify));
            runtime.check(&shared, &game, progress).await?;
        } else {
            installer.update_step(Some(Step::Prepare));
        }
        let plans = runtime
            .plan(&shared, &game, Some(pack.java_major_version), progress)
            .await?;
        if !repair {
            installer.update_step(Some(Step::Pack));
        }
        let checked = repair.then_some(progress);
        let kept = kept.is_some();
        let pack = plan::plan_release(
            instance,
            &installer.shared.downloader,
            source,
            &pack,
            kept,
            checked,
            &installer.shared.cache,
        )
        .await?;
        installer.fits(plans.space() + pack.size()).await?;
        progress.expect(plans.size() + pack.size());
        let installed = async {
            runtime.execute(plans, &shared, progress).await?;
            drop(lock);
            installer.update_step(Some(Step::Pack));
            pack.install(&installer.shared.downloader, progress, || {
                installer.pass_the_last_stop()
            })
            .await
        };
        installer.told_when_full(installed.await, progress).await
    }

    /// Installs the release in the pack file the instance keeps and whatever it runs on. For a pack its site knows, the file is first brought to the version `wanted` names, as `follow_pack_version` does it; for any other, the file's release is the newest there is. A release that is installed completely is left as it is, also when the pack file is gone, unless the file holds another one, which takes its place, or `repair` checks every file. The files of a CurseForge pack are asked of CurseForge, with the player's key or through `app`.
    async fn run_pack_file(
        self,
        app: &impl AppContent,
        progress: &Progress,
        repair: bool,
        wanted: Wanted<'_>,
    ) -> Result<InstallOutcome, InstallError> {
        let installer = self.installer;
        installer.instance.usable()?;
        let shared = installer.shared.layout.shared();
        let instance = installer.instance.folder();
        let installed = installer.record().await?;
        let versions = installer.versions();
        let finished = versions.finish_pack_swap().await?;
        let read_kept = || KeptPack::read_kept(&installer.instance.origin, instance);
        let mut kept = match read_kept().await {
            Ok(Some(kept)) => kept,
            Ok(None) => return Err(InstallError::Pack),
            Err(InstallError::PackFileGone) => {
                if let Some(record) = installed.as_ref().filter(|_| !repair) {
                    if !pack::under_way(instance).await
                        && is_complete(&shared, instance, record).await?
                    {
                        log::warn!(
                            "the pack file is gone and release {} is installed, it is started as it is",
                            record.version
                        );
                        return Ok(InstallOutcome::default());
                    }
                }
                return Err(InstallError::PackFileGone);
            }
            Err(error) => return Err(error),
        };
        let (keeps, downloaded) = match repair {
            true => (installed.as_ref().is_some_and(|record| record.kept), false),
            false => {
                let game = match &installed {
                    Some(record) => record.game()?,
                    None => kept.game().clone(),
                };
                let (keeps, downloaded) = self
                    .follow_pack_version(app, installed.as_ref(), &game, progress, wanted)
                    .await?;
                if downloaded {
                    kept = read_kept().await?.ok_or(InstallError::Pack)?;
                }
                (keeps, downloaded)
            }
        };
        let swapped = downloaded || finished;
        if let Some(record) = installed.as_ref().filter(|_| !repair) {
            if record.version == kept.version() && !swapped && record.kept == keeps {
                if !pack::under_way(instance).await
                    && is_complete(&shared, instance, record).await?
                {
                    return Ok(InstallOutcome::default());
                }
            } else if record.version != kept.version() {
                log::info!(
                    "release {} is installed and the pack file holds release {}",
                    record.version,
                    kept.version()
                );
            }
        }
        let game = kept.game().clone();
        if !downloaded {
            let action = match &installed {
                _ if repair => DownloadAction::Repair,
                None => DownloadAction::Install,
                Some(record) if record.version != kept.version() => DownloadAction::Update,
                Some(_) => DownloadAction::Repair,
            };
            let (name, icon_url) = installer.instance.shown_now().await;
            installer
                .declare(vec![DownloadItem {
                    kind: DownloadKind::Modpack,
                    action,
                    name,
                    file: kept.download_name(),
                    icon_url,
                }])
                .await;
        }

        let runtime = installer.runtime();
        let lock = runtime.lock(&shared).await?;
        if repair {
            installer.update_step(Some(Step::Verify));
            runtime.check(&shared, &game, progress).await?;
        } else {
            installer.update_step(Some(Step::Prepare));
        }
        let plans = runtime.plan(&shared, &game, None, progress).await?;
        if !repair {
            installer.update_step(Some(Step::Pack));
        }
        let pack = match kept {
            KeptPack::Modrinth(index) => {
                let mut listing = mrpack::listing(
                    &instance.join(mrpack::PACK_FILE),
                    index,
                    &installer.shared.downloader,
                )
                .await?;
                listing.record.kept = keeps;
                plan::plan_listed(instance, listing, repair.then_some(progress)).await?
            }
            KeptPack::Curseforge(manifest) => {
                let curseforge = installer.curseforge(app);
                let resolved = cfpack::resolve(
                    &manifest.file_ids(),
                    &curseforge,
                    Some(&installer.shared.sites.modrinth),
                )
                .await?;
                let mut release = PackRecord::of_pack_file(manifest.version(), &game);
                release.kept = keeps;
                plan::plan_zip(
                    instance,
                    &instance.join(cfpack::PACK_ZIP),
                    manifest.shipped,
                    manifest.manifest,
                    release,
                    resolved,
                    repair.then_some(progress),
                    &installer.shared.cache,
                )
                .await?
            }
        };
        installer.fits(plans.space() + pack.size()).await?;
        progress.expect(plans.size() + pack.size());
        let installed = async {
            runtime.execute(plans, &shared, progress).await?;
            drop(lock);
            installer.update_step(Some(Step::Pack));
            pack.install(&installer.shared.downloader, progress, || {
                installer.pass_the_last_stop()
            })
            .await
        };
        installer.told_when_full(installed.await, progress).await
    }

    /// Brings the pack file of an instance whose pack its site knows to the version `wanted` names: the newest version that runs on `game`; or the version picked, whatever game it runs on, which is kept from then on. An installed release that is followed stays as it is, whatever its site has since: only the Versions tab moves such an instance. Answers whether the release is kept from now on, and whether the file was replaced. Nothing is done while no release is installed yet: the file holds the version the instance was made with.
    async fn follow_pack_version(
        self,
        app: &impl AppContent,
        installed: Option<&PackRecord>,
        game: &GameVersion,
        progress: &Progress,
        wanted: Wanted<'_>,
    ) -> Result<(bool, bool), InstallError> {
        let installer = self.installer;
        let versions = installer.versions();
        let was_kept = installed.is_some_and(|record| record.kept);
        let Some(held) = versions.held_version().await? else {
            return Ok((was_kept, false));
        };
        let (keeps, file) = match wanted {
            Wanted::Followed => return Ok((was_kept, false)),
            Wanted::Newest => (false, versions.newest_pack_version(app, game).await?),
            Wanted::Release(version_id) => {
                let file = versions.pack_version(app, version_id).await?;
                if installed.is_some() && !fits_target(&file, &manage::target_of(game)) {
                    return Err(InstallError::PackForAnotherGame);
                }
                (true, Some(file))
            }
        };
        let Some(file) = file.filter(|file| file.id != held) else {
            return Ok((keeps, false));
        };
        log::info!(
            "the instance holds version {held} of its modpack and version {} is wanted",
            file.id
        );
        let (name, icon_url) = installer.instance.shown_now().await;
        installer
            .declare(vec![DownloadItem {
                kind: DownloadKind::Modpack,
                action: match installed {
                    Some(_) => DownloadAction::Update,
                    None => DownloadAction::Install,
                },
                name,
                file: file.file_name.clone(),
                icon_url,
            }])
            .await;
        versions.swap_pack_file(&file, progress).await?;
        Ok((keeps, true))
    }
}

/// Whether the app's refusal settles the matter: the pack is gone or the player may not have it, so an installed release does not serve in its place.
pub(crate) fn is_definite(error: &ApiError) -> bool {
    matches!(error, ApiError::SignedOut { .. })
        || matches!(
            error.code(),
            Some(
                ErrorCode::PackNotFound
                    | ErrorCode::PackUnavailable
                    | ErrorCode::AuthRequired
                    | ErrorCode::TokenExpired
                    | ErrorCode::InvalidToken
                    | ErrorCode::InvalidRefreshToken
                    | ErrorCode::NotAMember
                    | ErrorCode::Banned
                    | ErrorCode::UpdateRequired
            )
        )
}

/// Whether the release of `record` is in place in `instance` with everything it runs on in `shared`.
async fn is_complete(
    shared: &Path,
    instance: &Path,
    record: &PackRecord,
) -> Result<bool, InstallError> {
    let game = record.game()?;
    Ok(record.intact(instance).await && is_ready(shared, &game).await?)
}
