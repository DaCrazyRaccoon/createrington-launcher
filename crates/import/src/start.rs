use std::path::{Path, PathBuf};

use launcher_api::ProjectSource;
use launcher_content::ContentSource;
use launcher_core::files::blocking_or_none;
use launcher_install::{is_world_open, Carry, InstallError, Installers, Instance, InstanceId};
use serde::Serialize;

use crate::{holdings, worlds_in, Found, ImportError, Kind};

/// An import that started: the new instance the files go into, and whether they wait for its install.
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

/// Starts importing `found` with what `kinds` names, into an instance made for it. An import never goes into an instance the launcher has: every one makes a new instance and leaves the others as they are, also when the launcher holds the same modpack already. An instance linked to a modpack becomes a new instance of the same version, from `site` (the pack file is downloaded as the instance's run, as `PackCatalog::add_pack_version` does it); the pack the app offers is no exception and comes in as the pack of its site. Any other becomes a new instance without a pack on the same Minecraft version and loader. The files are noted for the instance's next run, as `Carrying::prepare` does it, and nothing is copied yet. A world the other launcher's game has open is refused before anything is made. The memory setting is the caller's to carry over.
///
/// `replaces` is the instance of the launcher the new one takes the place of, when the player picked that: one of `found.existing`, anything else is refused as an unknown instance before anything is made. It is noted with the files and not touched here, and the run that copies the files answers it once they are in, for the caller to remove.
pub async fn start<S: ContentSource>(
    installers: &Installers,
    found: &Found,
    kinds: &[Kind],
    replaces: Option<&InstanceId>,
    site: impl FnOnce(ProjectSource) -> Result<S, InstallError>,
) -> Result<Started, ImportError> {
    let folder = PathBuf::from(&found.folder);
    let label = found.launcher.label();
    if kinds.contains(&Kind::Worlds) && is_any_world_open(&folder).await {
        return Err(InstallError::WorldOpen(label.to_owned()).into());
    }
    let is_existing = |id: &InstanceId| found.existing.iter().any(|existing| existing.id == *id);
    if replaces.is_some_and(|id| !is_existing(id)) {
        return Err(InstallError::UnknownInstance.into());
    }
    let entries = entries_of(found, kinds).await?;
    let instance = match &found.pack {
        Some(pack) => {
            let site = site(pack.site.clone())?;
            installers
                .catalog()
                .add_pack_version(&site, &pack.version_id)
                .await?
        }
        None => {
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
        replaces: replaces.cloned(),
    };
    installer.carrying().prepare(carry).await?;
    let installs = installer.carrying().waits_for_install().await?;
    log::info!(
        "importing {} from the {label} into the new instance {}{}",
        found.name,
        instance.id,
        replaces.map_or_else(String::new, |replaced| format!(
            ", which takes the place of {replaced} once its files are in"
        ))
    );
    Ok(Started { instance, installs })
}

async fn entries_of(found: &Found, kinds: &[Kind]) -> Result<Vec<String>, ImportError> {
    let held = holdings(found).await?;
    Ok(held
        .into_iter()
        .filter(|holding| kinds.contains(&holding.kind))
        .flat_map(|holding| holding.entries)
        .collect())
}

async fn is_any_world_open(folder: &Path) -> bool {
    let folder = folder.to_owned();
    blocking_or_none("the look for an open world to import", move || {
        worlds_in(&folder)
            .iter()
            .any(|world| is_world_open(&folder.join("saves").join(world)))
    })
    .await
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use launcher_content::Modrinth;
    use launcher_testing::Scratch;

    use super::*;
    use crate::{
        testing::{files_under, launcher_in, world, write},
        Existing, Launcher, LinkedPack,
    };

    fn found(folder: &Path, linked: bool) -> Found {
        Found {
            launcher: Launcher::Curseforge,
            name: "My copy".into(),
            folder: folder.to_string_lossy().into_owned(),
            minecraft_version: "1.21.1".into(),
            loader: Some("neoforge-21.1.249".into()),
            pack: linked.then(|| LinkedPack {
                site: ProjectSource::Curseforge,
                project_id: "1660984".into(),
                version_id: "9343667".into(),
                name: Some("Createrington Rails 'n Sails".into()),
                version: Some("1.6.0".into()),
            }),
            existing: Vec::new(),
            installs: linked,
            last_played: None,
            worlds: 1,
            memory_mb: None,
            icon_url: None,
        }
    }

    fn no_site(source: ProjectSource) -> Result<Modrinth, InstallError> {
        Err(InstallError::ContentNotFound(source))
    }

    #[tokio::test]
    async fn our_pack_is_asked_of_its_site_and_the_instance_the_launcher_has_of_it_stays_as_it_was()
    {
        let root = Scratch::new("start-ours");
        let game = root.join("other").join("Rails");
        world(&game, "Main");
        write(&game.join("options.txt"), "fov:0.5");
        write(&game.join("config").join("create.toml"), "theirs");
        let (installers, instances) = launcher_in(&root.join("launcher"));
        let had = instances.list().await.unwrap();
        assert_eq!(had[0].pack_slug(), Some("createrington"));
        let ours = had[0].folder().to_owned();
        world(&ours, "Main");
        write(&ours.join("options.txt"), "fov:1.0");
        write(&ours.join("config").join("create.toml"), "mine");
        let before = files_under(&ours);
        let asked = RefCell::new(Vec::new());
        let kinds = [Kind::Worlds, Kind::Options, Kind::Configs];

        let refused = start(&installers, &found(&game, true), &kinds, None, |source| {
            asked.borrow_mut().push(source.clone());
            no_site(source)
        })
        .await;

        assert_eq!(
            *asked.borrow(),
            [ProjectSource::Curseforge],
            "the pack comes from its site, as a new instance"
        );
        assert!(matches!(
            refused,
            Err(ImportError::Install(InstallError::ContentNotFound(
                ProjectSource::Curseforge
            )))
        ));
        assert_eq!(
            files_under(&ours),
            before,
            "nothing is noted for, or copied into, the instance the launcher has"
        );
        assert_eq!(instances.list().await.unwrap(), had);
    }

    #[tokio::test]
    async fn starting_on_a_pack_whose_site_is_not_known_makes_no_instance() {
        let root = Scratch::new("start-pack-refused");
        let game = root.join("other").join("Pack");
        world(&game, "Main");
        let (installers, instances) = launcher_in(&root.join("launcher"));
        let before = instances.list().await.unwrap().len();

        let linked = found(&game, true);
        let refused = start(&installers, &linked, &[Kind::Worlds], None, no_site).await;

        assert!(matches!(
            refused,
            Err(ImportError::Install(InstallError::ContentNotFound(
                ProjectSource::Curseforge
            )))
        ));
        assert_eq!(instances.list().await.unwrap().len(), before);
    }

    #[tokio::test]
    async fn only_an_instance_that_holds_the_modpack_can_be_named_to_replace() {
        let root = Scratch::new("start-replaces");
        let game = root.join("other").join("Pack");
        world(&game, "Main");
        let (installers, instances) = launcher_in(&root.join("launcher"));
        let had = instances.list().await.unwrap();
        let other = had[0].id.clone();
        let asked = RefCell::new(Vec::new());
        let site = |source: ProjectSource| {
            asked.borrow_mut().push(source.clone());
            no_site(source)
        };
        let unheld = found(&game, true);
        let held = Found {
            existing: vec![Existing {
                id: other.clone(),
                name: had[0].name.clone(),
                folder: had[0].folder_name(),
            }],
            ..found(&game, true)
        };
        let kinds = [Kind::Worlds];

        let refused = start(&installers, &unheld, &kinds, Some(&other), site).await;

        assert!(matches!(
            refused,
            Err(ImportError::Install(InstallError::UnknownInstance))
        ));
        assert!(asked.borrow().is_empty(), "refused before anything is made");
        let taken = start(&installers, &held, &kinds, Some(&other), site).await;
        assert!(matches!(
            taken,
            Err(ImportError::Install(InstallError::ContentNotFound(_)))
        ));
        assert_eq!(asked.borrow().len(), 1, "one that holds it goes on");
        assert_eq!(instances.list().await.unwrap(), had);
    }
}
