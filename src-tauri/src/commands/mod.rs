pub(crate) mod auth;
pub(crate) mod content;
pub(crate) mod curseforge;
pub(crate) mod downloads;
pub(crate) mod game;
pub(crate) mod import;
pub(crate) mod install;
pub(crate) mod instances;
pub(crate) mod launcher;
pub(crate) mod notices;
pub(crate) mod packs;
pub(crate) mod presence;
pub(crate) mod saves;
pub(crate) mod schematics;
pub(crate) mod screenshots;
pub(crate) mod servers;
pub(crate) mod settings;
pub(crate) mod shortcuts;
pub(crate) mod storage;
pub(crate) mod troubleshooting;
pub(crate) mod update;

use std::sync::Arc;

use launcher_api::{ContentPage, ProjectSource, CONTENT_PAGE_SIZE};
use launcher_auth::Auth;
use launcher_content::{Curseforge, CurseforgeKey, Modrinth, Remembering, Searches, Site};
use launcher_game::{Game, GameError, Settings};
use launcher_install::{InstallError, Installers, Instance, InstanceId, Instances};
use tauri::{AppHandle, Manager};

async fn instance_if_not_running(
    id: &InstanceId,
    instances: &Instances,
    game: &Game,
) -> Result<Instance, InstallError> {
    if game.is_running(id) {
        return Err(InstallError::GameRunning);
    }
    instances.find(id).await
}

async fn instance_if_content_may_change(
    id: &InstanceId,
    app: &AppHandle,
) -> Result<Instance, InstallError> {
    let instance =
        instance_if_not_running(id, &app.state::<Instances>(), &app.state::<Game>()).await?;
    app.state::<Arc<Settings>>()
        .check_content_management(&instance)
        .await?;
    Ok(instance)
}

async fn instance_if_none_running(
    id: &InstanceId,
    instances: &Instances,
    game: &Game,
) -> Result<Instance, InstallError> {
    if game.is_any_running() {
        return Err(InstallError::GameRunning);
    }
    instances.find(id).await
}

fn tidy_shared(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let installers = app.state::<Installers>();
        let game = app.state::<Game>();
        let _ = installers.tidy_shared(|| game.is_any_running()).await;
    });
}

async fn usable_instance(id: &InstanceId, instances: &Instances) -> Result<Instance, GameError> {
    let instance = instances.find(id).await?;
    instance.usable()?;
    Ok(instance)
}

fn site_of(
    app: &AppHandle,
    source: ProjectSource,
) -> Result<Remembering<'_, Site<'_, &Auth>>, InstallError> {
    let site = match source {
        ProjectSource::Curseforge => Site::Curseforge(Curseforge::with_key(
            app.state::<Auth>().inner(),
            app.state::<Arc<CurseforgeKey>>().inner().clone(),
        )),
        ProjectSource::Modrinth => Site::Modrinth(app.state::<Arc<Modrinth>>().inner().as_ref()),
        other @ ProjectSource::Other(_) => return Err(InstallError::ContentNotFound(other)),
    };
    Ok(app.state::<Searches>().inner().remembering(site))
}

fn page_of(page: u32) -> ContentPage {
    ContentPage {
        page,
        limit: CONTENT_PAGE_SIZE,
    }
}
