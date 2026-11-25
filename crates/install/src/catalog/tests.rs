use std::path::PathBuf;

use launcher_core::config::Channel;
use launcher_testing::Scratch;
use serde_json::json;

use super::*;
use crate::{
    cache::ProjectCache,
    history::{DownloadAction, DownloadKind},
    installer::{tests::*, Step},
    instance::Instances,
    loader::LoaderKind,
    manage::tests::FakeContent,
    minecraft::tests::{publish_versions, version, ASSETS},
    mrpack,
    pack::tests::MODS,
    testing::Site,
    versions::PackAction,
};

struct PackSearch {
    installers: Installers,
    site: Site,
    root: Scratch,
    picked: PathBuf,
    pack: Vec<u8>,
    modrinth: Modrinth,
}

async fn packs_to_search(test: &str) -> PackSearch {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers(test).await;
    publish_versions(
        &site,
        &[
            version(&site, "1.21.1", ASSETS),
            version(&site, "1.19", &[]),
        ],
    );
    let picked = root.join("picked");
    let pack = mrpack::tests::write_pack_file(&site, &picked, "1.0.0");
    site.page("/files/fo.mrpack", &pack);
    let fitting = pack_version_on_modrinth(&site, "packVers", "neoforge", "1.21.1", &pack);
    let old = pack_version_on_modrinth(&site, "oldVers0", "quilt", "1.18.2", &pack);
    let fabric = pack_version_on_modrinth(&site, "fabVers0", "fabric", "1.19", &pack);
    site.page("/search", PACK_SEARCH_ON_MODRINTH.as_bytes());
    site.page("/project/1KVo5zza", PACK_PROJECT_ON_MODRINTH.as_bytes());
    site.page(
        "/project/1KVo5zza/version",
        serde_json::to_vec(&json!([fitting, old, fabric])).unwrap(),
    );
    site.page("/version/packVers", serde_json::to_vec(&fitting).unwrap());
    site.page("/version/oldVers0", serde_json::to_vec(&old).unwrap());
    let modrinth = Modrinth::at(&site.url("")).unwrap();
    PackSearch {
        installers,
        site,
        root,
        picked,
        pack,
        modrinth,
    }
}

#[tokio::test]
async fn packs_are_searched_and_counted_within_the_fit() {
    let PackSearch {
        installers,
        site,
        root: _root,
        modrinth,
        ..
    } = packs_to_search("installer-pack-search").await;

    let found = installers
        .catalog()
        .search_packs(
            &modrinth,
            "fab",
            ContentFilters::default(),
            ContentPage::default(),
        )
        .await
        .unwrap();

    assert_eq!(found.projects.len(), 1, "the mod is not a pack");
    assert_eq!(found.projects[0].hit.project.id, "1KVo5zza");
    assert_eq!(found.projects[0].hit.project.kind, ContentKind::Modpack);
    assert_eq!(found.projects[0].instance, None);
    assert_eq!(found.pagination.total, 2);
    assert_eq!(
        found.sort,
        launcher_api::ContentSort::Relevance,
        "the order of a search with a text and without a pick"
    );
    let searches = || {
        site.targets()
            .iter()
            .filter(|page| page.starts_with("/search?"))
            .count()
    };
    assert_eq!(searches(), 1);
    assert_eq!(
        installers
            .catalog()
            .count_packs(&modrinth, "", ContentFilters::default())
            .await
            .unwrap(),
        2
    );
    assert_eq!(searches(), 2);
}

#[tokio::test]
async fn the_details_of_a_pack_are_read_and_a_project_that_is_no_pack_is_not_found() {
    let PackSearch {
        installers,
        site,
        root: _root,
        modrinth,
        ..
    } = packs_to_search("installer-pack-details").await;

    let details = installers
        .catalog()
        .pack_details(&modrinth, "1KVo5zza")
        .await
        .unwrap();
    assert_eq!(details.project.kind, ContentKind::Modpack);
    assert_eq!(details.project.name.trim(), "FO on Modrinth");
    site.page(
        "/project/AANobbMI",
        PACK_PROJECT_ON_MODRINTH
            .replace("1KVo5zza", "AANobbMI")
            .replace("\"modpack\"", "\"mod\"")
            .as_bytes(),
    );
    assert!(matches!(
        installers
            .catalog()
            .pack_details(&modrinth, "AANobbMI")
            .await,
        Err(InstallError::ContentNotFound(ProjectSource::Modrinth))
    ));
}

#[tokio::test]
async fn the_versions_of_a_pack_say_which_of_them_fit() {
    let PackSearch {
        installers,
        site: _site,
        root: _root,
        modrinth,
        ..
    } = packs_to_search("installer-pack-versions").await;

    let versions = installers
        .catalog()
        .pack_versions(&modrinth, "1KVo5zza", ContentPage::default())
        .await
        .unwrap();
    assert_eq!(versions.files.len(), 3);
    assert_eq!(versions.files[0].file.id, "packVers");
    assert!(versions.files[0].fits);
    assert_eq!(versions.files[1].file.id, "oldVers0");
    assert!(!versions.files[1].fits, "Quilt on 1.18.2 is not installed");
    assert!(versions.files[2].fits);
    assert_eq!(versions.held, None);
    assert_eq!(
        versions.newest.as_deref(),
        Some("packVers"),
        "Install means the newest version this launcher installs"
    );
    let second = ContentPage { page: 1, limit: 1 };
    let later = installers
        .catalog()
        .pack_versions(&modrinth, "1KVo5zza", second)
        .await
        .unwrap();
    assert_eq!(later.files[0].file.id, "oldVers0");
    assert_eq!(later.newest, None, "only the first page names it");
}

#[tokio::test]
async fn the_newest_version_of_a_pack_is_picked_for_a_loader_and_a_game() {
    let PackSearch {
        installers,
        site: _site,
        root: _root,
        modrinth,
        ..
    } = packs_to_search("installer-pack-newest").await;

    let newest = |loader, version: Option<&str>| {
        installers
            .catalog()
            .pack_newest(&modrinth, "1KVo5zza", loader, version.map(str::to_owned))
    };
    assert_eq!(newest(None, None).await.unwrap().id, "packVers");
    assert_eq!(
        newest(Some(ContentLoader::Fabric), None).await.unwrap().id,
        "fabVers0"
    );
    assert_eq!(newest(None, Some("1.19")).await.unwrap().id, "fabVers0");
    assert!(matches!(
        newest(Some(ContentLoader::Fabric), Some("1.21.1")).await,
        Err(InstallError::PackUnfit)
    ));
    assert!(matches!(
        newest(Some(ContentLoader::Quilt), None).await,
        Err(InstallError::PackUnfit)
    ));
}

#[tokio::test]
async fn a_version_becomes_an_instance_from_its_downloaded_file() {
    let PackSearch {
        installers,
        site,
        root,
        pack,
        modrinth,
        ..
    } = packs_to_search("installer-add-pack").await;

    assert!(matches!(
        installers
            .catalog()
            .add_pack_version(&modrinth, "oldVers0")
            .await,
        Err(InstallError::PackUnfit)
    ));
    let before = site.targets().len();
    let added = installers
        .catalog()
        .add_pack_version(&modrinth, "packVers")
        .await
        .unwrap();

    assert_eq!(
        added.name, "Fabulously Optimized",
        "named as the listing names the project"
    );
    assert_eq!(
        added.origin,
        Origin::Modrinth {
            project_id: Some("1KVo5zza".into()),
            version_id: Some("packVers".into()),
        }
    );
    assert_eq!(
        added.project.as_ref().map(|project| project.url.as_str()),
        Some("https://modrinth.com/modpack/fabulously-optimized")
    );
    assert_eq!(
        std::fs::read(added.folder().join("pack.mrpack")).unwrap(),
        pack
    );
    assert!(
        !root.join("cache/packs").exists(),
        "the pack file is downloaded straight into the instance"
    );
    let asked: Vec<String> = site.targets().split_off(before);
    assert!(
        asked.iter().any(|page| page == "/files/fo.mrpack"),
        "{asked:?}"
    );
    assert!(
        !asked.iter().any(|page| page.starts_with("/version_file/")),
        "the version is known, the file's hash is not looked up: {asked:?}"
    );
}

#[tokio::test]
async fn a_pack_that_became_an_instance_is_marked_in_the_search_and_its_version_as_held() {
    let PackSearch {
        installers,
        site: _site,
        root: _root,
        modrinth,
        ..
    } = packs_to_search("installer-add-pack-marked").await;
    let added = installers
        .catalog()
        .add_pack_version(&modrinth, "packVers")
        .await
        .unwrap();

    let found = installers
        .catalog()
        .search_packs(
            &modrinth,
            "fab",
            ContentFilters::default(),
            ContentPage::default(),
        )
        .await
        .unwrap();
    assert_eq!(found.projects[0].instance, Some(added.id.clone()));
    let versions = installers
        .catalog()
        .pack_versions(&modrinth, "1KVo5zza", ContentPage::default())
        .await
        .unwrap();
    assert_eq!(versions.held.as_deref(), Some("packVers"));
    assert_eq!(
        versions.newest.as_deref(),
        Some("packVers"),
        "nothing newer than the held version is offered"
    );
}

#[tokio::test]
async fn a_version_an_instance_holds_becomes_a_second_instance_and_the_first_keeps_its_files() {
    let PackSearch {
        installers,
        site: _site,
        root,
        modrinth,
        ..
    } = packs_to_search("installer-add-pack-twice").await;
    let first = installers
        .catalog()
        .add_pack_version(&modrinth, "packVers")
        .await
        .unwrap();
    std::fs::write(first.folder().join("options.txt"), "fov:1.0").unwrap();
    let before = files_in(first.folder());

    let second = installers
        .catalog()
        .add_pack_version(&modrinth, "packVers")
        .await
        .unwrap();

    assert_ne!(second.id, first.id);
    assert_eq!(second.origin, first.origin);
    assert_eq!(first.folder(), root.join("instances/Fabulously Optimized"));
    assert_eq!(
        second.folder(),
        root.join("instances/Fabulously Optimized (2)")
    );
    assert_eq!(
        files_in(first.folder()),
        before,
        "the instance that was there is left as it was"
    );
}

#[tokio::test]
async fn a_pack_file_is_previewed_before_it_becomes_an_instance() {
    let PackSearch {
        installers,
        site: _site,
        root: _root,
        picked,
        ..
    } = packs_to_search("installer-pack-preview").await;

    let preview = installers
        .catalog()
        .peek_pack_file(&picked.join("pack.mrpack"))
        .await
        .unwrap();
    assert_eq!(
        preview,
        PackFilePreview {
            site: ProjectSource::Modrinth,
            name: "Fabulously Optimized".into(),
            version: "1.0.0".into(),
            game: ReleaseGame {
                minecraft_version: "1.21.1".into(),
                loader: Some(LoaderKind::NeoForge),
                loader_version: Some("21.1.249".into()),
            },
            files: mrpack::tests::FILES.len(),
        }
    );
    let text = picked.join("notes.txt");
    std::fs::write(&text, b"not a pack").unwrap();
    assert!(matches!(
        installers.catalog().peek_pack_file(&text).await,
        Err(InstallError::NotAPack)
    ));
}

const PACK_VERSION_ON_MODRINTH: &str = r#"{"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"packVers","project_id":"1KVo5zza","name":"FO 1.0.0","version_number":"1.0.0","changelog":null,"date_published":null,"downloads":1,"version_type":"release","files":[],"dependencies":[]}"#;

#[tokio::test]
async fn pack_file_is_imported_as_an_instance_named_by_modrinth_or_by_its_index() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-import").await;
    let picked = root.join("picked");
    let known = mrpack::tests::write_pack_file(&site, &picked, "1.0.0");
    let known_path = picked.join("pack.mrpack");
    let sha1 = Sha1::of(&known).to_string();
    site.page(
        &format!("/version_file/{sha1}?algorithm=sha1"),
        PACK_VERSION_ON_MODRINTH.as_bytes(),
    );
    site.page("/project/1KVo5zza", PACK_PROJECT_ON_MODRINTH.as_bytes());
    let modrinth = Modrinth::at(&site.url("")).unwrap();

    let imported = installers
        .catalog()
        .import_pack_file(&known_path, &modrinth, &no_site())
        .await
        .unwrap();

    assert_eq!(imported.name, "FO on Modrinth");
    assert_eq!(
        imported.origin,
        Origin::Modrinth {
            project_id: Some("1KVo5zza".into()),
            version_id: Some("packVers".into()),
        }
    );
    assert_eq!(
        imported.project,
        Some(InstanceProject {
            name: "FO on Modrinth".into(),
            summary: Some("Fast".into()),
            icon_url: Some("https://cdn.modrinth.com/data/1KVo5zza/icon.png".into()),
            url: "https://modrinth.com/modpack/fabulously-optimized".into(),
        })
    );
    assert_eq!(imported.folder(), root.join("instances/FO on Modrinth"));
    assert_eq!(
        std::fs::read(imported.folder().join("pack.mrpack")).unwrap(),
        known
    );
    assert!(known_path.is_file(), "the picked file is left where it was");
    let installer = installers.of(&imported);
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        pack_file_state(PackAction::Install, None, Some("1.0.0"))
    );

    let own = mrpack::tests::pack_file(
        &mrpack::tests::index_json("0.1", mrpack::tests::dependencies("1.21.1", None), vec![]),
        &[],
    );
    let own_path = picked.join("own.mrpack");
    std::fs::write(&own_path, own).unwrap();
    let unknown = installers
        .catalog()
        .import_pack_file(&own_path, &modrinth, &no_site())
        .await
        .unwrap();
    assert_eq!(unknown.name, "Fabulously Optimized");
    assert_eq!(
        unknown.origin,
        Origin::Modrinth {
            project_id: None,
            version_id: None,
        }
    );
    assert_eq!(unknown.project, None);
    assert_eq!(
        unknown.folder(),
        root.join("instances/Fabulously Optimized")
    );

    let folders = || std::fs::read_dir(root.join("instances")).unwrap().count();
    assert_eq!(folders(), 2);
    let text = picked.join("notes.txt");
    std::fs::write(&text, b"not a pack").unwrap();
    assert!(matches!(
        installers
            .catalog()
            .import_pack_file(&text, &modrinth, &no_site())
            .await,
        Err(InstallError::NotAPack)
    ));
    let unsafe_loader = mrpack::tests::pack_file(
        &mrpack::tests::index_json(
            "1",
            mrpack::tests::dependencies("1.21.1", Some(("quilt-loader", "../0.29.2"))),
            vec![],
        ),
        &[],
    );
    let unsafe_path = picked.join("unsafe.mrpack");
    std::fs::write(&unsafe_path, unsafe_loader).unwrap();
    assert!(matches!(
        installers
            .catalog().import_pack_file(&unsafe_path, &modrinth, &no_site())
            .await,
        Err(InstallError::UnsupportedLoader(id)) if id == "quilt-../0.29.2"
    ));
    let unreachable = Modrinth::at("http://127.0.0.1:1").unwrap();
    assert!(matches!(
        installers
            .catalog()
            .import_pack_file(&known_path, &unreachable, &no_site())
            .await,
        Err(InstallError::ContentSite(_))
    ));
    assert_eq!(folders(), 2, "a refused import makes no instance");
}

#[tokio::test]
async fn curseforge_pack_zip_is_imported_as_an_instance_named_by_curseforge_or_by_its_manifest() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-cf-import").await;
    let picked = root.join("picked");
    let zip = write_pack_zip(&picked, "1.3.3", &MODS);
    let zip_path = picked.join("pack.zip");
    let modrinth = Modrinth::at(&site.url("")).unwrap();
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("995001", "cr-pack", ContentKind::Modpack)
        .file(
            &site,
            "995001",
            "9010443",
            "cr-pack-1.3.3.zip",
            Some(&zip),
            &[],
        );

    let preview = installers
        .catalog()
        .peek_pack_file(&zip_path)
        .await
        .unwrap();
    assert_eq!(
        preview,
        PackFilePreview {
            site: ProjectSource::Curseforge,
            name: "Createrington".into(),
            version: "1.3.3".into(),
            game: ReleaseGame {
                minecraft_version: "1.21.1".into(),
                loader: Some(LoaderKind::NeoForge),
                loader_version: Some("21.1.249".into()),
            },
            files: MODS.len(),
        }
    );

    let imported = installers
        .catalog()
        .import_pack_file(&zip_path, &modrinth, &curseforge)
        .await
        .unwrap();

    assert_eq!(imported.name, "Project cr-pack");
    assert_eq!(
        imported.origin,
        Origin::Curseforge {
            project_id: Some("995001".into()),
            file_id: Some("9010443".into()),
        }
    );
    assert_eq!(
        imported
            .project
            .as_ref()
            .map(|project| project.url.as_str()),
        Some("https://site.example/cr-pack")
    );
    assert_eq!(
        std::fs::read(imported.folder().join("pack.zip")).unwrap(),
        zip
    );
    assert!(zip_path.is_file(), "the picked file is left where it was");
    assert_eq!(
        curseforge.asked(),
        ["identify 1"],
        "the zip is told apart by its hashes alone"
    );

    let unknown = installers
        .catalog()
        .import_pack_file(&zip_path, &modrinth, &no_site())
        .await
        .unwrap();
    assert_eq!(unknown.name, "Createrington");
    assert_eq!(
        unknown.origin,
        Origin::Curseforge {
            project_id: None,
            file_id: None,
        }
    );
    assert_eq!(unknown.project, None);
    let folders = || std::fs::read_dir(root.join("instances")).unwrap().count();
    assert_eq!(folders(), 2);

    let down = FakeContent::new(ProjectSource::Curseforge).down();
    assert!(matches!(
        installers
            .catalog()
            .import_pack_file(&zip_path, &modrinth, &down)
            .await,
        Err(InstallError::ContentSite(_))
    ));
    assert_eq!(folders(), 2, "a refused import makes no instance");
}

#[tokio::test]
async fn curseforge_pack_version_is_added_from_its_zip_or_refused_when_its_author_blocks_it() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-cf-add").await;
    publish_versions(
        &site,
        &[
            version(&site, "1.21.1", ASSETS),
            version(&site, "1.19", &[]),
        ],
    );
    let zip = write_pack_zip(&root.join("published"), "1.3.3", &MODS);
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("995001", "cr-pack", ContentKind::Modpack)
        .file(
            &site,
            "995001",
            "9010443",
            "cr-pack-1.3.3.zip",
            Some(&zip),
            &[],
        )
        .file(&site, "995001", "9010444", "cr-pack-1.3.4.zip", None, &[]);

    let added = installers
        .catalog()
        .add_pack_version(&curseforge, "9010443")
        .await
        .unwrap();

    assert_eq!(added.name, "Project cr-pack");
    assert_eq!(
        added.origin,
        Origin::Curseforge {
            project_id: Some("995001".into()),
            file_id: Some("9010443".into()),
        }
    );
    assert_eq!(std::fs::read(added.folder().join("pack.zip")).unwrap(), zip);
    assert!(!added.folder().join("pack.adding").exists());
    assert_eq!(
        installers
            .of(&added)
            .versions()
            .installed_state()
            .await
            .unwrap()
            .latest,
        Some("1.3.3".into())
    );

    let blocked = installers
        .catalog()
        .add_pack_version(&curseforge, "9010444")
        .await;
    assert!(
        matches!(&blocked, Err(InstallError::ContentManual { name, .. }) if name == "cr-pack-1.3.4.zip"),
        "{blocked:?}"
    );
    assert_eq!(
        std::fs::read_dir(root.join("instances")).unwrap().count(),
        1,
        "a zip the launcher cannot download makes no instance"
    );
}

#[tokio::test]
async fn pack_file_of_an_added_version_is_a_run_of_the_new_instance_and_can_be_cancelled() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-add-pack-run").await;
    publish_versions(
        &site,
        &[
            version(&site, "1.21.1", ASSETS),
            version(&site, "1.19", &[]),
        ],
    );
    let picked = root.join("picked");
    let pack = mrpack::tests::write_pack_file(&site, &picked, "1.0.0");
    site.page("/files/fo.mrpack", &pack);
    let fitting = pack_version_on_modrinth(&site, "packVers", "neoforge", "1.21.1", &pack);
    site.page("/search", PACK_SEARCH_ON_MODRINTH.as_bytes());
    site.page("/project/1KVo5zza", PACK_PROJECT_ON_MODRINTH.as_bytes());
    site.page("/version/packVers", serde_json::to_vec(&fitting).unwrap());
    let modrinth = Modrinth::at(&site.url("")).unwrap();
    installers
        .catalog()
        .search_packs(
            &modrinth,
            "fab",
            ContentFilters::default(),
            ContentPage::default(),
        )
        .await
        .unwrap();
    let folders = || {
        std::fs::read_dir(root.join("instances"))
            .map(|entries| entries.count())
            .unwrap_or(0)
    };
    let history = || async { installers.history().entries().await.unwrap().len() };

    let before = folders();
    site.hold("/files/fo.mrpack");
    let mut added = Box::pin(installers.catalog().add_pack_version(&modrinth, "packVers"));
    until_during(added.as_mut(), || {
        installers
            .running()
            .first()
            .is_some_and(|run| run.status.progress.total > 0)
    })
    .await;
    let seen = installers.running().remove(0);
    assert!(installers.cancel(&seen.instance));
    site.release("/files/fo.mrpack");
    let result = added.await;

    assert!(matches!(result, Err(InstallError::Cancelled)), "{result:?}");
    assert_eq!(seen.item.kind, DownloadKind::Modpack);
    assert_eq!(seen.item.action, DownloadAction::Install);
    assert_eq!(seen.item.name, "Fabulously Optimized");
    assert_eq!(seen.item.file, "fo.mrpack");
    assert_eq!(seen.more, 0);
    assert_eq!(seen.status.step, Some(Step::Pack));
    assert!(seen.status.cancellable);
    assert_eq!(seen.status.progress.total, pack.len() as u64);
    assert_eq!(folders(), before, "a cancelled add leaves no instance");
    assert!(installers.running().is_empty());
    assert!(!root.join("cache/packs").exists());
    assert_eq!(history().await, 0, "the pack file run is not recorded");

    site.hold("/files/fo.mrpack");
    tokio::select! {
        biased;
        () = until("an install under way", || !installers.running().is_empty()) => {}
        _ = installers.catalog().add_pack_version(&modrinth, "packVers") => {
            panic!("the add must still be under way")
        }
    }
    site.release("/files/fo.mrpack");
    assert_eq!(folders(), before + 1, "the abandoned add left its folder");
    let left = std::fs::read_dir(root.join("instances"))
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|folder| folder.join("pack.adding").is_file())
        .expect("the abandoned instance is marked");
    let fresh = Installers::with(fresh_shared(
        &root,
        Instances::new(&root, Channel::Dev),
        ProjectCache::in_memory().unwrap(),
    ));
    assert!(
        !left.exists(),
        "the next start removes the abandoned instance"
    );
    assert_eq!(folders(), before);
    assert!(fresh
        .shared
        .instances
        .list()
        .await
        .unwrap()
        .iter()
        .all(|instance| !matches!(instance.origin, Origin::Modrinth { .. })));

    let not_a_pack = b"not a pack";
    site.page("/files/fo.mrpack", not_a_pack);
    let wrong = pack_version_on_modrinth(&site, "notPack0", "neoforge", "1.21.1", not_a_pack);
    site.page("/version/notPack0", serde_json::to_vec(&wrong).unwrap());
    let result = installers
        .catalog()
        .add_pack_version(&modrinth, "notPack0")
        .await;

    assert!(matches!(result, Err(InstallError::NotAPack)), "{result:?}");
    assert_eq!(
        folders(),
        before,
        "a file that is no pack leaves no instance"
    );
    assert_eq!(history().await, 0);

    site.page("/files/fo.mrpack", &pack);
    let added = installers
        .catalog()
        .add_pack_version(&modrinth, "packVers")
        .await
        .unwrap();

    assert_eq!(folders(), before + 1);
    assert_eq!(
        std::fs::read(added.folder().join("pack.mrpack")).unwrap(),
        pack
    );
    assert!(installers.running().is_empty());
    assert!(!added.folder().join("pack.adding").exists());
    assert_eq!(history().await, 0);
}

#[tokio::test]
async fn an_add_that_fails_is_gone_by_the_time_its_run_ends() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-add-pack-order").await;
    publish_versions(
        &site,
        &[
            version(&site, "1.21.1", ASSETS),
            version(&site, "1.19", &[]),
        ],
    );
    let not_a_pack = b"not a pack";
    site.page("/files/fo.mrpack", not_a_pack);
    let wrong = pack_version_on_modrinth(&site, "notPack0", "neoforge", "1.21.1", not_a_pack);
    site.page("/project/1KVo5zza", PACK_PROJECT_ON_MODRINTH.as_bytes());
    site.page("/version/notPack0", serde_json::to_vec(&wrong).unwrap());
    site.page("/search", PACK_SEARCH_ON_MODRINTH.as_bytes());
    let modrinth = Modrinth::at(&site.url("")).unwrap();
    installers
        .catalog()
        .search_packs(
            &modrinth,
            "fab",
            ContentFilters::default(),
            ContentPage::default(),
        )
        .await
        .unwrap();
    let folders = || {
        std::fs::read_dir(root.join("instances"))
            .map(|entries| entries.count())
            .unwrap_or(0)
    };
    let before = folders();

    let done = std::cell::Cell::new(false);
    let run_ended = async {
        let mut ran = false;
        loop {
            installers.shared.changes.notified().await;
            let running = !installers.running().is_empty();
            if (ran && !running) || done.get() {
                return (ran, folders());
            }
            ran |= running;
        }
    };
    let add = async {
        let added = installers
            .catalog()
            .add_pack_version(&modrinth, "notPack0")
            .await;
        done.set(true);
        installers.shared.changes.notify_one();
        added
    };
    let (result, (ran, left_then)) = tokio::join!(add, run_ended);

    assert!(matches!(result, Err(InstallError::NotAPack)), "{result:?}");
    assert!(ran, "the download of the pack file was a run");
    assert_eq!(
        left_then, before,
        "the instance is still there when its run ends"
    );
    assert_eq!(folders(), before);
    assert!(installers.installers().is_empty());
}
