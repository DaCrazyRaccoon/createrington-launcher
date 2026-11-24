use std::path::{Path, PathBuf};

use launcher_api::{PackOffer, ProjectSource};
use launcher_content::ContentSource;
use launcher_core::files::blocking_or_none;
use launcher_install::{
    is_world_open, Carry, InstallError, Installers, Instance, InstanceProject, Instances,
};
use serde::Serialize;

use crate::{holdings, worlds_in, Found, ImportError, Kind, LinkedPack};

/// Where an import puts an instance, picked from what the scan found of it. The pack the app offers wins over the link to its site, so an instance of our pack never becomes a pack of the site's.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Destination<'a> {
    /// The launcher's instance of the pack the app offers, named and described as the app's list does while the pack is on it.
    Ours {
        slug: &'a str,
        name: &'a str,
        project: Option<InstanceProject>,
    },
    /// A new instance of the same version of the modpack, from its site.
    Pack(&'a LinkedPack),
    /// A new instance without a pack, on the same Minecraft version and loader.
    Custom,
}

pub(crate) fn destination_of<'a>(found: &'a Found, offers: &'a [PackOffer]) -> Destination<'a> {
    match (&found.createrington, &found.pack) {
        (Some(slug), _) => {
            let offer = offers.iter().find(|offer| offer.slug == *slug);
            let project = offer
                .and_then(|offer| offer.latest.as_ref())
                .and_then(|latest| latest.project.as_ref())
                .map(|project| InstanceProject {
                    name: project.name.clone(),
                    summary: project.summary.clone(),
                    icon_url: project.icon_url.clone(),
                    url: project.url.clone(),
                });
            Destination::Ours {
                slug,
                name: offer.map_or(found.name.as_str(), |offer| offer.name.as_str()),
                project,
            }
        }
        (None, Some(pack)) => Destination::Pack(pack),
        (None, None) => Destination::Custom,
    }
}

/// Marks each of `found` with whether importing it installs a modpack before it copies. Only the pack the app offers needs a look: the launcher's instance of it, the oldest as `Instances::of_pack` takes it, installs nothing when it is ready to play. Instances that cannot be listed or read count as not ready, which is logged.
pub(crate) async fn mark_installs(
    found: &mut [Found],
    installers: &Installers,
    instances: &Instances,
) {
    let mut listed: Option<Vec<Instance>> = None;
    for one in found {
        let Some(slug) = one.createrington.as_deref() else {
            one.installs = one.pack.is_some();
            continue;
        };
        if listed.is_none() {
            let known = instances.list().await.unwrap_or_else(|error| {
                log::warn!("the instances are not known, an import counts on an install: {error}");
                Vec::new()
            });
            listed = Some(known);
        }
        let ours = listed
            .iter()
            .flatten()
            .find(|instance| instance.pack_slug() == Some(slug));
        one.installs = match ours {
            None => true,
            Some(instance) => {
                let waits = installers.of(instance).carrying().waits_for_install().await;
                waits.unwrap_or_else(|error| {
                    log::warn!(
                        "whether the instance {} is ready to play is not known, an import counts on an install: {error}",
                        instance.id
                    );
                    true
                })
            }
        };
    }
}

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

/// Starts importing `found` with what `kinds` names, into the instance `destination_of` picks: the launcher's instance of the pack the app offers when `found` is that pack (one is made when there is none); else a new instance of the same modpack version, from `site` (the pack file is downloaded as the instance's run, as `PackCatalog::add_pack_version` does it); else a new instance without a pack on the same Minecraft version and loader. The files are noted for the instance's next run, as `Carrying::prepare` does it, and nothing is copied yet. A world the other launcher's game has open is refused before anything is made. The memory setting is the caller's to carry over.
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
    if kinds.contains(&Kind::Worlds) && is_any_world_open(&folder).await {
        return Err(InstallError::WorldOpen(label.to_owned()).into());
    }
    let entries = entries_of(found, kinds).await?;
    let instance = match destination_of(found, offers) {
        Destination::Ours {
            slug,
            name,
            project,
        } => instances.of_pack(slug, name, project).await?,
        Destination::Pack(pack) => {
            let site = site(pack.site.clone())?;
            installers
                .catalog()
                .add_pack_version(&site, &pack.version_id)
                .await?
        }
        Destination::Custom => {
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
    use launcher_content::Modrinth;
    use launcher_testing::Scratch;

    use super::*;
    use crate::{
        testing::{launcher_in, offer_of, world, write},
        Launcher,
    };

    fn found(folder: &Path, ours: Option<&str>, linked: bool) -> Found {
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
            createrington: ours.map(str::to_owned),
            installs: false,
            last_played: None,
            worlds: 1,
            memory_mb: None,
            icon_url: None,
            manifest_name: None,
        }
    }

    #[test]
    fn our_pack_goes_into_the_launchers_instance_named_as_the_app_names_it() {
        let folder = Path::new("game");
        let offers = [offer_of("createrington")];
        let linked = found(folder, Some("createrington"), true);

        let Destination::Ours {
            slug,
            name,
            project,
        } = destination_of(&linked, &offers)
        else {
            panic!("our pack wins over the link to its site");
        };

        assert_eq!(slug, "createrington");
        assert_eq!(name, "Createrington");
        let project = project.unwrap();
        assert_eq!(project.name, "Createrington Rails 'n Sails");
        assert!(project.url.ends_with("/createrington-rails-n-sails"));
        let from_a_zip = found(folder, Some("createrington"), false);
        assert!(matches!(
            destination_of(&from_a_zip, &offers),
            Destination::Ours { .. }
        ));
    }

    #[test]
    fn our_pack_the_app_stopped_offering_keeps_the_name_the_other_launcher_gave_it() {
        let gone = found(Path::new("game"), Some("createrington"), true);
        let offers = [offer_of("another")];

        let destination = destination_of(&gone, &offers);

        assert_eq!(
            destination,
            Destination::Ours {
                slug: "createrington",
                name: "My copy",
                project: None,
            }
        );
    }

    #[test]
    fn a_pack_of_a_site_becomes_a_new_instance_of_it_and_no_pack_a_custom_one() {
        let offers = [offer_of("createrington")];
        let linked = found(Path::new("game"), None, true);
        let unlinked = found(Path::new("game"), None, false);

        assert_eq!(
            destination_of(&linked, &offers),
            Destination::Pack(linked.pack.as_ref().unwrap())
        );
        assert_eq!(destination_of(&unlinked, &offers), Destination::Custom);
    }

    fn no_site(source: ProjectSource) -> Result<Modrinth, InstallError> {
        Err(InstallError::ContentNotFound(source))
    }

    #[tokio::test]
    async fn starting_on_our_pack_notes_the_files_for_the_launchers_instance_of_it() {
        let root = Scratch::new("start-ours");
        let game = root.join("other").join("Rails");
        world(&game, "Main");
        write(&game.join("options.txt"), "fov:0.5");
        write(&game.join("servers.dat"), "servers");
        let (installers, instances) = launcher_in(&root.join("launcher"));
        let had = instances.list().await.unwrap();
        let slug = had[0].pack_slug().unwrap().to_owned();
        let offers = [offer_of(&slug)];
        let mut scanned = [found(&game, Some(&slug), true)];
        mark_installs(&mut scanned, &installers, &instances).await;
        let [found] = scanned;
        let kinds = [Kind::Worlds, Kind::Options];

        let started = start(&installers, &instances, &found, &kinds, &offers, no_site)
            .await
            .unwrap();

        assert_eq!(
            started.instance.id, had[0].id,
            "the instance the launcher has"
        );
        assert_eq!(instances.list().await.unwrap().len(), 1);
        assert!(started.installs, "nothing is installed in it yet");
        assert_eq!(
            found.installs, started.installs,
            "the scan said what the start does"
        );
        let noted = std::fs::read_to_string(started.instance.folder().join("import.json")).unwrap();
        assert!(noted.contains("saves") && noted.contains("options.txt"));
        assert!(
            !noted.contains("servers.dat"),
            "the server list was not ticked"
        );
        let again = start(&installers, &instances, &found, &kinds, &offers, no_site).await;
        assert!(matches!(
            again,
            Err(ImportError::Install(InstallError::ImportWaiting))
        ));
    }

    #[tokio::test]
    async fn starting_on_a_pack_whose_site_is_not_known_makes_no_instance() {
        let root = Scratch::new("start-pack-refused");
        let game = root.join("other").join("Pack");
        world(&game, "Main");
        let (installers, instances) = launcher_in(&root.join("launcher"));
        let before = instances.list().await.unwrap().len();
        let linked = found(&game, None, true);

        let refused = start(
            &installers,
            &instances,
            &linked,
            &[Kind::Worlds],
            &[],
            no_site,
        )
        .await;

        assert!(matches!(
            refused,
            Err(ImportError::Install(InstallError::ContentNotFound(
                ProjectSource::Curseforge
            )))
        ));
        assert_eq!(instances.list().await.unwrap().len(), before);
    }
}
