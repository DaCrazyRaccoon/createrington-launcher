use launcher_api::{ApiError, AppContent, ErrorCode, Pack, PackSource};
use launcher_core::causes::with_causes;

use crate::{
    catalog::fits_target,
    cfpack,
    error::InstallError,
    history::{DownloadAction, DownloadItem, DownloadKind},
    installer::{Installer, Step, Stop, DETAILS_TIMEOUT},
    instance::Origin,
    kept::KeptPack,
    loader::GameVersion,
    manage, mrpack,
    pack::{self, InstallOutcome, PackRecord},
    plan::{self, PackPlan, Planning},
    progress::Progress,
    runtime::{is_ready, Held, Plans},
};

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
        self.installer
            .run(|progress| self.run_then_carry(source, progress, Wanted::Followed))
            .await
    }

    /// Installs the release with this version in place of the installed one. A release older than the newest is kept from then on: `install` and `repair` stay on it until `install_newest`. Waiting files are copied in last, as in `install`.
    pub async fn install_release(
        self,
        source: &(impl PackSource + AppContent),
        version: &str,
    ) -> Result<InstallOutcome, InstallError> {
        self.installer
            .run(|progress| self.run_then_carry(source, progress, Wanted::Release(version)))
            .await
    }

    /// Installs the newest release in place of the installed one, also when that one is kept. Waiting files are copied in last, as in `install`.
    pub async fn install_newest(
        self,
        source: &(impl PackSource + AppContent),
    ) -> Result<InstallOutcome, InstallError> {
        self.installer
            .run(|progress| self.run_then_carry(source, progress, Wanted::Newest))
            .await
    }

    async fn run_then_carry(
        self,
        source: &(impl PackSource + AppContent),
        progress: Progress,
        wanted: Wanted<'_>,
    ) -> Result<InstallOutcome, InstallError> {
        let outcome = self.run(source, &progress, false, wanted).await?;
        let replaces_instance = self.installer.carrying().carry_pending(&progress).await?;
        Ok(InstallOutcome {
            replaces_instance,
            ..outcome
        })
    }

    #[cfg(test)]
    pub(crate) async fn repair(
        self,
        source: &(impl PackSource + AppContent),
    ) -> Result<InstallOutcome, InstallError> {
        self.repair_when(source, || Ok(())).await
    }

    /// Checks every installed file against its hash and installs again whatever is damaged, once `allowed` lets it. The files the pack ships next to its mods go back to the pack's version, except the ones that belong to the player. `allowed` is asked after the repair counts in `Installers::repairing`, so a game that asks `Installers::game_allowed` before it starts cannot start next to this repair.
    pub async fn repair_when(
        self,
        source: &(impl PackSource + AppContent),
        allowed: impl FnOnce() -> Result<(), InstallError>,
    ) -> Result<InstallOutcome, InstallError> {
        let (running, progress) = self.installer.begin(Stop::Possible)?;
        self.installer.mark_repair();
        if let Err(refused) = allowed() {
            self.installer.end(running);
            return Err(refused);
        }
        let result = self
            .installer
            .unless_cancelled(self.run(source, &progress, true, Wanted::Followed))
            .await;
        self.installer.finish(running, result).await
    }

    /// Deletes the game folder of the modpack with everything in it: the pack's files and the player's own worlds, settings and screenshots. What the game runs on stays in the shared folder. Cannot be cancelled.
    pub(crate) async fn remove(self) -> Result<(), InstallError> {
        let (running, _progress) = self.installer.begin(Stop::TooLate)?;
        self.installer.update_step(Some(Step::Remove));
        let result = pack::remove(self.installer.instance.folder()).await;
        self.installer.end(running);
        match &result {
            Ok(()) => log::info!("removed the game folder of the modpack"),
            Err(error) => log::error!("removal failed: {}", with_causes(error)),
        }
        result
    }

    async fn run(
        self,
        source: &(impl PackSource + AppContent),
        progress: &Progress,
        repair: bool,
        wanted: Wanted<'_>,
    ) -> Result<InstallOutcome, InstallError> {
        let installer = self.installer;
        match &installer.instance.origin {
            Origin::Createrington { slug } => {
                self.run_release(source, slug, progress, repair, wanted)
                    .await
            }
            Origin::Custom {
                minecraft_version,
                loader,
            } => {
                installer.instance.usable()?;
                let game = GameVersion::parse(minecraft_version, loader.as_deref())?;
                installer
                    .runtime()
                    .install(&game, progress, repair, None)
                    .await
            }
            Origin::Modrinth { .. } | Origin::Curseforge { .. } => {
                self.run_pack_file(source, progress, repair, wanted).await
            }
        }
    }

    async fn run_release(
        self,
        source: &impl PackSource,
        slug: &str,
        progress: &Progress,
        repair: bool,
        wanted: Wanted<'_>,
    ) -> Result<InstallOutcome, InstallError> {
        let installer = self.installer;
        let shared = installer.shared.layout.shared();
        let instance = installer.instance.folder();
        let installed = installer.record().await?;
        let follows = matches!(wanted, Wanted::Followed);
        let started_as_it_is = installed.as_ref().filter(|_| follows && !repair);
        let Some(latest) = self
            .newest_release(source, slug, started_as_it_is, repair)
            .await?
        else {
            return Ok(InstallOutcome::default());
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
            if self
                .stay_on(source, record, &latest, kept.as_deref())
                .await?
            {
                return Ok(InstallOutcome::default());
            }
        }
        let pack = match &kept {
            None => latest,
            Some(version) => match source.pack_release(slug, version).await? {
                Some(pack) => pack,
                None => {
                    log::warn!("release {version} is no longer in the list of the app");
                    if let Some(record) = started_as_it_is {
                        if self.is_complete(record).await? {
                            pack::restore_manifest(instance, record).await;
                            return Ok(InstallOutcome::default());
                        }
                    }
                    return Err(InstallError::ReleaseUnavailable(version.clone()));
                }
            },
        };
        let game = GameVersion::parse(&pack.minecraft_version, Some(&pack.mod_loader.id))?;
        let file = pack.zip.file_name.clone();
        self.declare_pack(installed.as_ref(), &pack.version, file, repair)
            .await;

        let java = Some(pack.java_major_version);
        let (lock, plans) = installer
            .runtime()
            .prepare(&shared, &game, java, progress, repair)
            .await?;
        let planning = self.planning(progress, repair);
        let pack = plan::plan_release(planning, source, &pack, kept.is_some()).await?;
        self.install_planned(lock, plans, pack, progress).await
    }

    async fn newest_release(
        self,
        source: &impl PackSource,
        slug: &str,
        started_as_it_is: Option<&PackRecord>,
        repair: bool,
    ) -> Result<Option<Pack>, InstallError> {
        let error = match self.installer.versions().latest_pack(source, slug).await {
            Ok(pack) => return Ok(Some(pack)),
            Err(error) if is_definite(&error) => return Err(error.into()),
            Err(error) => error,
        };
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
        if let Some(record) = started_as_it_is {
            if self.is_complete(record).await? {
                log::warn!(
                    "release {} is installed and is started without asking the app",
                    record.version
                );
                pack::restore_manifest(self.installer.instance.folder(), record).await;
                return Ok(None);
            }
        }
        Err(error.into())
    }

    async fn stay_on(
        self,
        source: &impl PackSource,
        record: &PackRecord,
        latest: &Pack,
        kept: Option<&str>,
    ) -> Result<bool, InstallError> {
        let instance = self.installer.instance.folder();
        let there = match kept {
            Some(version) => record.kept && record.version == version,
            None => record.is_release(latest),
        };
        if !there {
            log::info!(
                "release {} is installed and release {} is wanted",
                record.version,
                kept.unwrap_or(&latest.version)
            );
            return Ok(false);
        }
        if pack::is_under_way(instance).await || !self.is_complete(record).await? {
            return Ok(false);
        }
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
        self.complete_details(source, &record).await;
        Ok(true)
    }

    async fn complete_details(self, source: &impl PackSource, record: &PackRecord) {
        let installer = self.installer;
        if !record.lacks_details() || installer.has_asked_about(&record.version) {
            return;
        }
        let instance = installer.instance.folder();
        let completed = tokio::time::timeout(
            DETAILS_TIMEOUT,
            pack::complete_details(instance, record, source, &installer.shared.cache),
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

    async fn declare_pack(
        self,
        installed: Option<&PackRecord>,
        version: &str,
        file: String,
        repair: bool,
    ) {
        let action = match installed {
            _ if repair => DownloadAction::Repair,
            None => DownloadAction::Install,
            Some(record) if record.version != version => DownloadAction::Update,
            Some(_) => DownloadAction::Repair,
        };
        let (name, icon_url) = self.installer.instance.shown_now().await;
        let item = DownloadItem {
            kind: DownloadKind::Modpack,
            action,
            name,
            file,
            icon_url,
        };
        self.installer.declare(vec![item]).await;
    }

    async fn install_planned(
        self,
        lock: Held<'_>,
        plans: Plans,
        pack: PackPlan,
        progress: &Progress,
    ) -> Result<InstallOutcome, InstallError> {
        let installer = self.installer;
        let shared = installer.shared.layout.shared();
        installer.fits(plans.space() + pack.size()).await?;
        progress.expect(plans.size() + pack.size());
        let installed = async {
            installer
                .runtime()
                .execute(plans, &shared, progress)
                .await?;
            drop(lock);
            installer.update_step(Some(Step::Pack));
            pack.install(&installer.shared.downloader, progress, || {
                installer.pass_the_last_stop()
            })
            .await
        };
        installer.told_when_full(installed.await, progress).await
    }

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
        let finished = installer.versions().finish_pack_swap().await?;
        let started_as_it_is = installed.as_ref().filter(|_| !repair);
        let Some(mut kept) = self.kept_pack(started_as_it_is).await? else {
            return Ok(InstallOutcome::default());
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
                    kept = KeptPack::read_kept(&installer.instance.origin, instance)
                        .await?
                        .ok_or(InstallError::Pack)?;
                }
                (keeps, downloaded)
            }
        };
        let swapped = downloaded || finished;
        if let Some(record) = started_as_it_is {
            if record.version == kept.version() && !swapped && record.kept == keeps {
                if !pack::is_under_way(instance).await && self.is_complete(record).await? {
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
            let file = kept.download_name();
            self.declare_pack(installed.as_ref(), kept.version(), file, repair)
                .await;
        }

        let (lock, plans) = installer
            .runtime()
            .prepare(&shared, &game, None, progress, repair)
            .await?;
        let planning = self.planning(progress, repair);
        let pack = self.plan_pack_file(app, kept, keeps, planning).await?;
        self.install_planned(lock, plans, pack, progress).await
    }

    async fn kept_pack(
        self,
        started_as_it_is: Option<&PackRecord>,
    ) -> Result<Option<KeptPack>, InstallError> {
        let installer = self.installer;
        let instance = installer.instance.folder();
        match KeptPack::read_kept(&installer.instance.origin, instance).await {
            Ok(Some(kept)) => Ok(Some(kept)),
            Ok(None) => Err(InstallError::Pack),
            Err(InstallError::PackFileGone) => {
                if let Some(record) = started_as_it_is {
                    if !pack::is_under_way(instance).await && self.is_complete(record).await? {
                        log::warn!(
                            "the pack file is gone and release {} is installed, it is started as it is",
                            record.version
                        );
                        return Ok(None);
                    }
                }
                Err(InstallError::PackFileGone)
            }
            Err(error) => Err(error),
        }
    }

    async fn plan_pack_file(
        self,
        app: &impl AppContent,
        kept: KeptPack,
        keeps: bool,
        planning: Planning<'_>,
    ) -> Result<PackPlan, InstallError> {
        let installer = self.installer;
        let instance = planning.instance;
        match kept {
            KeptPack::Modrinth(index) => {
                let mut listing = mrpack::listing(
                    &instance.join(mrpack::PACK_FILE),
                    index,
                    &installer.shared.downloader,
                )
                .await?;
                listing.record.kept = keeps;
                plan::plan_listed(instance, listing, planning.repair_progress()).await
            }
            KeptPack::Curseforge(manifest) => {
                let curseforge = installer.curseforge(app);
                let resolved = cfpack::resolve(
                    &manifest.file_ids(),
                    &curseforge,
                    Some(&installer.shared.sites.modrinth),
                )
                .await?;
                let mut release = PackRecord::of_pack_file(manifest.version(), &manifest.game);
                release.kept = keeps;
                plan::plan_zip(
                    planning,
                    &instance.join(cfpack::PACK_ZIP),
                    manifest.shipped,
                    manifest.manifest,
                    release,
                    resolved,
                )
                .await
            }
        }
    }

    fn planning<'p>(self, progress: &'p Progress, repair: bool) -> Planning<'p>
    where
        'a: 'p,
    {
        let installer = self.installer;
        Planning {
            instance: installer.instance.folder(),
            downloader: &installer.shared.downloader,
            cache: &installer.shared.cache,
            progress,
            repair,
        }
    }

    async fn is_complete(self, record: &PackRecord) -> Result<bool, InstallError> {
        let shared = self.installer.shared.layout.shared();
        let instance = self.installer.instance.folder();
        let game = record.game()?;
        Ok(record.is_intact(instance).await? && is_ready(&shared, &game).await?)
    }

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
