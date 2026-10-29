use std::io;

use launcher_api::{
    ApiError, AppContent, ContentFile, ContentPage, Pack, PackSource, Pagination, ProjectSource,
};
use launcher_content::ContentSource;
use serde::Serialize;

use crate::{
    catalog::{fits_target, newest_fitting},
    download::Download,
    error::{with_causes, InstallError},
    history::{DownloadAction, DownloadItem, DownloadKind},
    installer::{Installer, Step, Stop},
    instance::Origin,
    kept::{kept_pack_file, KeptPack},
    loader::{GameVersion, Loader, LoaderKind},
    manage,
    modpack::is_definite,
    pack::{self, PackRecord},
    progress::Progress,
    runtime::is_ready,
};

/// What the main action does to the modpack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum PackAction {
    Install,
    Update,
    Play,
}

/// The release that is installed next to the newest one, for the UI to name its main action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PackState {
    pub action: PackAction,
    pub installed: Option<String>,
    /// `None` while the app could not be asked.
    pub latest: Option<String>,
    /// The player picked the installed release of our pack, and it stays although it is not the newest.
    pub kept: bool,
    /// A newer release than the installed one is out: our pack's update, or a version of another pack's site that the Versions tab offers while the instance keeps playing what it has.
    pub behind: bool,
    /// What the installed release runs on, or the newest one while nothing is installed.
    pub game: Option<ReleaseGame>,
}

/// One page of a modpack's versions, newest first, each marked whether this launcher installs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PackVersions {
    pub files: Vec<PackVersion>,
    pub pagination: Pagination,
    /// The version the first instance made from this pack holds, when one exists.
    pub held: Option<String>,
    /// The newest version that runs on the game the instance has installed, when the list is an instance's and the site named one.
    pub newest: Option<String>,
}

/// A version of a modpack as its site lists it, and whether this launcher installs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PackVersion {
    #[serde(flatten)]
    pub file: ContentFile,
    pub fits: bool,
}

/// The Minecraft version an instance runs and the loader it runs on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ReleaseGame {
    pub minecraft_version: String,
    /// `None` for plain Minecraft, and for a loader this launcher does not install.
    pub loader: Option<LoaderKind>,
    /// The loader's own version, like `21.1.249`. `None` whenever `loader` is.
    pub loader_version: Option<String>,
}

impl ReleaseGame {
    /// `loader` is the name a pack manifest gives the loader.
    pub(crate) fn of(minecraft_version: &str, loader: Option<&str>) -> Self {
        let loader = loader.and_then(|loader| Loader::parse(loader).ok());
        Self::of_loader(minecraft_version, loader.as_ref())
    }

    pub(crate) fn of_game(game: &GameVersion) -> Self {
        Self::of_loader(&game.minecraft, game.loader.as_ref())
    }

    fn of_loader(minecraft_version: &str, loader: Option<&Loader>) -> Self {
        Self {
            minecraft_version: minecraft_version.to_owned(),
            loader: loader.map(|loader| loader.kind),
            loader_version: loader.map(|loader| loader.version.clone()),
        }
    }
}

impl PackState {
    fn of(installed: Option<PackRecord>, latest: Option<Pack>) -> Self {
        let game = match (&installed, &latest) {
            (Some(record), _) => Some(ReleaseGame::of(
                &record.minecraft_version,
                Some(&record.loader),
            )),
            (None, Some(pack)) => Some(ReleaseGame::of(
                &pack.minecraft_version,
                Some(&pack.mod_loader.id),
            )),
            (None, None) => None,
        };
        let kept = installed.as_ref().is_some_and(|record| match &latest {
            Some(pack) => record.stays_behind(pack),
            None => record.kept,
        });
        let behind = match (&installed, &latest) {
            (Some(record), Some(pack)) => !record.is_release(pack),
            _ => false,
        };
        let action = match &installed {
            None => PackAction::Install,
            Some(_) if behind && !kept => PackAction::Update,
            Some(_) => PackAction::Play,
        };
        Self {
            action,
            kept,
            behind,
            installed: installed.map(|record| record.version),
            latest: latest.map(|pack| pack.version),
            game,
        }
    }

    /// The state of an instance that installs from the pack file it keeps: the file's release is the newest there is, and one newer than the installed release is an update, since the file already holds it. `None` for the file when it is gone.
    fn of_pack_file(installed: Option<PackRecord>, kept: Option<&KeptPack>) -> Self {
        let game = match (&installed, kept) {
            (Some(record), _) => Some(ReleaseGame::of(
                &record.minecraft_version,
                Some(&record.loader),
            )),
            (None, Some(kept)) => Some(ReleaseGame::of_game(kept.game())),
            (None, None) => None,
        };
        let action = match (&installed, kept) {
            (None, _) => PackAction::Install,
            (Some(record), Some(kept)) if record.version != kept.version() => PackAction::Update,
            (Some(_), _) => PackAction::Play,
        };
        Self {
            action,
            installed: installed.map(|record| record.version),
            latest: kept.map(|kept| kept.version().to_owned()),
            kept: false,
            behind: action == PackAction::Update,
            game,
        }
    }

    /// The state of an instance without a pack: it has no releases, and it plays once what it runs on is in place.
    fn of_game(minecraft_version: &str, loader: Option<&str>, ready: bool) -> Self {
        Self {
            action: match ready {
                true => PackAction::Play,
                false => PackAction::Install,
            },
            installed: None,
            latest: None,
            kept: false,
            behind: false,
            game: Some(ReleaseGame::of(minecraft_version, loader)),
        }
    }
}

/// The releases of one instance's modpack: the installed one against the newest its source has, the versions its site lists, and the pack file that carries the release of an instance made from one.
#[derive(Clone, Copy)]
pub struct Versions<'a> {
    installer: &'a Installer,
}

impl<'a> Versions<'a> {
    pub(crate) fn new(installer: &'a Installer) -> Self {
        Self { installer }
    }

    /// Compares the installed release with the newest one and downloads nothing. For the app's pack the app is asked, for a pack of another site that site; when neither can be asked, an installed release is offered as it is. An instance that was created before the app said what its modpack is called is named here, and as long as nothing is installed its folder is named with it, once.
    pub async fn pack_state(
        self,
        source: &(impl PackSource + AppContent),
    ) -> Result<PackState, InstallError> {
        let installer = self.installer;
        let Origin::Createrington { slug } = &installer.instance.origin else {
            return self.pack_file_state(source).await;
        };
        let installed = installer.record().await?;
        let latest = match self.latest_pack(source, slug).await {
            Ok(pack) => {
                installer.describe(&pack).await;
                if installed.is_none() {
                    installer.name_folder().await;
                }
                Some(pack)
            }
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

    /// The main action for what is installed, without asking the app which release is the newest. For an instance that installs from the pack file it keeps, the file's release is the newest.
    pub async fn installed_state(self) -> Result<PackState, InstallError> {
        let installer = self.installer;
        match &installer.instance.origin {
            Origin::Createrington { .. } => Ok(PackState::of(installer.record().await?, None)),
            Origin::Custom {
                minecraft_version,
                loader,
            } => {
                installer.instance.usable()?;
                let game = GameVersion::parse(minecraft_version, loader.as_deref())?;
                let ready = is_ready(&installer.shared.layout.shared(), &game).await?;
                Ok(PackState::of_game(
                    minecraft_version,
                    loader.as_deref(),
                    ready,
                ))
            }
            Origin::Modrinth { .. } | Origin::Curseforge { .. } => {
                let installed = installer.record().await?;
                let kept = match KeptPack::read_kept(
                    &installer.instance.origin,
                    installer.instance.folder(),
                )
                .await
                {
                    Ok(kept) => kept,
                    Err(InstallError::PackFileGone) => {
                        log::warn!(
                            "the instance {} has lost its pack file",
                            installer.instance.id
                        );
                        None
                    }
                    Err(error) => return Err(error),
                };
                Ok(PackState::of_pack_file(installed, kept.as_ref()))
            }
        }
    }

    /// One page of the versions of the modpack the instance installs from, as `PackCatalog::pack_versions` lists them, with the version the instance holds and the newest one that runs on its game. The first page names the newest one itself, and what it says is kept for the next check; a later page asks `newest_pack_version`. `NoPack` for an instance whose pack no site knows. CurseForge is asked with the player's key when one is set, through `app` otherwise.
    pub async fn pack_versions(
        self,
        app: &impl AppContent,
        page: ContentPage,
    ) -> Result<PackVersions, InstallError> {
        let installer = self.installer;
        let Some((site, Some(project_id))) = installer.instance.origin.pack_site() else {
            return Err(InstallError::NoPack);
        };
        let fit = installer.shared.pack_fit().await?;
        let game = self.pack_game().await?;
        let target = game.as_ref().map(manage::target_of).unwrap_or_default();
        let listed = match site {
            ProjectSource::Modrinth => {
                installer
                    .shared
                    .sites
                    .modrinth
                    .files(project_id, &target, page)
                    .await?
            }
            ProjectSource::Curseforge => {
                installer
                    .curseforge(app)
                    .files(project_id, &target, page)
                    .await?
            }
            other @ ProjectSource::Other(_) => return Err(InstallError::ContentNotFound(other)),
        };
        let newest = match &game {
            Some(game) if page.page == 0 => {
                let on_page = listed
                    .files
                    .iter()
                    .find(|file| fits_target(file, &target))
                    .cloned();
                match on_page {
                    None if listed.pagination.total_pages > 1 => {
                        self.newest_pack_version(app, game).await?
                    }
                    found => {
                        self.remember_newest_pack_version(game, found.as_ref());
                        found
                    }
                }
            }
            Some(game) => self.newest_pack_version(app, game).await?,
            None => None,
        };
        let files = listed
            .files
            .into_iter()
            .filter(|file| fits_target(file, &target))
            .map(|file| PackVersion {
                fits: fit.fits(&file),
                file,
            })
            .collect();
        Ok(PackVersions {
            files,
            pagination: listed.pagination,
            held: self.held_version().await?,
            newest: newest.map(|file| file.id),
        })
    }

    /// Downloads the pack file of the modpack version `file` into the instance as the run that gives the instance its pack: listed among the downloads with its size and progress and cancellable until the file is in place. It stays out of the history, where the install of the pack that follows is the run worth keeping. The file is read afterwards, so one that is not a pack fails the run. A run that does not end with the file in place leaves nothing behind.
    pub(crate) async fn fetch_pack_file(self, file: &ContentFile) -> Result<(), InstallError> {
        let installer = self.installer;
        let (_running, progress) = installer.begin(Stop::Possible)?;
        installer
            .declare_shown(
                vec![DownloadItem {
                    kind: DownloadKind::Modpack,
                    action: DownloadAction::Install,
                    name: installer.instance.name.clone(),
                    file: file.file_name.clone(),
                    icon_url: installer.instance.icon_url(),
                }],
                false,
            )
            .await;
        let fetched = async {
            self.fetch_pack_file_within(file, &progress, Step::Pack)
                .await?;
            installer.pass_the_last_stop()
        };
        let fetched = fetched.await;
        installer.finish(fetched).await
    }

    /// Downloads the pack file of `file` next to the one the instance keeps, as `step` of the run `progress` belongs to, reads it as a pack, notes that the instance holds that version now, and only then puts it in the kept one's place. A download that fails, is cancelled, brings no pack or whose version the instance file does not take is removed and leaves the kept file as it was; a run that ends between the note and the move leaves the file next to the kept one, and `finish_pack_swap` moves it at the next run.
    async fn fetch_pack_file_within(
        self,
        file: &ContentFile,
        progress: &Progress,
        step: Step,
    ) -> Result<(), InstallError> {
        let installer = self.installer;
        let kept = kept_pack_file(&installer.instance.origin).ok_or(InstallError::Pack)?;
        installer.update_step(Some(step));
        let instance = installer.instance.folder();
        let kept = instance.join(kept);
        let incoming = pack::incoming_pack_file(&kept);
        let download = Download {
            path: incoming.clone(),
            ..Download::of_content(file, instance)
                .map_err(|error| InstallError::content_download(file, error))?
        };
        let fetched = async {
            installer
                .shared
                .downloader
                .fetch_unless(vec![download], progress, installer.stop_asked())
                .await?;
            if installer.is_stopping() {
                return Err(InstallError::Cancelled);
            }
            KeptPack::read(&incoming).await?;
            installer
                .instance
                .hold_pack_version(&file.id)
                .await
                .map(drop)
        };
        if let Err(error) = fetched.await {
            if let Err(removal) = tokio::fs::remove_file(&incoming).await {
                if removal.kind() != io::ErrorKind::NotFound {
                    log::warn!(
                        "the pack file that was not taken stays at {}: {removal}",
                        incoming.display()
                    );
                }
            }
            return Err(error);
        }
        tokio::fs::rename(&incoming, &kept).await.map_err(|error| {
            log::warn!(
                "the pack file stays at {} until the next run takes it: {error}",
                incoming.display()
            );
            InstallError::Disk(error)
        })
    }

    /// Takes a downloaded pack file that an earlier run did not get to put in the kept one's place: one that reads as a pack takes its place, one that does not is removed. Answers whether the kept file changed.
    pub(crate) async fn finish_pack_swap(self) -> Result<bool, InstallError> {
        let Some(kept) = kept_pack_file(&self.installer.instance.origin) else {
            return Ok(false);
        };
        let kept = self.installer.instance.folder().join(kept);
        let incoming = pack::incoming_pack_file(&kept);
        if !tokio::fs::try_exists(&incoming).await.unwrap_or(false) {
            return Ok(false);
        }
        match KeptPack::read(&incoming).await {
            Ok(_) => {
                log::info!(
                    "a downloaded pack file was left at {}, it takes the kept file's place",
                    incoming.display()
                );
                tokio::fs::rename(&incoming, &kept)
                    .await
                    .map_err(InstallError::Disk)?;
                Ok(true)
            }
            Err(error) => {
                log::warn!(
                    "the file left at {} is not a pack and is removed: {}",
                    incoming.display(),
                    with_causes(&error)
                );
                tokio::fs::remove_file(&incoming)
                    .await
                    .map_err(InstallError::Disk)?;
                Ok(false)
            }
        }
    }

    /// Puts the pack file of the version `file` is in place of the one the instance keeps, as the run's `Step::Prepare`, and notes that the instance holds that version now.
    pub(crate) async fn swap_pack_file(
        self,
        file: &ContentFile,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        self.fetch_pack_file_within(file, progress, Step::Prepare)
            .await?;
        log::info!("the pack file holds version {} of the modpack now", file.id);
        Ok(())
    }

    /// The ID of the pack file's version on its site as the instance file says right now, which a swapped pack file changes while this installer's copy of the instance keeps the ID it was made with. `None` when the site does not know the file, and for an instance that installs from no pack file.
    pub(crate) async fn held_version(self) -> Result<Option<String>, InstallError> {
        let installer = self.installer;
        let found = installer
            .shared
            .instances
            .find(&installer.instance.id)
            .await?;
        Ok(found.origin.pack_version_id().map(str::to_owned))
    }

    /// The Minecraft version and loader the instance runs: the installed release's, else what the pack file the instance keeps is made for. `None` for an instance without either.
    async fn pack_game(self) -> Result<Option<GameVersion>, InstallError> {
        let installer = self.installer;
        if let Some(game) = installer.game().await? {
            return Ok(Some(game));
        }
        let kept = match KeptPack::read_kept(
            &installer.instance.origin,
            installer.instance.folder(),
        )
        .await
        {
            Ok(kept) => kept,
            Err(InstallError::PackFileGone) => None,
            Err(error) => return Err(error),
        };
        Ok(kept.map(|kept| kept.game().clone()))
    }

    /// What the newest version of the instance's modpack for `game` is remembered under: the site, the project and the game. `None` for an instance that installs from no pack file a site knows.
    fn newest_version_key(self, game: &GameVersion) -> Option<String> {
        let (site, Some(project_id)) = self.installer.instance.origin.pack_site()? else {
            return None;
        };
        let site_name = match site {
            ProjectSource::Modrinth => "modrinth",
            ProjectSource::Curseforge => "curseforge",
            ProjectSource::Other(_) => return None,
        };
        let target = manage::target_of(game);
        Some(format!(
            "{site_name}/{project_id}/{}",
            manage::target_key(&target)
        ))
    }

    /// Keeps `newest` as the site's word on the newest version of the instance's modpack for `game`, as `newest_pack_version` would have found it.
    fn remember_newest_pack_version(self, game: &GameVersion, newest: Option<&ContentFile>) {
        if let Some(key) = self.newest_version_key(game) {
            self.installer
                .shared
                .latest
                .remember_version(&key, &newest.cloned());
        }
    }

    /// The newest version of the modpack on its site that runs on `game`, for an instance that installs from a pack file the site knows. `None` when the site has none, and for every other instance. CurseForge is asked with the player's key when one is set, through `app` otherwise. The site's answer is kept for a minute per pack and game, shared by every installer, since it costs every page of the pack's files until one fits. A second asker waits for the answer under way and takes it; when that answer does not come, it asks on its own.
    pub(crate) async fn newest_pack_version(
        self,
        app: &impl AppContent,
        game: &GameVersion,
    ) -> Result<Option<ContentFile>, InstallError> {
        let installer = self.installer;
        let latest = &installer.shared.latest;
        let Some((site, Some(project_id))) = installer.instance.origin.pack_site() else {
            return Ok(None);
        };
        let Some(key) = self.newest_version_key(game) else {
            return Ok(None);
        };
        if let Some(newest) = latest.remembered_version(&key) {
            return Ok(newest);
        }
        let asking = match latest.ask(&format!("version:{key}")) {
            Ok(asking) => Some(asking),
            Err(mut waiting) => {
                let _ = waiting.changed().await;
                if let Some(newest) = latest.remembered_version(&key) {
                    return Ok(newest);
                }
                None
            }
        };
        let target = manage::target_of(game);
        let answer = match site {
            ProjectSource::Modrinth => {
                newest_fitting(
                    &*installer.shared.sites.modrinth,
                    project_id,
                    &target,
                    |_| true,
                )
                .await
            }
            ProjectSource::Curseforge => {
                newest_fitting(&installer.curseforge(app), project_id, &target, |_| true).await
            }
            ProjectSource::Other(_) => Ok(None),
        };
        if let Ok(newest) = &answer {
            latest.remember_version(&key, newest);
        }
        drop(asking);
        answer
    }

    /// The version with this ID of the modpack the instance installs from, as its site describes it. `ContentNotFound` for a version of another project, `PackUnfit` for one this launcher does not install.
    pub(crate) async fn pack_version(
        self,
        app: &impl AppContent,
        version_id: &str,
    ) -> Result<ContentFile, InstallError> {
        let installer = self.installer;
        let Some((site, project_id)) = installer.instance.origin.pack_site() else {
            return Err(InstallError::NoPack);
        };
        let file = match site {
            ProjectSource::Modrinth => installer.shared.sites.modrinth.file(version_id).await?,
            ProjectSource::Curseforge => installer.curseforge(app).file(version_id).await?,
            other @ ProjectSource::Other(_) => return Err(InstallError::ContentNotFound(other)),
        };
        if project_id.is_some_and(|project| project != file.project_id) {
            return Err(InstallError::ContentNotFound(site));
        }
        if !installer.shared.pack_fit().await?.fits(&file) {
            return Err(InstallError::PackUnfit);
        }
        Ok(file)
    }

    /// The newest release of the pack `slug`: what the app said within the last minute, or the app is asked now. A second asker waits for the answer under way and takes it; when that answer does not come, it asks on its own. An answer that is no answer is not kept.
    pub(crate) async fn latest_pack(
        self,
        source: &impl PackSource,
        slug: &str,
    ) -> Result<Pack, ApiError> {
        let latest = &self.installer.shared.latest;
        if let Some(pack) = latest.remembered(slug) {
            return Ok(pack);
        }
        let asking = match latest.ask(slug) {
            Ok(asking) => Some(asking),
            Err(mut waiting) => {
                let _ = waiting.changed().await;
                if let Some(pack) = latest.remembered(slug) {
                    return Ok(pack);
                }
                None
            }
        };
        let answer = source.latest_pack(slug).await;
        if let Ok(pack) = &answer {
            latest.remember(slug, pack);
        }
        drop(asking);
        answer
    }

    /// `installed_state`, and for an instance that installs from a pack file its site knows, the site's word on the newest version that runs on the installed game: a newer one than the instance holds is noted as `behind` for the Versions tab, never forced, since nothing requires the newest version of another pack. A site that does not answer leaves the state as it is.
    async fn pack_file_state(self, app: &impl AppContent) -> Result<PackState, InstallError> {
        let mut state = self.installed_state().await?;
        let (Some(record), Some(held)) =
            (self.installer.record().await?, self.held_version().await?)
        else {
            return Ok(state);
        };
        let game = record.game()?;
        let newest = match self.newest_pack_version(app, &game).await {
            Ok(newest) => newest,
            Err(error) => {
                log::warn!(
                    "the site did not say which version of the modpack is the newest: {}",
                    with_causes(&error)
                );
                None
            }
        };
        if let Some(newest) = newest {
            if newest.id != held {
                state.behind = true;
            }
            state.latest = Some(newest.version.unwrap_or(newest.display_name));
        }
        Ok(state)
    }
}
