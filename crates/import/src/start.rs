use std::path::{Path, PathBuf};

use launcher_api::{PackOffer, ProjectSource};
use launcher_content::ContentSource;
use launcher_install::{
    world_open, Carry, InstallError, Installers, Instance, InstanceProject, Instances,
};
use serde::Serialize;

use crate::{holdings, worlds_in, Found, ImportError, Kind};

/// An import that started: the instance the files go into, and whether they wait for its install.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(
    feature = "bindings",
    derive(ts_rs::TS),
    ts(export, rename = "ImportStarted")
)]
#[serde(rename_all = "camelCase")]
pub struct Started {
    pub instance: Instance,
    /// The instance's modpack is not installed yet: its install copies the files at its end. When `false`, `Carrying::run` copies them now.
    pub installs: bool,
}

/// Starts importing `found` with what `kinds` names: into the launcher's instance of the pack the app offers when `found` is that pack (one is made when there is none); else into a new instance of the same modpack version, from `site` (the pack file is downloaded as the instance's run, as `PackCatalog::add_pack_version` does it); else into a new instance without a pack on the same Minecraft version and loader. The files are noted for the instance's next run, as `Carrying::prepare` does it, and nothing is copied yet. A world the other launcher's game has open is refused before anything is made. The memory setting is the caller's to carry over.
pub async fn start<S: ContentSource>(
    installers: &Installers,
    instances: &Instances,
    found: &Found,
    kinds: &[Kind],
    offers: &[PackOffer],
    site: impl FnOnce(ProjectSource) -> Result<S, InstallError>,
) -> Result<Started, ImportError> {
    let folder = PathBuf::from(&found.folder);
    let label = found.launcher.label();
    if kinds.contains(&Kind::Worlds) && any_world_open(&folder).await {
        return Err(InstallError::WorldOpen(label.to_owned()).into());
    }
    let entries = entries_of(found, kinds).await?;
    let instance = match (&found.createrington, &found.pack) {
        (Some(slug), _) => {
            let offer = offers.iter().find(|offer| offer.slug == *slug);
            let name = offer.map_or(found.name.as_str(), |offer| offer.name.as_str());
            let project = offer
                .and_then(|offer| offer.latest.as_ref())
                .and_then(|latest| latest.project.as_ref())
                .map(|project| InstanceProject {
                    name: project.name.clone(),
                    summary: project.summary.clone(),
                    icon_url: project.icon_url.clone(),
                    url: project.url.clone(),
                });
            instances.of_pack(slug, name, project).await?
        }
        (None, Some(pack)) => {
            let site = site(pack.site.clone())?;
            installers
                .catalog()
                .add_pack_version(&site, &pack.version_id)
                .await?
        }
        (None, None) => {
            let (minecraft_version, loader) = (&found.minecraft_version, found.loader.as_deref());
            installers
                .create_custom(&found.name, minecraft_version, loader)
                .await?
        }
    };
    let installer = installers.of(&instance);
    let carry = Carry {
        from: folder,
        source: label.to_owned(),
        entries,
        renamed: Default::default(),
    };
    installer.carrying().prepare(carry).await?;
    let installs = installer.carrying().waits_for_install().await?;
    log::info!(
        "importing {} from the {label} into the instance {}",
        found.name,
        instance.id
    );
    Ok(Started { instance, installs })
}

/// The entries of the game folder of `found` that `kinds` copy.
async fn entries_of(found: &Found, kinds: &[Kind]) -> Result<Vec<String>, ImportError> {
    let found = found.clone();
    let kinds = kinds.to_vec();
    let launcher = found.launcher;
    tokio::task::spawn_blocking(move || {
        let held = holdings(&found)?;
        Ok(held
            .into_iter()
            .filter(|holding| kinds.contains(&holding.kind))
            .flat_map(|holding| holding.entries)
            .collect())
    })
    .await
    .map_err(std::io::Error::other)
    .and_then(|entries| entries)
    .map_err(|source| ImportError::Unreadable { launcher, source })
}

async fn any_world_open(folder: &Path) -> bool {
    let folder = folder.to_owned();
    tokio::task::spawn_blocking(move || {
        worlds_in(&folder)
            .iter()
            .any(|world| world_open(&folder.join("saves").join(world)))
    })
    .await
    .unwrap_or(false)
}
