use std::{
    collections::HashMap,
    convert::Infallible,
    future::Future,
    path::Path,
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError,
    },
    time::Duration,
};

use launcher_api::{
    AppSession, ContentCategory, ContentFile, ContentFiles, ContentFilters, ContentKind,
    ContentLoader, ContentPage, ContentQuery, ContentSearch, ContentTarget, PackFolder, PackOffer,
    Project, ProjectSource, CONTENT_PAGE_SIZE,
};
use launcher_auth::{
    Auth, AuthFailure, Build, KeyringStore, Membership, MembershipFile, PackReleases, Profile,
    SignInStep, TokenStore,
};
use launcher_content::{
    Categories, Changelogs, ContentError, ContentSource, Curseforge, CurseforgeAccess,
    CurseforgeKey, HashedFile, IdentifiedFile, InstalledContent, KeyFailure, KeyStatus, KeyStore,
    KeyStoreError, Modrinth, NewestFile, PackFit, ProjectDetails,
};
use launcher_core::{
    config::{self, LauncherInfo},
    instance::{self, Claim},
    link,
    notes::{self, ReleaseNotes},
};
use launcher_game::{
    Game, GameError, GameExit, GameFailure, LastView, LogShare, MemorySettings, Player, Playtime,
};
use launcher_install::{
    AppHost, ContentHits, ContentInstalled, ContentItem, ContentPlan, ContentUpdate,
    ContentUpdates, ContentVersions, DownloadEntry, DownloadItem, InstallError, InstallFailure,
    InstallOutcome, InstallStatus, Installers, Instance, InstanceId, Instances, Layout, LoaderKind,
    LoaderVersion, PackFilePreview, PackHits, PackSites, PackState, PackVersions, RemovePlan,
    RunningDownload,
};
use launcher_presence::{Activity, Presence};
use launcher_screenshots::{Screenshot, Screenshots, ScreenshotsFailure};
use launcher_servers::{ServerAddress, ServerRow, ServerStatus, Servers, ServersFailure};
use serde::Serialize;
use tauri::{
    http::{header, Request, Response, StatusCode, Uri},
    AppHandle, Emitter, Manager, State, UriSchemeResponder, Url, WebviewWindowBuilder,
};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::{Update, UpdaterExt};

const UPDATE_CHECK_TIMEOUT: Duration = Duration::from_secs(5);
const UPDATE_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);
const LOG_FILE_NAME: &str = "launcher";
const LOG_FILE_MAX_BYTES: u128 = 1_000_000;
const LOG_FILES_KEPT: usize = 2;
const ACCEPT_RETRY_DELAY: Duration = Duration::from_secs(1);
const LOGO_SCHEME: &str = "logo";
const LOGO_BASE_URL: &str = if cfg!(windows) {
    "http://logo.localhost/"
} else {
    "logo://localhost/"
};
const LOGO_CACHE_CONTROL: &str = "private, max-age=3600";
const SHOT_SCHEME: &str = "shot";
const SHOT_BASE_URL: &str = if cfg!(windows) {
    "http://shot.localhost/"
} else {
    "shot://localhost/"
};
const SHOT_CACHE_CONTROL: &str = "private, max-age=31536000, immutable";
const SHOT_THUMBNAIL: &str = "thumbnail";
const SHOT_ORIGINAL: &str = "original";
const MEMBERSHIP_FILE: &str = "membership.json";
const MEMBERSHIP_EVENT: &str = "membership";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ContentRow {
    #[serde(flatten)]
    item: ContentItem,
    logo_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ContentUpdateRow {
    source: ProjectSource,
    #[serde(flatten)]
    update: ContentUpdate,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct ContentUpdateRows {
    updates: Vec<ContentUpdateRow>,
    stale: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ContentRows {
    items: Vec<ContentRow>,
    stale: bool,
}

#[derive(Debug, Clone, Serialize)]
struct RunningDownloads {
    runs: Vec<RunningDownload>,
    revision: u64,
}

fn logo_url(instance: &InstanceId, item: &ContentItem) -> Option<String> {
    let entry = item.logo.as_deref()?;
    let params = [
        ("instance", instance.to_string()),
        ("path", item.entry.path.clone()),
        ("entry", entry.to_owned()),
    ];
    Url::parse_with_params(LOGO_BASE_URL, &params)
        .ok()
        .map(String::from)
}

fn serve_logo(app: AppHandle, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
    tauri::async_runtime::spawn(async move {
        let response = match logo_bytes(&app, request.uri()).await {
            Ok((bytes, media_type)) => Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, media_type)
                .header(header::CACHE_CONTROL, LOGO_CACHE_CONTROL)
                .body(bytes),
            Err(status) => Response::builder().status(status).body(Vec::new()),
        };
        match response {
            Ok(response) => responder.respond(response),
            Err(error) => log::warn!("could not answer a logo request: {error}"),
        }
    });
}

async fn logo_bytes(app: &AppHandle, uri: &Uri) -> Result<(Vec<u8>, &'static str), StatusCode> {
    let url = Url::parse(&uri.to_string()).map_err(|_| StatusCode::BAD_REQUEST)?;
    let mut instance = None;
    let mut path = None;
    let mut entry = None;
    for (key, value) in url.query_pairs() {
        match &*key {
            "instance" => instance = Some(value.into_owned()),
            "path" => path = Some(value.into_owned()),
            "entry" => entry = Some(value.into_owned()),
            _ => {}
        }
    }
    let (Some(instance), Some(path), Some(entry)) = (instance, path, entry) else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let id: InstanceId = instance.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let found = app
        .state::<Instances>()
        .find(&id)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;
    found.usable().map_err(|_| StatusCode::NOT_FOUND)?;
    match launcher_install::logo(found.folder(), &path, &entry).await {
        Ok(Some(logo)) => Ok(logo),
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(error) => {
            log::debug!("no logo for {path}: {error}");
            Err(StatusCode::NOT_FOUND)
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ScreenshotRow {
    #[serde(flatten)]
    screenshot: Screenshot,
    thumbnail_url: String,
    url: String,
}

fn shot_url(instance: &InstanceId, screenshot: &Screenshot, size: &str) -> String {
    let params = [
        ("instance", instance.to_string()),
        ("name", screenshot.name.clone()),
        ("size", size.to_owned()),
        (
            "at",
            format!("{}-{}", screenshot.modified_at, screenshot.bytes),
        ),
    ];
    Url::parse_with_params(SHOT_BASE_URL, &params)
        .map(String::from)
        .unwrap_or_default()
}

fn screenshot_row(instance: &InstanceId, screenshot: Screenshot) -> ScreenshotRow {
    ScreenshotRow {
        thumbnail_url: shot_url(instance, &screenshot, SHOT_THUMBNAIL),
        url: shot_url(instance, &screenshot, SHOT_ORIGINAL),
        screenshot,
    }
}

fn serve_shot(app: AppHandle, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
    tauri::async_runtime::spawn(async move {
        let response = match shot_bytes(&app, request.uri()).await {
            Ok((bytes, media_type)) => Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, media_type)
                .header(header::CACHE_CONTROL, SHOT_CACHE_CONTROL)
                .body(bytes),
            Err(status) => Response::builder().status(status).body(Vec::new()),
        };
        match response {
            Ok(response) => responder.respond(response),
            Err(error) => log::warn!("could not answer a screenshot request: {error}"),
        }
    });
}

async fn shot_bytes(app: &AppHandle, uri: &Uri) -> Result<(Vec<u8>, &'static str), StatusCode> {
    let url = Url::parse(&uri.to_string()).map_err(|_| StatusCode::BAD_REQUEST)?;
    let mut instance = None;
    let mut name = None;
    let mut size = None;
    for (key, value) in url.query_pairs() {
        match &*key {
            "instance" => instance = Some(value.into_owned()),
            "name" => name = Some(value.into_owned()),
            "size" => size = Some(value.into_owned()),
            _ => {}
        }
    }
    let (Some(instance), Some(name), Some(size)) = (instance, name, size) else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let id: InstanceId = instance.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let found = app
        .state::<Instances>()
        .find(&id)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;
    let screenshots = app.state::<Screenshots>();
    let picture = match size.as_str() {
        SHOT_THUMBNAIL => screenshots.thumbnail(&found, &name).await,
        SHOT_ORIGINAL => screenshots.original(&found, &name).await,
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    match picture {
        Ok(picture) => Ok((picture.bytes, picture.media_type)),
        Err(error) => {
            log::debug!("no {size} of the screenshot {name}: {error}");
            Err(match error.kind() {
                "unknown-screenshot" => StatusCode::NOT_FOUND,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            })
        }
    }
}

#[derive(Default)]
struct PendingUpdate(Mutex<Option<Update>>);

#[derive(Default)]
struct UpdateProgress(Mutex<Option<UpdateDownload>>);

#[derive(Debug, Clone, Copy, Serialize)]
struct UpdateDownload {
    downloaded: u64,
    total: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateOffer {
    version: String,
    required: bool,
    download_url: Option<String>,
}

#[tauri::command]
fn launcher_info() -> LauncherInfo {
    config::launcher_info()
}

#[tauri::command]
async fn auth_restore(auth: State<'_, Auth>) -> Result<Option<Profile>, AuthFailure> {
    Ok(auth.restore().await?)
}

#[tauri::command]
async fn auth_sign_in(app: AppHandle, auth: State<'_, Auth>) -> Result<Profile, AuthFailure> {
    let open_browser = |url: &str| {
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|error| error.to_string())
    };
    Ok(auth.sign_in(open_browser).await?)
}

#[tauri::command]
fn auth_step(auth: State<'_, Auth>) -> Option<SignInStep> {
    auth.step()
}

#[tauri::command]
fn auth_cancel_sign_in(auth: State<'_, Auth>) {
    auth.cancel_sign_in();
}

#[tauri::command]
async fn auth_sign_out(auth: State<'_, Auth>) -> Result<(), AuthFailure> {
    Ok(auth.sign_out().await?)
}

#[tauri::command]
fn apply_open(app: AppHandle) -> Result<(), String> {
    app.opener()
        .open_url(config::apply_url(), None::<&str>)
        .map_err(|error| {
            log::warn!("could not open the application page: {error}");
            error.to_string()
        })
}

#[tauri::command]
fn link_open(app: AppHandle, url: String) -> Result<(), String> {
    if !link::is_web_link(&url) {
        log::warn!("refused to open an address that is not a web link");
        return Err("This link cannot be opened".into());
    }
    app.opener().open_url(&url, None::<&str>).map_err(|error| {
        log::warn!("could not open a link: {error}");
        error.to_string()
    })
}

fn layout(app: &AppHandle) -> tauri::Result<Layout> {
    Ok(Layout::new(app.path().app_local_data_dir()?))
}

#[tauri::command]
async fn release_notes(app: AppHandle) -> Result<ReleaseNotes, String> {
    let dir = layout(&app).map_err(|error| error.to_string())?.data();
    let load = move || notes::load(&dir, config::launcher_info().version);
    tauri::async_runtime::spawn_blocking(load)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn release_notes_seen(app: AppHandle) -> Result<(), String> {
    let dir = layout(&app).map_err(|error| error.to_string())?.data();
    let mark = move || notes::mark_seen(&dir, config::launcher_info().version);
    tauri::async_runtime::spawn_blocking(mark)
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| {
            log::warn!("could not note that the release notes were shown: {error}");
            error.to_string()
        })
}

#[tauri::command]
fn logs_open(app: AppHandle) -> Result<(), String> {
    let folder = app
        .path()
        .app_log_dir()
        .map_err(|error| error.to_string())?;
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|error| {
            log::warn!("could not open {}: {error}", folder.display());
            error.to_string()
        })
}

#[tauri::command]
async fn instances_list(instances: State<'_, Instances>) -> Result<Vec<Instance>, InstallFailure> {
    Ok(instances.list().await?)
}

#[tauri::command]
async fn instance_folder_open(
    instance: InstanceId,
    app: AppHandle,
    instances: State<'_, Instances>,
) -> Result<(), InstallFailure> {
    let instance = instances.find(&instance).await?;
    let folder = instance.folder();
    if let Err(error) = app
        .opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
    {
        log::warn!("could not open {}: {error}", folder.display());
    }
    Ok(())
}

#[tauri::command]
async fn instance_contents(
    instance: InstanceId,
    refresh: bool,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    modrinth: State<'_, Arc<Modrinth>>,
    key: State<'_, Arc<CurseforgeKey>>,
) -> Result<ContentRows, InstallFailure> {
    let found = instances.find(&instance).await?;
    let curseforge = Curseforge::with_key(auth.inner(), key.inner().clone());
    let contents = installers
        .of(&found)
        .contents(
            auth.inner(),
            modrinth.inner().as_ref(),
            &curseforge,
            refresh,
        )
        .await?;
    Ok(ContentRows {
        stale: contents.stale,
        items: contents
            .items
            .into_iter()
            .map(|item| ContentRow {
                logo_url: logo_url(&instance, &item),
                item,
            })
            .collect(),
    })
}

#[tauri::command]
async fn packs_list(auth: State<'_, Auth>) -> Result<Vec<PackOffer>, InstallFailure> {
    Ok(auth.packs().await.map_err(InstallError::from)?)
}

#[tauri::command]
async fn instance_of_pack(
    slug: String,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
) -> Result<Instance, InstallFailure> {
    let offers = auth.packs().await.map_err(InstallError::from)?;
    let offer = offers
        .into_iter()
        .find(|offer| offer.slug == slug)
        .ok_or(InstallError::PackGone)?;
    let project = offer.latest.as_ref().and_then(|pack| pack.project.as_ref());
    Ok(instances.of_pack(&offer.slug, &offer.name, project).await?)
}

async fn instance_at_rest(
    id: &InstanceId,
    instances: &Instances,
    game: &Game,
) -> Result<Instance, InstallError> {
    if game.is_running(id) {
        return Err(InstallError::GameRunning);
    }
    instances.find(id).await
}

async fn all_at_rest(
    id: &InstanceId,
    instances: &Instances,
    game: &Game,
) -> Result<Instance, InstallError> {
    if game.is_any_running() {
        return Err(InstallError::GameRunning);
    }
    instances.find(id).await
}

#[tauri::command]
async fn install_start(
    instance: InstanceId,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<InstallOutcome, InstallFailure> {
    let instance = instance_at_rest(&instance, &instances, &game).await?;
    Ok(installers.of(&instance).install(auth.inner()).await?)
}

#[tauri::command]
async fn install_release(
    instance: InstanceId,
    version: String,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<InstallOutcome, InstallFailure> {
    let instance = instance_at_rest(&instance, &instances, &game).await?;
    let installer = installers.of(&instance);
    Ok(installer.install_release(auth.inner(), &version).await?)
}

#[tauri::command]
async fn install_newest(
    instance: InstanceId,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<InstallOutcome, InstallFailure> {
    let instance = instance_at_rest(&instance, &instances, &game).await?;
    Ok(installers
        .of(&instance)
        .install_newest(auth.inner())
        .await?)
}

#[tauri::command]
async fn install_repair(
    instance: InstanceId,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<InstallOutcome, InstallFailure> {
    let instance = all_at_rest(&instance, &instances, &game).await?;
    let no_game = || match game.is_any_running() {
        true => Err(InstallError::GameRunning),
        false => Ok(()),
    };
    Ok(installers
        .of(&instance)
        .repair_when(auth.inner(), no_game)
        .await?)
}

#[tauri::command]
fn install_cancel(instance: InstanceId, installers: State<'_, Installers>) -> bool {
    installers.cancel(&instance)
}

#[tauri::command]
fn install_status(instance: InstanceId, installers: State<'_, Installers>) -> InstallStatus {
    installers.status(&instance)
}

#[tauri::command]
fn downloads_running(installers: State<'_, Installers>) -> RunningDownloads {
    RunningDownloads {
        runs: installers.running(),
        revision: installers.history().revision(),
    }
}

#[tauri::command]
async fn downloads_history(
    installers: State<'_, Installers>,
) -> Result<Vec<DownloadEntry>, String> {
    installers.history().entries().await.map_err(|error| {
        log::warn!("could not read the download history: {error}");
        error.to_string()
    })
}

#[tauri::command]
async fn downloads_forget(ids: Vec<i64>, installers: State<'_, Installers>) -> Result<(), String> {
    installers.history().forget(ids).await.map_err(|error| {
        log::warn!("could not take downloads off the history: {error}");
        error.to_string()
    })
}

#[tauri::command]
async fn downloads_dropped(
    item: DownloadItem,
    installers: State<'_, Installers>,
) -> Result<(), ()> {
    installers.history().never_started(item).await;
    Ok(())
}

#[tauri::command]
async fn content_switch(
    instance: InstanceId,
    path: String,
    enabled: bool,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<(), InstallFailure> {
    let instance = instance_at_rest(&instance, &instances, &game).await?;
    Ok(installers
        .of(&instance)
        .content_switch(&path, enabled)
        .await?)
}

#[tauri::command]
async fn content_updates(
    instance: InstanceId,
    refresh: bool,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    modrinth: State<'_, Arc<Modrinth>>,
    key: State<'_, Arc<CurseforgeKey>>,
) -> Result<ContentUpdateRows, InstallFailure> {
    let installer = installers.of(&instances.find(&instance).await?);
    let curseforge = Curseforge::with_key(auth.inner(), key.inner().clone());
    let (from_curseforge, from_modrinth) = tokio::join!(
        installer.content_updates(&curseforge, refresh),
        installer.content_updates(modrinth.inner().as_ref(), refresh),
    );
    let from_curseforge = match from_curseforge {
        Err(InstallError::CurseforgeUnavailable) => ContentUpdates::default(),
        answer => answer?,
    };
    let mut rows = ContentUpdateRows::default();
    let answers = [
        (ProjectSource::Curseforge, from_curseforge),
        (ProjectSource::Modrinth, from_modrinth?),
    ];
    for (source, answer) in answers {
        rows.stale |= answer.stale;
        rows.updates
            .extend(answer.updates.into_iter().map(|update| ContentUpdateRow {
                source: source.clone(),
                update,
            }));
    }
    Ok(rows)
}

enum Site<'a> {
    Curseforge(Curseforge<&'a Auth>),
    Modrinth(&'a Modrinth),
}

impl<'a> Site<'a> {
    fn of(app: &'a AppHandle, source: ProjectSource) -> Result<Self, InstallError> {
        match source {
            ProjectSource::Curseforge => Ok(Self::Curseforge(Curseforge::with_key(
                app.state::<Auth>().inner(),
                app.state::<Arc<CurseforgeKey>>().inner().clone(),
            ))),
            ProjectSource::Modrinth => Ok(Self::Modrinth(
                app.state::<Arc<Modrinth>>().inner().as_ref(),
            )),
            other @ ProjectSource::Other(_) => Err(InstallError::ContentNotFound(other)),
        }
    }
}

impl ContentSource for Site<'_> {
    fn site(&self) -> ProjectSource {
        match self {
            Self::Curseforge(site) => site.site(),
            Self::Modrinth(site) => site.site(),
        }
    }

    async fn search(&self, query: &ContentQuery) -> Result<ContentSearch, ContentError> {
        match self {
            Self::Curseforge(site) => site.search(query).await,
            Self::Modrinth(site) => site.search(query).await,
        }
    }

    async fn search_packs(
        &self,
        query: &ContentQuery,
        fit: &PackFit,
    ) -> Result<ContentSearch, ContentError> {
        match self {
            Self::Curseforge(site) => site.search_packs(query, fit).await,
            Self::Modrinth(site) => site.search_packs(query, fit).await,
        }
    }

    async fn categories(&self, kind: &ContentKind) -> Result<Vec<ContentCategory>, ContentError> {
        match self {
            Self::Curseforge(site) => site.categories(kind).await,
            Self::Modrinth(site) => site.categories(kind).await,
        }
    }

    async fn projects(&self, ids: &[&str]) -> Result<Vec<Project>, ContentError> {
        match self {
            Self::Curseforge(site) => site.projects(ids).await,
            Self::Modrinth(site) => site.projects(ids).await,
        }
    }

    async fn project_details(&self, id: &str) -> Result<ProjectDetails, ContentError> {
        match self {
            Self::Curseforge(site) => site.project_details(id).await,
            Self::Modrinth(site) => site.project_details(id).await,
        }
    }

    async fn files(
        &self,
        project_id: &str,
        target: &ContentTarget,
        page: ContentPage,
    ) -> Result<ContentFiles, ContentError> {
        match self {
            Self::Curseforge(site) => site.files(project_id, target, page).await,
            Self::Modrinth(site) => site.files(project_id, target, page).await,
        }
    }

    async fn file(&self, id: &str) -> Result<ContentFile, ContentError> {
        match self {
            Self::Curseforge(site) => site.file(id).await,
            Self::Modrinth(site) => site.file(id).await,
        }
    }

    async fn files_by_id(&self, ids: &[&str]) -> Result<Vec<ContentFile>, ContentError> {
        match self {
            Self::Curseforge(site) => site.files_by_id(ids).await,
            Self::Modrinth(site) => site.files_by_id(ids).await,
        }
    }

    async fn changelog(
        &self,
        project_id: &str,
        file_id: &str,
    ) -> Result<Option<String>, ContentError> {
        match self {
            Self::Curseforge(site) => site.changelog(project_id, file_id).await,
            Self::Modrinth(site) => site.changelog(project_id, file_id).await,
        }
    }

    async fn newest(
        &self,
        installed: &[InstalledContent],
        target: &ContentTarget,
    ) -> Result<Vec<NewestFile>, ContentError> {
        match self {
            Self::Curseforge(site) => site.newest(installed, target).await,
            Self::Modrinth(site) => site.newest(installed, target).await,
        }
    }

    async fn identify(&self, files: &[HashedFile]) -> Result<Vec<IdentifiedFile>, ContentError> {
        match self {
            Self::Curseforge(site) => site.identify(files).await,
            Self::Modrinth(site) => site.identify(files).await,
        }
    }
}

#[tauri::command]
async fn content_search(
    instance: InstanceId,
    source: ProjectSource,
    kind: ContentKind,
    text: String,
    filters: ContentFilters,
    page: u32,
    app: AppHandle,
) -> Result<ContentHits, InstallFailure> {
    let instance = app.state::<Instances>().find(&instance).await?;
    let installer = app.state::<Installers>().of(&instance);
    let site = Site::of(&app, source)?;
    let page = ContentPage {
        page,
        limit: CONTENT_PAGE_SIZE,
    };
    Ok(installer
        .content_search(&site, kind, &text, filters, page)
        .await?)
}

#[tauri::command]
async fn content_count(
    instance: InstanceId,
    source: ProjectSource,
    kind: ContentKind,
    text: String,
    filters: ContentFilters,
    app: AppHandle,
) -> Result<u32, InstallFailure> {
    let instance = app.state::<Instances>().find(&instance).await?;
    let installer = app.state::<Installers>().of(&instance);
    let site = Site::of(&app, source)?;
    Ok(installer.content_count(&site, kind, &text, filters).await?)
}

#[tauri::command]
async fn content_categories(
    source: ProjectSource,
    kind: ContentKind,
    app: AppHandle,
    categories: State<'_, Categories>,
) -> Result<Vec<ContentCategory>, InstallFailure> {
    let site = Site::of(&app, source)?;
    let found = categories
        .get(&site, &kind)
        .await
        .map_err(InstallError::from)?;
    Ok(found)
}

#[tauri::command]
async fn content_plan_newest(
    instance: InstanceId,
    source: ProjectSource,
    project_id: String,
    app: AppHandle,
) -> Result<ContentPlan, InstallFailure> {
    let instance = app.state::<Instances>().find(&instance).await?;
    let installer = app.state::<Installers>().of(&instance);
    let site = Site::of(&app, source)?;
    let mut plan = installer.content_plan_newest(&site, &project_id).await?;
    plan.look_elsewhere(app.state::<Arc<Modrinth>>().inner().as_ref())
        .await;
    Ok(plan)
}

#[tauri::command]
async fn content_plan(
    instance: InstanceId,
    source: ProjectSource,
    file_id: String,
    app: AppHandle,
) -> Result<ContentPlan, InstallFailure> {
    let instance = app.state::<Instances>().find(&instance).await?;
    let installer = app.state::<Installers>().of(&instance);
    let site = Site::of(&app, source)?;
    let mut plan = installer.content_plan(&site, &file_id).await?;
    plan.look_elsewhere(app.state::<Arc<Modrinth>>().inner().as_ref())
        .await;
    Ok(plan)
}

#[tauri::command]
async fn content_folder_open(
    instance: InstanceId,
    folder: PackFolder,
    app: AppHandle,
) -> Result<(), InstallFailure> {
    let instance = app.state::<Instances>().find(&instance).await?;
    let installer = app.state::<Installers>().of(&instance);
    let path = installer.content_folder(folder).await?;
    if let Err(error) = app.opener().open_path(path.to_string_lossy(), None::<&str>) {
        log::warn!("could not open {}: {error}", path.display());
    }
    Ok(())
}

#[tauri::command]
async fn content_details(
    instance: InstanceId,
    source: ProjectSource,
    project_id: String,
    app: AppHandle,
) -> Result<ProjectDetails, InstallFailure> {
    let instance = app.state::<Instances>().find(&instance).await?;
    let installer = app.state::<Installers>().of(&instance);
    let site = Site::of(&app, source)?;
    Ok(installer.content_details(&site, &project_id).await?)
}

#[tauri::command]
async fn content_versions(
    instance: InstanceId,
    source: ProjectSource,
    project_id: String,
    page: u32,
    app: AppHandle,
) -> Result<ContentVersions, InstallFailure> {
    let instance = app.state::<Instances>().find(&instance).await?;
    let installer = app.state::<Installers>().of(&instance);
    let site = Site::of(&app, source)?;
    let page = ContentPage {
        page,
        limit: CONTENT_PAGE_SIZE,
    };
    Ok(installer.content_versions(&site, &project_id, page).await?)
}

#[tauri::command]
async fn content_changelog(
    source: ProjectSource,
    project_id: String,
    file_id: String,
    app: AppHandle,
    changelogs: State<'_, Changelogs>,
) -> Result<Option<String>, InstallFailure> {
    let site = Site::of(&app, source)?;
    let changelog = changelogs
        .get(&site, &project_id, &file_id)
        .await
        .map_err(InstallError::from)?;
    Ok(changelog)
}

#[tauri::command]
async fn content_install(
    instance: InstanceId,
    source: ProjectSource,
    file_id: String,
    chosen: Vec<String>,
    app: AppHandle,
) -> Result<ContentInstalled, InstallFailure> {
    let instance =
        instance_at_rest(&instance, &app.state::<Instances>(), &app.state::<Game>()).await?;
    let installer = app.state::<Installers>().of(&instance);
    let site = Site::of(&app, source)?;
    Ok(installer.content_install(&site, &file_id, &chosen).await?)
}

#[tauri::command]
async fn content_update(
    instance: InstanceId,
    source: ProjectSource,
    file_id: String,
    app: AppHandle,
) -> Result<ContentInstalled, InstallFailure> {
    let instance =
        instance_at_rest(&instance, &app.state::<Instances>(), &app.state::<Game>()).await?;
    let installer = app.state::<Installers>().of(&instance);
    let site = Site::of(&app, source)?;
    Ok(installer.content_update(&site, &file_id).await?)
}

#[tauri::command]
async fn content_remove_plan(
    instance: InstanceId,
    path: String,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
) -> Result<RemovePlan, InstallFailure> {
    let instance = instances.find(&instance).await?;
    Ok(installers.of(&instance).content_remove_plan(&path).await?)
}

#[tauri::command]
async fn content_remove(
    instance: InstanceId,
    paths: Vec<String>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<(), InstallFailure> {
    let instance = instance_at_rest(&instance, &instances, &game).await?;
    Ok(installers.of(&instance).content_remove(&paths).await?)
}

#[tauri::command]
async fn pack_remove(
    instance: InstanceId,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<(), InstallFailure> {
    let instance = instance_at_rest(&instance, &instances, &game).await?;
    installers.remove(&instance).await?;
    game.remove_logs(&instance).await;
    Ok(())
}

#[tauri::command]
async fn pack_state(
    instance: InstanceId,
    ask_app: bool,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
) -> Result<PackState, InstallFailure> {
    let installer = installers.of(&instances.find(&instance).await?);
    if !ask_app {
        return Ok(installer.installed_state().await?);
    }
    Ok(installer.pack_state(auth.inner()).await?)
}

#[tauri::command]
async fn pack_releases(
    instance: InstanceId,
    page: u32,
    limit: u32,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
) -> Result<PackReleases, InstallFailure> {
    let instance = instances.find(&instance).await?;
    let slug = instance.pack_slug().ok_or(InstallError::NoPack)?;
    Ok(auth
        .pack_releases(slug, page, limit)
        .await
        .map_err(InstallError::from)?)
}

#[tauri::command]
async fn instance_pack_versions(
    instance: InstanceId,
    page: u32,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
) -> Result<PackVersions, InstallFailure> {
    let instance = instances.find(&instance).await?;
    let page = ContentPage {
        page,
        limit: CONTENT_PAGE_SIZE,
    };
    Ok(installers
        .instance_pack_versions(&instance, auth.inner(), page)
        .await?)
}

#[tauri::command]
async fn minecraft_versions(
    installers: State<'_, Installers>,
) -> Result<Vec<String>, InstallFailure> {
    Ok(installers.minecraft_versions().await?)
}

#[tauri::command]
async fn instance_import_pack_file(
    path: String,
    app: AppHandle,
    installers: State<'_, Installers>,
    modrinth: State<'_, Arc<Modrinth>>,
) -> Result<Instance, InstallFailure> {
    let curseforge = Site::of(&app, ProjectSource::Curseforge)?;
    Ok(installers
        .import_pack_file(Path::new(&path), modrinth.inner().as_ref(), &curseforge)
        .await?)
}

#[tauri::command]
async fn loader_versions(
    loader: LoaderKind,
    minecraft_version: String,
    installers: State<'_, Installers>,
) -> Result<Vec<LoaderVersion>, InstallFailure> {
    Ok(installers
        .loader_versions(loader, &minecraft_version)
        .await?)
}

#[tauri::command]
async fn instance_create_custom(
    name: String,
    minecraft_version: String,
    loader: Option<String>,
    installers: State<'_, Installers>,
) -> Result<Instance, InstallFailure> {
    Ok(installers
        .create_custom(&name, &minecraft_version, loader.as_deref())
        .await?)
}

#[tauri::command]
async fn pack_search(
    source: ProjectSource,
    text: String,
    filters: ContentFilters,
    page: u32,
    app: AppHandle,
    installers: State<'_, Installers>,
) -> Result<PackHits, InstallFailure> {
    let site = Site::of(&app, source)?;
    let page = ContentPage {
        page,
        limit: CONTENT_PAGE_SIZE,
    };
    Ok(installers.search_packs(&site, &text, filters, page).await?)
}

#[tauri::command]
async fn pack_count(
    source: ProjectSource,
    text: String,
    filters: ContentFilters,
    app: AppHandle,
    installers: State<'_, Installers>,
) -> Result<u32, InstallFailure> {
    let site = Site::of(&app, source)?;
    Ok(installers.count_packs(&site, &text, filters).await?)
}

#[tauri::command]
async fn pack_details(
    source: ProjectSource,
    project_id: String,
    app: AppHandle,
    installers: State<'_, Installers>,
) -> Result<ProjectDetails, InstallFailure> {
    let site = Site::of(&app, source)?;
    Ok(installers.pack_details(&site, &project_id).await?)
}

#[tauri::command]
async fn pack_versions(
    source: ProjectSource,
    project_id: String,
    page: u32,
    app: AppHandle,
    installers: State<'_, Installers>,
) -> Result<PackVersions, InstallFailure> {
    let site = Site::of(&app, source)?;
    let page = ContentPage {
        page,
        limit: CONTENT_PAGE_SIZE,
    };
    Ok(installers.pack_versions(&site, &project_id, page).await?)
}

#[tauri::command]
async fn pack_newest(
    source: ProjectSource,
    project_id: String,
    loader: Option<ContentLoader>,
    minecraft_version: Option<String>,
    app: AppHandle,
    installers: State<'_, Installers>,
) -> Result<ContentFile, InstallFailure> {
    let site = Site::of(&app, source)?;
    Ok(installers
        .pack_newest(&site, &project_id, loader, minecraft_version)
        .await?)
}

#[tauri::command]
async fn instance_add_pack_version(
    source: ProjectSource,
    version_id: String,
    app: AppHandle,
    installers: State<'_, Installers>,
) -> Result<Instance, InstallFailure> {
    let site = Site::of(&app, source)?;
    Ok(installers.add_pack_version(&site, &version_id).await?)
}

#[tauri::command]
async fn pack_file_peek(
    path: String,
    installers: State<'_, Installers>,
) -> Result<PackFilePreview, InstallFailure> {
    Ok(installers.peek_pack_file(Path::new(&path)).await?)
}

async fn signed_in_player(auth: &Auth) -> Result<Player, GameFailure> {
    if auth.access_token().await.is_none() {
        if let Err(error) = auth.restore().await {
            let failure = AuthFailure::from(error);
            let still_signed_in = auth.profile().await.is_some();
            return Err(GameFailure {
                kind: if still_signed_in {
                    failure.kind
                } else {
                    GameError::SignedOut.kind()
                },
                message: failure.message,
            });
        }
    }
    let signed_out = || GameFailure::from(GameError::SignedOut);
    let access_token = auth.access_token().await.ok_or_else(signed_out)?;
    let profile = auth.profile().await.ok_or_else(signed_out)?;
    Ok(Player {
        name: profile.name,
        uuid: profile.uuid,
        access_token,
    })
}

async fn usable_instance(id: &InstanceId, instances: &Instances) -> Result<Instance, GameError> {
    let instance = instances.find(id).await?;
    instance.usable()?;
    Ok(instance)
}

#[tauri::command]
async fn game_start(
    instance: InstanceId,
    server: Option<String>,
    app: AppHandle,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<GameExit, GameFailure> {
    let server = server
        .map(|server| ServerAddress::parse(&server).map(|address| address.to_string()))
        .transpose()
        .map_err(|error| GameFailure {
            kind: "address",
            message: error.to_string(),
        })?;
    let instance = usable_instance(&instance, &instances).await?;
    let no_repair = || match installers.repairing() {
        true => Err(GameError::from(InstallError::Repairing)),
        false => Ok(()),
    };
    no_repair()?;
    let player = signed_in_player(&auth).await?;
    let installer = installers.of(&instance);
    let profile = installer.profile().await.map_err(GameError::from)?;
    let presence = app.state::<Presence>();
    let minimized = AtomicBool::new(false);
    let shown = Mutex::new(None);
    let on_window = || {
        minimize_main_window(&app);
        minimized.store(true, Ordering::Relaxed);
        let playing = presence.play(Activity::playing(&shown_modpack(&instance)));
        *shown.lock().unwrap_or_else(PoisonError::into_inner) = Some(playing);
    };
    let exit = game
        .play_when(
            &instance,
            &profile,
            player,
            server.as_deref(),
            no_repair,
            on_window,
        )
        .await;
    drop(shown);
    if minimized.load(Ordering::Relaxed) {
        show_main_window(&app);
    }
    Ok(exit?)
}

fn shown_modpack(instance: &Instance) -> launcher_presence::Modpack {
    launcher_presence::Modpack {
        name: instance.name.clone(),
        icon_url: instance
            .project
            .as_ref()
            .and_then(|project| project.icon_url.clone()),
    }
}

#[tauri::command]
async fn presence_page(
    instance: Option<InstanceId>,
    page: launcher_presence::Page,
    instances: State<'_, Instances>,
    presence: State<'_, Presence>,
) -> Result<(), InstallFailure> {
    let activity = match instance {
        Some(id) => Activity::browsing(&shown_modpack(&instances.find(&id).await?), page),
        None => Activity::browsing_launcher(page),
    };
    presence.browse(activity);
    Ok(())
}

#[tauri::command]
fn presence_leave(presence: State<'_, Presence>) {
    presence.leave();
}

#[tauri::command]
async fn servers_list(
    instances: State<'_, Instances>,
    servers: State<'_, Servers>,
) -> Result<Vec<ServerRow>, ServersFailure> {
    let listed = instances.list().await?;
    Ok(servers.list(&listed).await?)
}

#[tauri::command]
async fn server_check(
    key: String,
    servers: State<'_, Servers>,
) -> Result<ServerStatus, ServersFailure> {
    Ok(servers.check(&key).await?)
}

#[tauri::command]
async fn server_star(
    key: String,
    on: bool,
    servers: State<'_, Servers>,
) -> Result<(), ServersFailure> {
    Ok(servers.star(&key, on).await?)
}

#[tauri::command]
async fn screenshots_list(
    instance: InstanceId,
    instances: State<'_, Instances>,
    screenshots: State<'_, Screenshots>,
) -> Result<Vec<ScreenshotRow>, ScreenshotsFailure> {
    let found = instances.find(&instance).await?;
    let listed = screenshots.list(&found).await?;
    Ok(listed
        .into_iter()
        .map(|screenshot| screenshot_row(&instance, screenshot))
        .collect())
}

#[tauri::command]
async fn screenshot_delete(
    instance: InstanceId,
    name: String,
    instances: State<'_, Instances>,
    screenshots: State<'_, Screenshots>,
) -> Result<(), ScreenshotsFailure> {
    let found = instances.find(&instance).await?;
    Ok(screenshots.delete(&found, &name).await?)
}

#[tauri::command]
async fn screenshot_copy(
    instance: InstanceId,
    name: String,
    instances: State<'_, Instances>,
    screenshots: State<'_, Screenshots>,
) -> Result<(), ScreenshotsFailure> {
    let found = instances.find(&instance).await?;
    Ok(screenshots.copy(&found, &name).await?)
}

#[tauri::command]
async fn screenshot_reveal(
    instance: InstanceId,
    name: String,
    app: AppHandle,
    instances: State<'_, Instances>,
    screenshots: State<'_, Screenshots>,
) -> Result<(), ScreenshotsFailure> {
    let found = instances.find(&instance).await?;
    let path = screenshots.file(&found, &name).await?;
    if let Err(error) = app.opener().reveal_item_in_dir(&path) {
        log::warn!("could not show {}: {error}", path.display());
    }
    Ok(())
}

#[tauri::command]
async fn screenshots_folder_open(
    instance: InstanceId,
    app: AppHandle,
    instances: State<'_, Instances>,
) -> Result<(), ScreenshotsFailure> {
    let found = instances.find(&instance).await?;
    let folder = Screenshots::folder_made(&found).await?;
    if let Err(error) = app
        .opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
    {
        log::warn!("could not open {}: {error}", folder.display());
    }
    Ok(())
}

#[tauri::command]
async fn discord_presence_get(game: State<'_, Game>) -> Result<bool, ()> {
    Ok(game.discord_presence().await)
}

#[tauri::command]
async fn discord_presence_set(
    on: bool,
    game: State<'_, Game>,
    presence: State<'_, Presence>,
) -> Result<bool, GameFailure> {
    Ok(presence.switch_with(game.set_discord_presence(on)).await?)
}

#[tauri::command]
fn game_status(instance: InstanceId, game: State<'_, Game>) -> bool {
    game.is_running(&instance)
}

#[tauri::command]
fn game_running(game: State<'_, Game>) -> Option<InstanceId> {
    game.running()
}

#[tauri::command]
fn game_stop(instance: InstanceId, game: State<'_, Game>) -> bool {
    game.stop(&instance)
}

#[tauri::command]
async fn game_last_played(
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<HashMap<InstanceId, u64>, InstallFailure> {
    let mut played = HashMap::new();
    for instance in instances.list().await? {
        if let Some(at) = game.last_played(&instance).await {
            played.insert(instance.id, at);
        }
    }
    Ok(played)
}

#[tauri::command]
async fn game_playtime(
    instance: InstanceId,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<Playtime, InstallFailure> {
    let instance = instances.find(&instance).await?;
    Ok(game.playtime(&instance).await)
}

#[tauri::command]
async fn view_last_get(game: State<'_, Game>) -> Result<LastView, ()> {
    Ok(game.last_view().await)
}

#[tauri::command]
async fn view_last_set(view: LastView, game: State<'_, Game>) -> Result<(), GameFailure> {
    Ok(game.set_last_view(view).await?)
}

struct ManagedSession(AppHandle);

impl AppSession for ManagedSession {
    fn bearer(&self) -> Pin<Box<dyn Future<Output = Option<String>> + Send + '_>> {
        Box::pin(async move { self.0.state::<Auth>().bearer().await })
    }

    fn refused<'a>(&'a self, bearer: &'a str) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async move { self.0.state::<Auth>().refused(bearer).await })
    }
}

struct Keyring(KeyringStore);

impl KeyStore for Keyring {
    fn load(&self) -> Result<Option<String>, KeyStoreError> {
        self.0
            .load()
            .map_err(|error| KeyStoreError(Box::new(error)))
    }

    fn save(&self, key: &str) -> Result<(), KeyStoreError> {
        self.0
            .save(key)
            .map_err(|error| KeyStoreError(Box::new(error)))
    }

    fn clear(&self) -> Result<(), KeyStoreError> {
        self.0
            .clear()
            .map_err(|error| KeyStoreError(Box::new(error)))
    }
}

#[tauri::command]
async fn curseforge_key_status(key: State<'_, Arc<CurseforgeKey>>) -> Result<KeyStatus, ()> {
    Ok(key.status().await)
}

#[tauri::command]
async fn curseforge_access(
    auth: State<'_, Auth>,
    key: State<'_, Arc<CurseforgeKey>>,
) -> Result<CurseforgeAccess, ()> {
    let member = auth.membership().await.is_some_and(Membership::is_member);
    Ok(CurseforgeAccess::of(member, key.status().await))
}

#[tauri::command]
async fn curseforge_key_set(
    key: String,
    holder: State<'_, Arc<CurseforgeKey>>,
) -> Result<KeyStatus, KeyFailure> {
    Ok(holder.set(&key).await?)
}

#[tauri::command]
async fn curseforge_key_clear(
    holder: State<'_, Arc<CurseforgeKey>>,
) -> Result<KeyStatus, KeyFailure> {
    Ok(holder.clear().await?)
}

#[tauri::command]
async fn log_share(
    instance: InstanceId,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
    share: State<'_, LogShare>,
) -> Result<String, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    Ok(game.share_log(&instance, &share).await?)
}

#[tauri::command]
async fn memory_get(
    instance: InstanceId,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<MemorySettings, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    Ok(game.memory(&instance).await)
}

#[tauri::command]
async fn memory_set_launcher(
    instance: InstanceId,
    memory_mb: u64,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<MemorySettings, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    Ok(game.set_launcher_memory(&instance, memory_mb).await?)
}

#[tauri::command]
async fn memory_set_custom(
    instance: InstanceId,
    memory_mb: Option<u64>,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<MemorySettings, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    Ok(game.set_custom_memory(&instance, memory_mb).await?)
}

#[tauri::command]
async fn content_management_get(
    instance: InstanceId,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<bool, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    Ok(game.content_management(&instance).await)
}

#[tauri::command]
async fn content_management_set(
    instance: InstanceId,
    on: bool,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<bool, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    Ok(game.set_content_management(&instance, on).await?)
}

async fn find_update(app: &AppHandle) -> tauri_plugin_updater::Result<Option<Update>> {
    let Some(source) = config::update_source() else {
        return Ok(None);
    };
    let updater = app
        .updater_builder()
        .endpoints(vec![source.endpoint.parse()?])?
        .timeout(UPDATE_CHECK_TIMEOUT)
        .build()?;
    updater.check().await
}

fn manual_download_url(update: &Update) -> Option<String> {
    use tauri::utils::{config::BundleType, platform::bundle_type};

    if !cfg!(target_os = "linux") || matches!(bundle_type(), Some(BundleType::AppImage)) {
        return None;
    }
    let url = update.download_url.to_string();
    Some(launcher_core::update::deb_next_to(&url).unwrap_or(url))
}

#[tauri::command]
async fn update_check(app: AppHandle) -> Option<UpdateOffer> {
    let mut update = match find_update(&app).await {
        Ok(update) => update?,
        Err(error) => {
            log::warn!("update check failed: {error}");
            return None;
        }
    };
    update.timeout = Some(UPDATE_DOWNLOAD_TIMEOUT);
    let version = update.version.clone();
    let required = update.raw_json["required"].as_bool().unwrap_or(false);
    let download_url = manual_download_url(&update);
    match (required, &download_url) {
        (true, None) => log::info!("version {version} is available and required"),
        (false, None) => log::info!("version {version} is available"),
        (_, Some(url)) => log::info!(
            "version {version} is available at {url}, this build does not replace itself"
        ),
    }
    *app.state::<PendingUpdate>().0.lock().ok()? = Some(update);
    Some(UpdateOffer {
        version,
        required,
        download_url,
    })
}

fn set_update_progress(app: &AppHandle, progress: Option<UpdateDownload>) {
    if let Ok(mut current) = app.state::<UpdateProgress>().0.lock() {
        *current = progress;
    }
}

#[tauri::command]
async fn update_install(app: AppHandle) -> Result<(), String> {
    let update = app
        .state::<PendingUpdate>()
        .0
        .lock()
        .ok()
        .and_then(|pending| pending.clone())
        .ok_or("No update is waiting to be installed")?;
    if manual_download_url(&update).is_some() {
        return Err("This launcher cannot replace itself".to_owned());
    }
    set_update_progress(
        &app,
        Some(UpdateDownload {
            downloaded: 0,
            total: None,
        }),
    );
    let downloaded = Mutex::new(0u64);
    let on_chunk = |chunk: usize, total: Option<u64>| {
        let Ok(mut downloaded) = downloaded.lock() else {
            return;
        };
        *downloaded += chunk as u64;
        set_update_progress(
            &app,
            Some(UpdateDownload {
                downloaded: *downloaded,
                total,
            }),
        );
    };
    let result = update.download_and_install(on_chunk, || {}).await;
    set_update_progress(&app, None);
    result.map_err(|error| {
        log::error!("update install failed: {error}");
        error.to_string()
    })?;
    app.restart()
}

#[tauri::command]
fn update_progress(progress: State<'_, UpdateProgress>) -> Option<UpdateDownload> {
    progress.0.lock().ok().and_then(|current| *current)
}

fn log_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    let file = TargetKind::LogDir {
        file_name: Some(LOG_FILE_NAME.into()),
    };
    tauri_plugin_log::Builder::new()
        .targets([Target::new(TargetKind::Stdout), Target::new(file)])
        .level(log::LevelFilter::Info)
        .max_file_size(LOG_FILE_MAX_BYTES)
        .rotation_strategy(RotationStrategy::KeepSome(LOG_FILES_KEPT))
        .timezone_strategy(TimezoneStrategy::UseUtc)
        .build()
}

fn show_main_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

fn minimize_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.minimize();
    }
}

fn single_instance_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("single-instance")
        .setup(|app, _| {
            match instance::claim(&layout(app)?.data()) {
                Ok(Claim::First(running)) => {
                    let app = app.clone();
                    std::thread::spawn(move || loop {
                        match running.wait_for_second() {
                            Ok(()) => {
                                log::info!("launcher started again, showing the open window");
                                show_main_window(&app);
                            }
                            Err(error) => {
                                log::warn!("could not accept a second launcher: {error}");
                                std::thread::sleep(ACCEPT_RETRY_DELAY);
                            }
                        }
                    });
                }
                Ok(Claim::Second { notified }) => {
                    if notified {
                        log::info!("launcher is already running, leaving it to the open window");
                    } else {
                        log::warn!("launcher is already running but could not be reached");
                    }
                    app.cleanup_before_exit();
                    std::process::exit(0);
                }
                Err(error) => log::warn!("could not check for a running launcher: {error}"),
            }
            Ok(())
        })
        .build()
}

async fn forward_membership(
    app: AppHandle,
    mut changes: tokio::sync::watch::Receiver<Option<Membership>>,
) {
    while changes.changed().await.is_ok() {
        let membership = *changes.borrow_and_update();
        if let Some(membership) = membership {
            if let Err(error) = app.emit(MEMBERSHIP_EVENT, membership) {
                log::warn!("the window could not be told about the membership: {error}");
            }
        }
    }
}

fn log_panics() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        log::error!("launcher crashed: {panic}");
        default_hook(panic);
    }));
}

pub fn run() {
    log_panics();

    let build = Build {
        version: config::launcher_info().version.to_owned(),
        platform: config::platform(),
    };

    let mut builder = tauri::Builder::default()
        .plugin(log_plugin())
        .plugin(single_instance_plugin())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol(LOGO_SCHEME, |context, request, responder| {
            serve_logo(context.app_handle().clone(), request, responder)
        })
        .register_asynchronous_uri_scheme_protocol(SHOT_SCHEME, |context, request, responder| {
            serve_shot(context.app_handle().clone(), request, responder)
        });
    if let Some(source) = config::update_source() {
        builder = builder.plugin(
            tauri_plugin_updater::Builder::new()
                .pubkey(source.public_key)
                .headers(build.headers())
                .build(),
        );
    }

    builder
        .manage(PendingUpdate::default())
        .manage(UpdateProgress::default())
        .setup(move |app| {
            let root = app.path().app_local_data_dir()?;
            let layout = Layout::new(&root);
            let auth = Auth::new(
                config::msa_client_id(),
                config::api_base_url(),
                &build,
                KeyringStore::microsoft(config::channel()),
                KeyringStore::app(config::channel()),
                MembershipFile::at(layout.data().join(MEMBERSHIP_FILE)),
            )?;
            tauri::async_runtime::spawn(forward_membership(
                app.handle().clone(),
                auth.membership_changes(),
            ));
            app.manage(auth);
            app.manage(Game::new(layout.settings(), app.path().app_log_dir()?));
            let instances = Instances::new(&root, config::channel());
            app.manage(instances.clone());
            let app_host = AppHost {
                base_url: config::api_base_url().to_owned(),
                build,
                session: Arc::new(ManagedSession(app.handle().clone())),
            };
            let modrinth = Arc::new(Modrinth::new()?);
            let curseforge_key = Arc::new(CurseforgeKey::new(Arc::new(Keyring(
                KeyringStore::curseforge_key(),
            ))));
            let sites = PackSites {
                modrinth: Arc::clone(&modrinth),
                curseforge_key: Some(Arc::clone(&curseforge_key)),
            };
            app.manage(Installers::new(root, instances, app_host, sites)?);
            app.manage(Servers::new(&layout)?);
            app.manage(Screenshots::new(&layout));
            app.manage(modrinth);
            app.manage(Changelogs::new());
            app.manage(Categories::new());
            app.manage(curseforge_key);
            app.manage(LogShare::new()?);
            let (presence, showing) = Presence::new(config::discord_client_id());
            app.manage(presence);
            tauri::async_runtime::spawn(showing);
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let game = handle.state::<Game>();
                let stored = async { Ok::<_, Infallible>(game.discord_presence().await) };
                let _ = handle.state::<Presence>().switch_with(stored).await;
            });
            let windows = &app.config().app.windows;
            for window in windows.iter().filter(|window| !window.create) {
                WebviewWindowBuilder::from_config(app.handle(), window)?
                    .data_directory(layout.webview())
                    .build()?;
            }
            let info = config::launcher_info();
            log::info!(
                "launcher {} started on the {:?} channel",
                info.version,
                info.channel
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            launcher_info,
            auth_restore,
            auth_sign_in,
            auth_step,
            auth_cancel_sign_in,
            auth_sign_out,
            apply_open,
            link_open,
            release_notes,
            release_notes_seen,
            logs_open,
            update_check,
            update_install,
            update_progress,
            curseforge_key_status,
            curseforge_access,
            curseforge_key_set,
            curseforge_key_clear,
            instances_list,
            instance_of_pack,
            packs_list,
            minecraft_versions,
            loader_versions,
            instance_create_custom,
            pack_search,
            pack_count,
            pack_details,
            pack_versions,
            instance_pack_versions,
            pack_newest,
            instance_add_pack_version,
            pack_file_peek,
            instance_import_pack_file,
            instance_folder_open,
            instance_contents,
            install_start,
            install_release,
            install_newest,
            install_repair,
            install_cancel,
            install_status,
            downloads_running,
            downloads_history,
            downloads_forget,
            downloads_dropped,
            content_switch,
            content_updates,
            content_update,
            content_search,
            content_plan_newest,
            content_plan,
            content_folder_open,
            content_details,
            content_versions,
            content_changelog,
            content_categories,
            content_count,
            content_install,
            content_remove_plan,
            content_remove,
            pack_remove,
            pack_state,
            pack_releases,
            game_start,
            game_status,
            game_running,
            game_stop,
            game_last_played,
            game_playtime,
            view_last_get,
            view_last_set,
            log_share,
            memory_get,
            memory_set_launcher,
            memory_set_custom,
            content_management_get,
            content_management_set,
            discord_presence_get,
            discord_presence_set,
            presence_page,
            presence_leave,
            servers_list,
            server_check,
            server_star,
            screenshots_list,
            screenshot_delete,
            screenshot_copy,
            screenshot_reveal,
            screenshots_folder_open
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
