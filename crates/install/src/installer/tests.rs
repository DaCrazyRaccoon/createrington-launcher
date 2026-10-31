use std::{
    collections::HashMap,
    fmt::Debug,
    future::Future,
    path::PathBuf,
    pin::Pin,
    sync::{atomic::AtomicUsize, Arc},
    time::Duration,
};

use launcher_api::{
    ContentFilters, ContentKind, ContentLoader, ContentPage, ErrorCode, PackFile, PackFileSource,
    PackFolder, Project, ProjectSource,
};
use launcher_content::{ContentSource, Modrinth};
use launcher_core::config::Channel;
use serde_json::json;

use super::*;
use crate::{
    cache::ProjectCache,
    catalog::PackFilePreview,
    content::{self, AddedFile, AddedSource, ContentOrigin},
    download::Downloader,
    error::{manual_names, InstallFailureKind},
    fabric,
    forge::tests::{forge_parts, publish, publish_forge_installer, FORGE_VERSION, VERSION},
    hash::Sha1,
    history::{DownloadAction, DownloadHistory, DownloadKind, DownloadStatus},
    installers::{Installers, PackSites, Shared, LATEST_FRESH_FOR},
    instance::{
        tests::{another_instance, first_instance},
        InstanceProject, Instances,
    },
    java::{
        self,
        tests::{publish_runtime, COMPONENT},
    },
    latest::Latest,
    layout::Layout,
    loader::{Loader, LoaderKind, LoaderSources, LoaderVersion},
    lock::SharedLock,
    manage::tests::FakeContent,
    marker,
    minecraft::{
        self,
        tests::{publish_versions, version, ASSETS},
    },
    mojang::Mojang,
    mrpack,
    pack::{
        tests::{
            listed_with, publish_pack, released_as, set_aside, FakeSource, Listed, MODS,
            MODS_BYTES, OVERRIDES, OVERRIDES_BYTES,
        },
        InstallOutcome,
    },
    runtime::LOADER_WORK_BYTES,
    testing::{archive_of, scratch_dir, Site},
    versions::{PackAction, PackState, ReleaseGame},
};

const JAVA_BYTES: u64 = 5;
const CLIENT_BYTES: u64 = 58;

/// Sites nobody answers at: a Modrinth on a closed port, and no CurseForge key.
pub(crate) fn test_sites() -> PackSites {
    PackSites {
        modrinth: Arc::new(Modrinth::at("http://127.0.0.1:9/").unwrap()),
        curseforge_key: None,
    }
}

pub(crate) async fn installers(test: &str) -> (Installers, Site, PathBuf, u64) {
    installers_remembering(test, Duration::ZERO).await
}

/// `installers`, remembering the newest release of a pack for `fresh_for` as the launcher does.
async fn installers_remembering(
    test: &str,
    fresh_for: Duration,
) -> (Installers, Site, PathBuf, u64) {
    let root = scratch_dir(test);
    let site = Site::open().await;
    let mojang = publish_runtime(&site, &[("bin/javaw.exe", b"javaw")]);
    publish_versions(&site, &[version(&site, "1.21.1", ASSETS)]);
    let maven = publish(&site, VERSION, "1.21.1", json!([]));
    let loaders = LoaderSources {
        urls: HashMap::from([
            (LoaderKind::Forge, maven.url.clone()),
            (LoaderKind::NeoForge, maven.url),
            (LoaderKind::Fabric, site.url("/meta")),
            (LoaderKind::Quilt, site.url("/quilt-meta")),
        ]),
    };
    let sites = PackSites {
        modrinth: Arc::new(Modrinth::at(&site.url("")).unwrap()),
        curseforge_key: None,
    };
    let installers = Installers::with(Shared {
        layout: Layout::new(&root),
        instances: Instances::new(&root, Channel::Dev),
        downloader: Downloader::for_tests(),
        mojang,
        loaders,
        cache: ProjectCache::in_memory().unwrap(),
        history: DownloadHistory::in_memory().unwrap(),
        holding: AtomicUsize::new(0),
        latest: Latest::new(fresh_for),
        sites,
    });
    (installers, site, root, maven.size + maven.installer)
}

/// What the installers of a later run of the launcher share: the same root and `instances`, `cache` as given, nothing remembered in memory, and Mojang and the loaders at their real addresses.
fn fresh_shared(root: &Path, instances: Instances, cache: ProjectCache) -> Shared {
    Shared {
        layout: Layout::new(root),
        instances,
        downloader: Downloader::for_tests(),
        mojang: Mojang::default(),
        loaders: LoaderSources::default(),
        cache,
        history: DownloadHistory::in_memory().unwrap(),
        holding: AtomicUsize::new(0),
        latest: Latest::new(LATEST_FRESH_FOR),
        sites: test_sites(),
    }
}

/// The slugs the fake app was asked about a release of, in order.
fn asked_latest(source: &FakeSource) -> Vec<String> {
    source.slugs.lock().unwrap().clone()
}

pub(crate) async fn installer(test: &str) -> (Installer, Site, PathBuf, u64) {
    let (installers, site, root, loader_bytes) = installers(test).await;
    let instance = first_instance(&root).await;
    (installers.new_for(&instance), site, root, loader_bytes)
}

/// The installer of an instance without a pack, made for Minecraft `minecraft` with `loader` as a pack manifest names it.
pub(crate) async fn custom_installer(
    test: &str,
    minecraft: &str,
    loader: Option<&str>,
) -> (Installer, Site, PathBuf, u64) {
    let (installers, site, root, loader_bytes) = installers(test).await;
    let instance = Instances::new(&root, Channel::Dev)
        .create_custom("Custom", minecraft, loader)
        .await
        .unwrap();
    (installers.new_for(&instance), site, root, loader_bytes)
}

fn custom_state(action: PackAction, loader: Option<&str>) -> PackState {
    PackState {
        action,
        installed: None,
        latest: None,
        kept: false,
        behind: false,
        game: Some(ReleaseGame::of("1.21.1", loader)),
    }
}

async fn until(condition: impl Fn() -> bool) {
    let waiting = async {
        while !condition() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(30), waiting)
        .await
        .expect("the condition must come true");
}

async fn until_during<F: Future<Output: Debug>>(run: Pin<&mut F>, condition: impl Fn() -> bool) {
    tokio::select! {
        biased;
        () = until(condition) => {}
        result = run => panic!("the run must still go on: {result:?}"),
    }
}

fn game(minecraft: &str, loader: Option<&Loader>) -> GameVersion {
    GameVersion {
        minecraft: minecraft.to_owned(),
        loader: loader.cloned(),
    }
}

fn idle(done: u64, total: u64) -> InstallStatus {
    InstallStatus {
        running: false,
        step: None,
        waiting: None,
        cancellable: false,
        progress: ProgressSnapshot {
            done,
            total,
            ..ProgressSnapshot::default()
        },
    }
}

fn without_files(mut status: InstallStatus) -> InstallStatus {
    status.progress.files_done = 0;
    status.progress.files_total = 0;
    status
}

#[tokio::test]
async fn install_brings_java_and_the_client_and_then_asks_the_servers_nothing() {
    let (installer, site, root, _) = installer("installer-all").await;
    assert_eq!(installer.status(), idle(0, 0));

    installer
        .modpack()
        .install_game("1.21.1", None, Some(21))
        .await
        .unwrap();

    let shared = root.join("shared");
    let javaw = shared.join("java").join(COMPONENT).join("bin/javaw.exe");
    assert_eq!(std::fs::read(javaw).unwrap(), b"javaw");
    assert!(shared.join("minecraft/1.21.1/client.jar").is_file());
    let all = JAVA_BYTES + CLIENT_BYTES;
    assert_eq!(without_files(installer.status()), idle(all, all));

    let requests = site.requests().len();
    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();
    assert_eq!(site.requests().len(), requests);
    assert_eq!(installer.status(), idle(0, 0));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn check_counts_every_file_of_the_parts_it_hashes() {
    let (installer, _site, root, _) = installer("installer-check-files").await;
    installer
        .modpack()
        .install_game("1.21.1", None, Some(21))
        .await
        .unwrap();
    let shared = root.join("shared");
    let java = java::recorded(&shared, COMPONENT).await.unwrap().unwrap();
    let client = minecraft::recorded(&shared, "1.21.1")
        .await
        .unwrap()
        .unwrap();
    let every_file = (java.files.len() + client.files.len()) as u64;
    let progress = Progress::new();

    installer
        .runtime()
        .check(&shared, &game("1.21.1", None), &progress)
        .await
        .unwrap();

    let checked = progress.snapshot();
    let all = java.size() + client.size();
    assert_eq!((checked.done, checked.total), (all, all));
    assert_eq!(
        (checked.files_done, checked.files_total),
        (every_file, every_file)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn only_the_missing_part_is_installed() {
    let (installer, site, root, _) = installer("installer-part").await;
    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();
    let shared = root.join("shared");
    std::fs::remove_file(shared.join("java").join(format!("{COMPONENT}.json"))).unwrap();
    let requests = site.requests().len();

    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();

    assert_eq!(
        without_files(installer.status()),
        idle(JAVA_BYTES, JAVA_BYTES)
    );
    let asked: Vec<_> = site.requests().split_off(requests);
    assert_eq!(asked, ["/all.json", "/runtime/manifest.json"]);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn installed_game_has_a_launch_profile() {
    let (installer, _site, root, _) = installer("installer-profile").await;
    assert!(matches!(
        installer.runtime().profile_of(&game("1.21.1", None)).await,
        Err(InstallError::NotInstalled)
    ));

    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();
    let profile = installer
        .runtime()
        .profile_of(&game("1.21.1", None))
        .await
        .unwrap();

    let shared = root.join("shared");
    assert!(profile
        .java
        .starts_with(shared.join("java").join(COMPONENT)));
    assert_eq!(profile.main_class, "net.minecraft.client.main.Main");
    assert_eq!(profile.jvm_arguments, ["-cp", "${classpath}"]);
    assert_eq!(profile.game_arguments, ["--version", "${version_name}"]);
    assert!(profile.values["classpath"].ends_with("client.jar"));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn damaged_game_is_repaired_by_the_next_install() {
    let (installer, _site, root, _) = installer("installer-damaged").await;
    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();
    let client = root.join("shared/minecraft/1.21.1/client.jar");
    std::fs::remove_file(&client).unwrap();

    assert!(matches!(
        installer.runtime().profile_of(&game("1.21.1", None)).await,
        Err(InstallError::NotInstalled)
    ));
    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();

    assert!(client.is_file());
    assert!(installer
        .runtime()
        .profile_of(&game("1.21.1", None))
        .await
        .is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn version_mojang_does_not_know_is_reported() {
    let (installer, _site, root, _) = installer("installer-unknown").await;

    let result = installer.modpack().install_game("1.99", None, None).await;

    assert!(matches!(result, Err(InstallError::UnknownVersion(id)) if id == "1.99"));
    assert_eq!(installer.status(), idle(0, 0));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn second_install_is_refused_while_one_runs() {
    let (installer, _site, root, _) = installer("installer-twice").await;
    let running = installer.running.claim().unwrap();

    let result = installer.modpack().install_game("1.21.1", None, None).await;

    assert!(matches!(result, Err(InstallError::InProgress)));
    assert!(installer.status().running);
    drop(running);
    assert!(!installer.status().running);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn install_waits_for_another_launcher_and_says_so() {
    let (installer, site, root, _) = installer("installer-wait").await;
    let installer = Arc::new(installer);
    let other = SharedLock::try_claim(&root.join("shared"))
        .unwrap()
        .unwrap();

    let install = tokio::spawn({
        let installer = installer.clone();
        async move { installer.modpack().install_game("1.21.1", None, None).await }
    });
    until(|| installer.status().waiting.is_some()).await;
    assert_eq!(
        installer.status(),
        InstallStatus {
            running: true,
            step: None,
            waiting: Some(Waiting::Launcher),
            cancellable: true,
            progress: ProgressSnapshot::default(),
        }
    );
    assert!(site.requests().is_empty());
    drop(other);

    install.await.unwrap().unwrap();
    let all = JAVA_BYTES + CLIENT_BYTES;
    assert_eq!(without_files(installer.status()), idle(all, all));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn install_that_waits_for_another_modpack_of_this_launcher_says_so() {
    let (installers, site, root, _) = installers("installer-wait-modpack").await;
    let first = installers.of(&first_instance(&root).await);
    let second = installers.of(&another_instance(&root, "Test server").await);
    site.hold("/all.json");

    let one = tokio::spawn({
        let first = first.clone();
        async move { first.modpack().install_game("1.21.1", None, None).await }
    });
    until(|| site.requests().iter().any(|path| path == "/all.json")).await;
    let two = tokio::spawn({
        let second = second.clone();
        async move { second.modpack().install_game("1.21.1", None, None).await }
    });
    until(|| second.status().waiting.is_some()).await;

    assert_eq!(second.status().waiting, Some(Waiting::Modpack));
    assert_eq!(first.status().waiting, None);
    site.release("/all.json");
    one.await.unwrap().unwrap();
    two.await.unwrap().unwrap();
    assert_eq!(second.status().waiting, None);
    assert_eq!(installers.shared.holding.load(Ordering::Acquire), 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_repair_of_any_instance_is_told_while_it_runs() {
    let (installers, _site, root, _) = installers("installer-repairing").await;
    let first = installers.of(&first_instance(&root).await);
    let second = installers.of(&another_instance(&root, "Test server").await);
    assert!(!installers.repairing());

    let running = second.begin(Stop::Possible).unwrap();
    assert!(!installers.repairing());
    second.update(|state| state.repair = true);
    assert!(installers.repairing());
    second.finish(Ok(())).await.unwrap();
    drop(running);

    assert!(!installers.repairing());
    assert!(!first.repairing());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn game_is_refused_while_its_instance_is_removed_and_while_any_instance_is_repaired() {
    let (installers, _site, root, _) = installers("installer-game-allowed").await;
    let ours = first_instance(&root).await;
    let other = another_instance(&root, "Test server").await;
    let (first, second) = (installers.of(&ours), installers.of(&other));
    assert!(installers.game_allowed(&ours).is_ok());

    let removing = first.begin(Stop::TooLate).unwrap();
    first.update_step(Some(Step::Remove));
    assert!(matches!(
        installers.game_allowed(&ours),
        Err(InstallError::InProgress)
    ));
    assert!(installers.game_allowed(&other).is_ok());
    drop(removing);
    assert!(installers.game_allowed(&ours).is_ok());

    let installing = second.begin(Stop::Possible).unwrap();
    assert!(installers.game_allowed(&ours).is_ok());
    second.update(|state| state.repair = true);
    assert!(matches!(
        installers.game_allowed(&ours),
        Err(InstallError::Repairing)
    ));
    second.finish(Ok(())).await.unwrap();
    drop(installing);

    assert!(installers.game_allowed(&ours).is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_repair_that_is_not_allowed_is_asked_about_while_it_counts_as_repairing() {
    let (installers, site, root, _) = installers("installer-repair-refused").await;
    let installer = installers.of(&first_instance(&root).await);
    let source = pack(&site);

    let result = installer
        .modpack()
        .repair_when(&source, || {
            assert!(installers.repairing());
            Err(InstallError::GameRunning)
        })
        .await;

    assert!(matches!(result, Err(InstallError::GameRunning)));
    assert!(!installers.repairing());
    assert!(!installer.status().running);
    assert!(site.requests().is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn cancel_ends_an_install_that_waits_for_another_launcher() {
    let (installer, site, root, _) = installer("installer-cancel-wait").await;
    let other = SharedLock::try_claim(&root.join("shared"))
        .unwrap()
        .unwrap();
    assert!(!installer.cancel());

    let mut install = Box::pin(installer.modpack().install_game("1.21.1", None, None));
    until_during(install.as_mut(), || installer.status().waiting.is_some()).await;
    assert!(installer.status().cancellable);
    assert!(installer.cancel());

    assert!(matches!(install.await, Err(InstallError::Cancelled)));
    assert_eq!(installer.status(), idle(0, 0));
    assert!(site.requests().is_empty());
    assert!(!installer.cancel());

    drop(other);
    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();
    let all = JAVA_BYTES + CLIENT_BYTES;
    assert_eq!(without_files(installer.status()), idle(all, all));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn cancel_is_refused_once_the_installed_release_is_being_replaced() {
    let (installer, _site, root, _) = installer("installer-cancel-late").await;
    {
        let _running = installer.begin(Stop::Possible).unwrap();
        assert!(installer.status().cancellable);
        installer.pass_the_last_stop().unwrap();

        assert!(!installer.status().cancellable);
        assert!(!installer.cancel());
        assert!(installer.status().running);
    }

    let _running = installer.begin(Stop::Possible).unwrap();
    assert!(installer.cancel());
    assert!(installer.cancel());
    assert!(!installer.status().cancellable);
    assert!(matches!(
        installer.pass_the_last_stop(),
        Err(InstallError::Cancelled)
    ));
    let _ = std::fs::remove_dir_all(&root);
}

fn neoforge() -> Loader {
    Loader {
        kind: LoaderKind::NeoForge,
        version: VERSION.into(),
    }
}

const PACK_BYTES: u64 = MODS_BYTES + OVERRIDES_BYTES;

pub(crate) fn pack(site: &Site) -> FakeSource {
    let loader = format!("neoforge-{VERSION}");
    publish_pack(site, "1.21.1", &loader, &MODS, OVERRIDES)
}

/// The pack with these files instead, announced as the release `version`.
pub(crate) fn pack_of(site: &Site, files: &[Listed], version: &str) -> FakeSource {
    let loader = format!("neoforge-{VERSION}");
    let source = publish_pack(site, "1.21.1", &loader, files, OVERRIDES);
    released_as(source, version, 9_010_443 + version.len() as u64)
}

fn asked(source: &FakeSource) -> usize {
    source.asked.load(std::sync::atomic::Ordering::SeqCst)
}

/// A content site that knows nothing, for listings that are not about matching files.
fn no_site() -> FakeContent {
    FakeContent::new(ProjectSource::Modrinth)
}

fn unreachable(source: &FakeSource, unreachable: bool) {
    source
        .unreachable
        .store(unreachable, std::sync::atomic::Ordering::SeqCst);
}

fn instance_file(root: &Path) -> serde_json::Value {
    let file = root.join("instances/dev/instance.json");
    serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
}

#[tokio::test]
async fn the_instance_is_named_after_the_project_the_app_answers() {
    let (installer, site, root, _) = installer("installer-project").await;
    let source = pack(&site);
    assert_eq!(instance_file(&root)["name"], "Createrington");
    assert_eq!(instance_file(&root).get("project"), None);

    installer.versions().pack_state(&source).await.unwrap();

    let described = instance_file(&root);
    assert_eq!(described["name"], "Createrington Pack");
    assert_eq!(described["channel"], "dev");
    assert_eq!(
        described["project"]["iconUrl"],
        "https://media.example/pack.png"
    );
    let listed = crate::instance::Instances::new(&root, launcher_core::config::Channel::Dev)
        .list()
        .await
        .unwrap();
    assert_eq!(listed[0].name, "Createrington Pack");
    assert_eq!(
        listed[0].project.as_ref().unwrap().url,
        "https://www.curseforge.com/minecraft/modpacks/createrington-pack"
    );

    source.pack.lock().unwrap().project = None;
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(instance_file(&root)["name"], "Createrington Pack");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn the_install_that_names_the_instance_is_listed_under_the_new_name_and_picture() {
    let (installer, site, root, _) = installer("installer-project-download").await;
    let source = pack(&site);
    assert_eq!(installer.instance.name, "Createrington");
    assert_eq!(installer.instance.icon_url(), None);

    installer.modpack().install(&source).await.unwrap();

    let entries = installer.shared.history.entries().await.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].item.kind, DownloadKind::Modpack);
    assert_eq!(entries[0].item.name, "Createrington Pack");
    assert_eq!(
        entries[0].item.icon_url.as_deref(),
        Some("https://media.example/pack.png")
    );
    assert_eq!(
        installer.instance.shown_now().await,
        (
            "Createrington Pack".to_owned(),
            Some("https://media.example/pack.png".to_owned())
        )
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_check_and_a_run_that_describe_the_instance_at_once_both_end_well() {
    let (installer, site, root, _) = installer("installer-project-at-once").await;
    let source = pack(&site);

    let (checked, also_checked, installed) = tokio::join!(
        installer.versions().pack_state(&source),
        installer.versions().pack_state(&source),
        installer.modpack().install(&source)
    );

    checked.unwrap();
    also_checked.unwrap();
    installed.unwrap();
    assert_eq!(instance_file(&root)["name"], "Createrington Pack");
    assert!(!root.join("instances/dev/instance.json.part").exists());
    let _ = std::fs::remove_dir_all(&root);
}

/// The instances of `root` with the one a channel gets by itself, whose folder waits for its name.
async fn created_instance(root: &Path) -> (Instances, Instance) {
    let instances = Instances::new(root, Channel::Dev);
    let created = instances.list().await.unwrap().remove(0);
    assert_eq!(created.folder(), root.join("instances/Createrington"));
    (instances, created)
}

#[tokio::test]
async fn the_folder_of_the_created_instance_is_named_after_the_modpack_before_the_install() {
    let (installers, site, root, _) = installers("installer-name-folder").await;
    let source = pack(&site);
    let (instances, created) = created_instance(&root).await;
    let before = installers.of(&created);

    before.versions().pack_state(&source).await.unwrap();

    let named = instances.find(&created.id).await.unwrap();
    let folder = root.join("instances/Createrington Pack");
    assert_eq!(named.folder(), folder);
    assert_eq!(named.name, "Createrington Pack");
    assert!(matches!(
        before.modpack().install(&source).await,
        Err(InstallError::InProgress)
    ));
    assert!(matches!(before.claim(), Err(InstallError::InProgress)));
    assert!(!created.folder().exists());

    let installer = installers.of(&named);
    assert!(!Arc::ptr_eq(&installer, &before));
    installer.modpack().install(&source).await.unwrap();
    installer.versions().pack_state(&source).await.unwrap();

    assert!(folder.join("mods/create.jar").is_file());
    assert_eq!(instances.find(&created.id).await.unwrap(), named);
    assert_eq!(
        std::fs::read_dir(root.join("instances")).unwrap().count(),
        1
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_folder_that_was_installed_into_keeps_its_name() {
    let (installers, site, root, _) = installers("installer-name-installed").await;
    let source = pack(&site);
    let (instances, created) = created_instance(&root).await;
    assert!(created.waits_for_its_name());
    let installer = installers.of(&created);

    installer.modpack().install(&source).await.unwrap();
    installer.versions().pack_state(&source).await.unwrap();

    let installed = instances.find(&created.id).await.unwrap();
    assert_eq!(installed.name, "Createrington Pack");
    assert_eq!(installed.folder(), created.folder());
    assert!(!installed.waits_for_its_name());
    assert!(created.folder().join("mods/create.jar").is_file());
    assert!(Arc::ptr_eq(&installer, &installers.of(&installed)));
    installer.modpack().repair(&source).await.unwrap();

    std::fs::remove_file(created.folder().join("pack.json")).unwrap();
    let started_again = Installers::with(fresh_shared(
        &root,
        instances.clone(),
        ProjectCache::in_memory().unwrap(),
    ));
    let without_record = started_again.of(&installed);
    without_record.versions().pack_state(&source).await.unwrap();

    let still = instances.find(&created.id).await.unwrap();
    assert_eq!(still.folder(), created.folder());
    assert!(created.folder().join("mods/create.jar").is_file());
    assert!(without_record.claim().is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_folder_is_not_named_while_something_works_in_it() {
    let (installers, site, root, _) = installers("installer-name-claimed").await;
    let source = pack(&site);
    let (instances, created) = created_instance(&root).await;
    let installer = installers.of(&created);
    let folder_now = || async {
        instances
            .find(&created.id)
            .await
            .unwrap()
            .folder()
            .to_owned()
    };

    let running = installer.running.claim().unwrap();
    installer.versions().pack_state(&source).await.unwrap();
    assert_eq!(folder_now().await, created.folder());
    drop(running);

    let staging = created.folder().join("pack.new");
    std::fs::create_dir_all(&staging).unwrap();
    installer.versions().pack_state(&source).await.unwrap();
    assert_eq!(folder_now().await, created.folder());
    std::fs::remove_dir(&staging).unwrap();

    installer.versions().pack_state(&source).await.unwrap();
    assert_eq!(
        folder_now().await,
        root.join("instances/Createrington Pack")
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn pack_is_installed_with_what_it_runs_on_and_then_only_the_app_is_asked() {
    let (installer, site, root, loader_bytes) = installer("installer-pack").await;
    let source = pack(&site);
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NotInstalled)
    ));

    installer.modpack().install(&source).await.unwrap();

    let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes + PACK_BYTES + source.pack().zip.size;
    assert_eq!(without_files(installer.status()), idle(all, all));
    let instance = root.join("instances").join("dev");
    assert!(instance.join("mods/create.jar").is_file());
    assert!(instance.join("pack.json").is_file());
    let profile = installer.profile().await.unwrap();
    assert_eq!(
        profile.main_class,
        "cpw.mods.bootstraplauncher.BootstrapLauncher"
    );
    assert_eq!(
        profile.values["version_name"],
        format!("neoforge-{VERSION}")
    );

    let requests = site.requests().len();
    let questions = asked(&source);
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    assert_eq!(asked(&source), questions + 1);
    assert_eq!(installer.status(), idle(0, 0));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn runs_that_download_enter_the_history_and_a_check_that_finds_all_in_place_does_not() {
    let (installer, site, root, _) = installer("installer-history").await;
    let source = pack(&site);
    let zip = source.pack.lock().unwrap().zip.file_name.clone();

    installer.modpack().install(&source).await.unwrap();
    installer.modpack().install(&source).await.unwrap();

    let entries = installer.shared.history.entries().await.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0].item,
        DownloadItem {
            kind: DownloadKind::Modpack,
            action: DownloadAction::Install,
            name: "Createrington Pack".into(),
            file: zip,
            icon_url: Some("https://media.example/pack.png".into()),
        }
    );
    assert_eq!(entries[0].status, DownloadStatus::Completed);

    let loader = format!("neoforge-{VERSION}");
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(41, "added.jar", b"added"),
    ];
    let newer = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);
    let newer = released_as(newer, "1.3.4", 9020000);
    site.remove("/files/41");
    assert!(installer.modpack().install(&newer).await.is_err());
    site.page("/files/41", b"added");
    installer.modpack().install(&newer).await.unwrap();
    installer.modpack().repair(&newer).await.unwrap();

    let entries = installer.shared.history.entries().await.unwrap();
    let listed: Vec<_> = entries
        .iter()
        .map(|entry| (entry.item.action, entry.status, entry.failure))
        .collect();
    assert_eq!(
        listed,
        [
            (DownloadAction::Repair, DownloadStatus::Completed, None),
            (DownloadAction::Update, DownloadStatus::Completed, None),
            (
                DownloadAction::Update,
                DownloadStatus::Failed,
                Some(InstallFailureKind::Download)
            ),
            (DownloadAction::Install, DownloadStatus::Completed, None),
        ]
    );
    assert_eq!(installer.download(), None);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn file_that_is_in_place_stays_completed_when_its_run_fails_and_one_left_out_is_not_listed() {
    let (installer, _site, root, _) = installer("installer-settled").await;
    let item = |name: &str| DownloadItem {
        kind: DownloadKind::Mod,
        action: DownloadAction::Install,
        name: name.to_owned(),
        file: format!("{name}.jar"),
        icon_url: None,
    };

    let (running, _progress) = installer.begin(Stop::Possible).unwrap();
    installer
        .declare(vec![item("sodium"), item("lithium"), item("iris")])
        .await;
    installer.settle("sodium.jar", Settled::Placed);
    installer.settle("lithium.jar", Settled::LeftOut);
    installer.settle("unknown.jar", Settled::Placed);
    let failed: Result<(), InstallError> = Err(InstallError::ContentConflict);
    assert!(installer.finish(failed).await.is_err());
    drop(running);

    let entries = installer.shared.history.entries().await.unwrap();
    let listed: Vec<_> = entries
        .iter()
        .map(|entry| (entry.item.file.as_str(), entry.status, entry.failure))
        .collect();
    assert_eq!(
        listed,
        [
            ("sodium.jar", DownloadStatus::Completed, None),
            (
                "iris.jar",
                DownloadStatus::Failed,
                Some(InstallFailureKind::ContentConflict)
            ),
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn the_pack_zip_downloads_while_preparing_and_the_files_as_the_pack() {
    let (installer, site, root, _) = installer("installer-zip-preparing").await;
    let source = pack(&site);
    let zip = source.pack().zip.size;
    site.hold("/pack/pack.zip");
    site.hold("/files/13");

    let (result, ()) = tokio::join!(installer.modpack().install(&source), async {
        until(|| {
            site.requests()
                .iter()
                .any(|request| request == "/pack/pack.zip")
        })
        .await;
        let preparing = installer.status();
        assert_eq!(preparing.step, Some(Step::Prepare));
        assert_eq!(preparing.progress.total - preparing.progress.done, zip);
        site.release("/pack/pack.zip");
        until(|| site.requests().iter().any(|request| request == "/files/13")).await;
        let downloading = installer.status();
        assert_eq!(downloading.step, Some(Step::Pack));
        assert!(downloading.progress.total > preparing.progress.total);
        site.release("/files/13");
    });

    result.unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn run_is_listed_as_running_from_when_it_says_what_it_downloads_until_it_ends() {
    let (installers, site, root, _) = installers("installer-running").await;
    let source = pack(&site);
    let instance = first_instance(&root).await;
    let installer = installers.of(&instance);
    assert!(installers.running().is_empty());
    site.hold("/files/13");

    let mut install = Box::pin(installer.modpack().install(&source));
    until_during(install.as_mut(), || {
        site.requests().iter().any(|request| request == "/files/13")
    })
    .await;
    let running = installers.running();
    assert_eq!(running.len(), 1);
    assert_eq!(running[0].instance, instance.id);
    assert_eq!(running[0].item.kind, DownloadKind::Modpack);
    assert_eq!(running[0].item.action, DownloadAction::Install);
    assert_eq!(instance.name, "Createrington");
    assert_eq!(running[0].item.name, "Createrington Pack");
    assert_eq!(running[0].more, 0);
    assert!(running[0].status.running);
    assert_eq!(running[0].status.step, Some(Step::Pack));
    assert!(installers.history().entries().await.unwrap().is_empty());
    assert!(installers.cancel(&instance.id));

    assert!(matches!(install.await, Err(InstallError::Cancelled)));
    assert!(installers.running().is_empty());
    let entries = installers.history().entries().await.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].status, DownloadStatus::Cancelled);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn install_that_does_not_fit_on_the_drive_is_refused_before_its_downloads() {
    let (mut installer, site, root, loader_bytes) = installer("installer-disk-full").await;
    let source = pack(&site);
    let instance = root.join("instances/dev");
    let downloaded = |page: &str| site.requests().iter().any(|request| request == page);

    installer.ask_free_space = |_| Ok(250_000_000);
    let refused = installer.modpack().install(&source).await;

    let installer_jar = root.join(format!("shared/neoforge/{VERSION}/install/installer.jar"));
    let installer_bytes = std::fs::metadata(installer_jar).unwrap().len();
    let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes - installer_bytes + PACK_BYTES;
    let expected = all + LOADER_WORK_BYTES + SPARE_BYTES;
    assert!(
        matches!(
            refused,
            Err(InstallError::DiskFull { needed, free: 250_000_000 }) if needed == expected
        ),
        "{refused:?}"
    );
    let fetched = installer_bytes + source.pack().zip.size;
    assert_eq!(without_files(installer.status()), idle(fetched, fetched));
    assert!(!downloaded("/files/11"));
    assert!(!root.join("shared/minecraft/1.21.1/client.jar").exists());
    assert!(!instance.join("pack.new").exists());
    assert!(!instance.join("mods").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn install_goes_on_when_the_free_space_cannot_be_asked() {
    let (mut installer, site, root, loader_bytes) = installer("installer-disk-unknown").await;
    let source = pack(&site);

    installer.ask_free_space = |_| Err(io::ErrorKind::Unsupported.into());
    installer.modpack().install(&source).await.unwrap();

    let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes + PACK_BYTES + source.pack().zip.size;
    assert_eq!(without_files(installer.status()), idle(all, all));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn complete_install_is_ready_on_a_full_drive() {
    let (mut installer, site, root, _) = installer("installer-disk-full-ready").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();

    installer.ask_free_space = |_| Ok(0);
    installer.modpack().install(&source).await.unwrap();

    assert!(installer.profile().await.is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn lost_file_needs_its_own_room_and_the_spare() {
    let (mut installer, site, root, _) = installer("installer-disk-full-mend").await;
    let source = pack(&site);
    let instance = root.join("instances/dev");
    installer.modpack().install(&source).await.unwrap();

    std::fs::remove_file(instance.join("mods/create.jar")).unwrap();
    installer.ask_free_space = |_| Ok(50_000_000);
    let refused = installer.modpack().install(&source).await;
    let expected = 10 + OVERRIDES_BYTES + SPARE_BYTES;
    assert!(
        matches!(
            refused,
            Err(InstallError::DiskFull { needed, free: 50_000_000 }) if needed == expected
        ),
        "{refused:?}"
    );
    assert!(!instance.join("mods/create.jar").exists());

    installer.ask_free_space = |_| Ok(200_000_000);
    installer.modpack().install(&source).await.unwrap();
    assert!(instance.join("mods/create.jar").is_file());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn write_that_fails_on_a_full_drive_is_told_like_an_install_that_does_not_fit() {
    let (mut installer, _site, root, _) = installer("installer-disk-ran-full").await;
    let progress = Progress::new();
    progress.expect(500_000_000);
    progress.advance(200_000_000);
    let failed = |kind: io::ErrorKind| Err::<(), _>(InstallError::Disk(kind.into()));
    let full = || failed(io::ErrorKind::StorageFull);

    installer.ask_free_space = |_| Ok(4_096);
    assert!(matches!(
        installer.told_when_full(full(), &progress).await,
        Err(InstallError::DiskFull {
            needed: 400_000_000,
            free: 4_096
        })
    ));
    let denied = failed(io::ErrorKind::PermissionDenied);
    assert!(matches!(
        installer.told_when_full(denied, &progress).await,
        Err(InstallError::Disk(_))
    ));
    assert!(installer.told_when_full(Ok(()), &progress).await.is_ok());

    installer.ask_free_space = |_| Ok(400_000_000);
    assert!(matches!(
        installer.told_when_full(full(), &progress).await,
        Err(InstallError::Disk(_))
    ));
    installer.ask_free_space = |_| Err(io::ErrorKind::Unsupported.into());
    assert!(matches!(
        installer.told_when_full(full(), &progress).await,
        Err(InstallError::Disk(_))
    ));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn full_drive_is_told_without_an_amount_while_nothing_is_left_to_download() {
    let (mut installer, _site, root, _) = installer("installer-disk-full-unplanned").await;
    installer.ask_free_space = |_| Ok(0);
    let full = || Err::<(), _>(InstallError::Disk(io::ErrorKind::StorageFull.into()));

    let unplanned = Progress::new();
    assert!(matches!(
        installer.told_when_full(full(), &unplanned).await,
        Err(InstallError::Disk(_))
    ));

    let checked = Progress::new();
    checked.expect(300_000_000);
    checked.advance(300_000_000);
    assert!(matches!(
        installer.told_when_full(full(), &checked).await,
        Err(InstallError::Disk(_))
    ));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn cancelled_install_keeps_its_downloads_and_the_next_one_brings_only_the_rest() {
    let (installer, site, root, _) = installer("installer-cancel-download").await;
    let source = pack(&site);
    let instance = root.join("instances/dev");
    let staged = instance.join("pack.new");
    let asked_for = |page: &str| {
        let requests = site.requests();
        requests.iter().filter(|request| *request == page).count()
    };
    site.hold("/files/13");

    let mut install = Box::pin(installer.modpack().install(&source));
    until_during(install.as_mut(), || {
        asked_for("/files/13") == 1
            && staged.join("mods/create.jar").is_file()
            && staged.join("mods/optional.jar.disabled").is_file()
            && staged.join("shaderpacks/shader.zip").is_file()
    })
    .await;
    let status = installer.status();
    assert_eq!(status.step, Some(Step::Pack));
    assert!(status.cancellable);
    assert!(installer.cancel());

    assert!(matches!(install.await, Err(InstallError::Cancelled)));
    assert!(!installer.status().running);
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NotInstalled)
    ));
    assert!(staged.join("mods/create.jar").is_file());
    assert!(!instance.join("mods").exists());

    site.release("/files/13");
    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();

    assert_eq!(site.requests().split_off(requests), ["/files/13"]);
    assert!(instance.join("resourcepacks/faithful.zip").is_file());
    assert!(instance.join("mods/create.jar").is_file());
    assert!(!staged.exists());
    assert!(installer.profile().await.is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

fn written_by_a_newer_launcher(path: &Path) -> Vec<u8> {
    let mut record: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    record["format"] = json!(2);
    let newer = serde_json::to_vec(&record).unwrap();
    std::fs::write(path, &newer).unwrap();
    newer
}

#[tokio::test]
async fn modpack_of_a_newer_launcher_is_neither_started_nor_changed_but_can_be_removed() {
    let (installer, site, root, _) = installer("installer-newer-pack").await;
    let source = two_releases(&site);
    installer
        .modpack()
        .install_release(&source, "1.3.3")
        .await
        .unwrap();
    let instance = root.join("instances/dev");
    let record = written_by_a_newer_launcher(&instance.join("pack.json"));
    let requests = site.requests().len();

    let refused = [
        installer.versions().pack_state(&source).await.map(|_| ()),
        installer.versions().installed_state().await.map(|_| ()),
        installer.profile().await.map(|_| ()),
        installer.modpack().install(&source).await.map(drop),
        installer.modpack().install_newest(&source).await.map(drop),
        installer
            .modpack()
            .install_release(&source, "1.3.4")
            .await
            .map(drop),
        installer.modpack().repair(&source).await.map(drop),
    ];

    for refusal in refused {
        assert!(
            matches!(refusal, Err(InstallError::NewerLauncher)),
            "{refusal:?}"
        );
    }
    assert_eq!(site.requests().len(), requests);
    assert_eq!(std::fs::read(instance.join("pack.json")).unwrap(), record);
    assert!(!instance.join("pack.installing.json").exists());
    assert!(!instance.join("pack.new").exists());
    assert_eq!(installer.status(), idle(0, 0));

    installer.modpack().remove().await.unwrap();
    assert!(!instance.exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn unfinished_install_of_a_newer_launcher_is_left_alone() {
    let (installer, site, root, _) = installer("installer-newer-journal").await;
    let source = pack(&site);
    let instance = root.join("instances/dev");
    std::fs::create_dir_all(&instance).unwrap();
    let journal = br#"{"format":2,"installing":{"release":"1.4.0"}}"#;
    std::fs::write(instance.join("pack.installing.json"), journal).unwrap();
    let requests = site.requests().len();
    let questions = asked(&source);

    let refused = [
        installer.versions().pack_state(&source).await.map(|_| ()),
        installer.versions().installed_state().await.map(|_| ()),
        installer.profile().await.map(|_| ()),
        installer.modpack().install(&source).await.map(drop),
        installer.modpack().repair(&source).await.map(drop),
    ];

    for refusal in refused {
        assert!(
            matches!(refusal, Err(InstallError::NewerLauncher)),
            "{refusal:?}"
        );
    }
    assert_eq!(site.requests().len(), requests);
    assert_eq!(asked(&source), questions);
    assert_eq!(
        std::fs::read(instance.join("pack.installing.json")).unwrap(),
        journal
    );
    assert!(!instance.join("pack.json").exists());
    assert!(!instance.join("mods").exists());
    assert!(!root.join("shared").exists());

    installer.modpack().remove().await.unwrap();
    assert!(!instance.exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn game_files_of_a_newer_launcher_are_used_and_never_installed_again() {
    let (installer, site, root, _) = installer("installer-newer-shared").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let shared = root.join("shared");
    let markers = [
        shared.join("java").join(format!("{COMPONENT}.json")),
        shared.join("minecraft/1.21.1.json"),
        shared.join("neoforge").join(format!("{VERSION}.json")),
    ];
    let newer = markers
        .each_ref()
        .map(|marker| written_by_a_newer_launcher(marker));
    let untouched = || {
        markers
            .iter()
            .zip(&newer)
            .all(|(marker, newer)| std::fs::read(marker).is_ok_and(|now| now == *newer))
    };
    let requests = site.requests().len();

    installer.modpack().install(&source).await.unwrap();
    assert!(installer.profile().await.is_ok());
    installer.modpack().repair(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    assert!(untouched());

    let java = shared.join("java").join(COMPONENT).join("bin/javaw.exe");
    std::fs::write(&java, b"JAVAW").unwrap();
    let damaged = installer.modpack().repair(&source).await;
    assert!(matches!(damaged, Err(InstallError::NewerLauncher)));

    std::fs::remove_file(&java).unwrap();
    let lost = installer.modpack().install(&source).await;
    assert!(matches!(lost, Err(InstallError::NewerLauncher)));
    assert_eq!(site.requests().len(), requests);
    assert!(untouched());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn removed_modpack_leaves_what_it_runs_on_and_is_installed_again_from_the_pack_alone() {
    let (installer, site, root, _) = installer("installer-remove").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    std::fs::create_dir_all(instance.join("saves/world")).unwrap();
    std::fs::write(instance.join("saves/world/level.dat"), b"a world").unwrap();

    installer.modpack().remove().await.unwrap();

    assert!(!instance.exists());
    assert_eq!(installer.status(), idle(0, 0));
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NotInstalled)
    ));
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Install
    );
    assert!(root.join("shared/minecraft/1.21.1/client.jar").is_file());

    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();

    let asked = site.requests().split_off(requests);
    assert!(!asked.is_empty());
    assert!(
        asked
            .iter()
            .all(|page| page.starts_with("/files/") || page == "/pack/pack.zip"),
        "{asked:?}"
    );
    assert!(installer.profile().await.is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn remove_is_refused_while_an_install_runs_and_cannot_be_cancelled() {
    let (installer, _site, root, _) = installer("installer-remove-busy").await;
    {
        let _running = installer.running.claim().unwrap();
        assert!(matches!(
            installer.modpack().remove().await,
            Err(InstallError::InProgress)
        ));
    }

    let _running = installer.begin(Stop::TooLate).unwrap();
    assert!(!installer.status().cancellable);
    assert!(!installer.cancel());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn installed_release_is_ready_while_the_app_cannot_be_asked() {
    let (installer, site, root, _) = installer("installer-pack-offline").await;
    let source = pack(&site);

    unreachable(&source, true);
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::AppUnavailable)
    ));
    assert!(site.requests().is_empty());

    unreachable(&source, false);
    installer.modpack().install(&source).await.unwrap();
    let requests = site.requests().len();

    unreachable(&source, true);
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    assert!(installer.profile().await.is_ok());

    unreachable(&source, false);
    for status in [502, 503, 429] {
        *source.refusal.lock().unwrap() = Some((status, None));
        installer.modpack().install(&source).await.unwrap();
    }
    assert_eq!(site.requests().len(), requests);

    std::fs::remove_file(root.join("instances/dev/mods/create.jar")).unwrap();
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::RateLimited { wait: None })
    ));
    *source.refusal.lock().unwrap() = Some((503, None));
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::App(_))
    ));
    *source.refusal.lock().unwrap() = None;
    unreachable(&source, true);
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::AppUnavailable)
    ));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn pack_state_names_the_main_action_and_downloads_nothing() {
    let (installer, site, root, _) = installer("installer-pack-state").await;
    let source = pack(&site);
    let release = source.pack.lock().unwrap().version.clone();
    let state = |action, installed: Option<&str>, latest: Option<&str>| PackState {
        action,
        installed: installed.map(str::to_owned),
        latest: latest.map(str::to_owned),
        kept: false,
        behind: action == PackAction::Update,
        game: installed.or(latest).and(neoforge_game()),
    };

    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Install, None, Some(&release))
    );
    unreachable(&source, true);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Install, None, None)
    );
    let questions = asked(&source);
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        state(PackAction::Install, None, None)
    );
    assert_eq!(asked(&source), questions);
    assert!(site.requests().is_empty());

    unreachable(&source, false);
    installer.modpack().install(&source).await.unwrap();
    let requests = site.requests().len();
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Play, Some(&release), Some(&release))
    );
    unreachable(&source, true);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Play, Some(&release), None)
    );

    let questions = asked(&source);
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        state(PackAction::Play, Some(&release), None)
    );
    assert_eq!(asked(&source), questions);

    unreachable(&source, false);
    let source = released_as(source, &release, 9020000);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Update, Some(&release), Some(&release))
    );
    let source = released_as(source, "1.3.4", 9020000);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Update, Some(&release), Some("1.3.4"))
    );
    *source.refusal.lock().unwrap() = Some((404, Some(ErrorCode::PackUnavailable)));
    assert!(matches!(
        installer.versions().pack_state(&source).await,
        Err(InstallError::NoPack)
    ));
    assert_eq!(site.requests().len(), requests);
    assert!(!root.join("instances/dev/pack.new").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn the_newest_release_is_asked_once_a_minute_and_shared_by_checks_and_runs() {
    let (installers, site, root, _) =
        installers_remembering("installer-latest-remembered", Duration::from_secs(60)).await;
    let source = pack(&site);
    let installer = installers.new_for(&first_instance(&root).await);
    let twin = installers.new_for(&another_instance(&root, "Twin").await);

    let first = installer.versions().pack_state(&source).await.unwrap();
    installer.versions().pack_state(&source).await.unwrap();
    twin.versions().pack_state(&source).await.unwrap();
    installer.modpack().install(&source).await.unwrap();
    let after = installer.versions().pack_state(&source).await.unwrap();

    assert_eq!(asked_latest(&source).len(), 1);
    assert_eq!(first.action, PackAction::Install);
    assert_eq!(after.action, PackAction::Play);
    assert_eq!(after.installed, first.latest);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_release_prepared_meanwhile_shows_once_the_last_answer_is_old() {
    let (installers, site, root, _) =
        installers_remembering("installer-latest-renewed", Duration::from_millis(500)).await;
    let installer = installers.new_for(&first_instance(&root).await);
    let source = pack(&site);
    let before = installer.versions().pack_state(&source).await.unwrap();
    let source = released_as(source, "9.9.9", 9_099_999);

    let meanwhile = installer.versions().pack_state(&source).await.unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    let after = installer.versions().pack_state(&source).await.unwrap();

    assert_eq!(meanwhile.latest, before.latest);
    assert_eq!(after.latest.as_deref(), Some("9.9.9"));
    assert_eq!(asked_latest(&source).len(), 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn an_app_that_did_not_answer_is_asked_again_right_away() {
    let (installers, site, root, _) =
        installers_remembering("installer-latest-unanswered", Duration::from_secs(60)).await;
    let installer = installers.new_for(&first_instance(&root).await);
    let source = pack(&site);
    unreachable(&source, true);

    let unanswered = installer.versions().pack_state(&source).await.unwrap();
    unreachable(&source, false);
    let answered = installer.versions().pack_state(&source).await.unwrap();
    installer.versions().pack_state(&source).await.unwrap();

    assert_eq!(unanswered.latest, None);
    assert!(answered.latest.is_some());
    assert_eq!(asked_latest(&source).len(), 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn checks_that_meet_on_an_empty_memo_ask_the_app_once() {
    let (installers, site, root, _) =
        installers_remembering("installer-latest-at-once", Duration::from_secs(60)).await;
    let source = pack(&site);
    source.slow.store(true, Ordering::SeqCst);
    let installer = installers.new_for(&first_instance(&root).await);
    let twin = installers.new_for(&another_instance(&root, "Twin").await);

    let (one, two, three) = tokio::join!(
        installer.versions().pack_state(&source),
        twin.versions().pack_state(&source),
        installer.versions().pack_state(&source)
    );

    let latest = one.unwrap().latest;
    assert!(latest.is_some());
    assert_eq!(two.unwrap().latest, latest);
    assert_eq!(three.unwrap().latest, latest);
    assert_eq!(asked_latest(&source).len(), 1);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn an_answer_that_does_not_come_lets_each_asker_ask_on_its_own() {
    let (installers, site, root, _) = installers_remembering(
        "installer-latest-at-once-unanswered",
        Duration::from_secs(60),
    )
    .await;
    let source = pack(&site);
    source.slow.store(true, Ordering::SeqCst);
    unreachable(&source, true);
    let installer = installers.new_for(&first_instance(&root).await);
    let twin = installers.new_for(&another_instance(&root, "Twin").await);

    let (one, two) = tokio::join!(
        installer.versions().pack_state(&source),
        twin.versions().pack_state(&source)
    );

    assert_eq!(one.unwrap().latest, None);
    assert_eq!(two.unwrap().latest, None);
    assert_eq!(asked_latest(&source).len(), 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn pack_is_asked_for_by_the_slug_of_its_instance_and_one_no_longer_offered_is_gone() {
    let (installers, site, root, _) = installers("installer-pack-slug").await;
    let mut instance = first_instance(&root).await;
    instance.origin = Origin::Createrington {
        slug: "test-server".into(),
    };
    let installer = installers.new_for(&instance);
    let source = pack(&site);

    installer.modpack().install(&source).await.unwrap();

    let slugs = source.slugs.lock().unwrap().clone();
    assert!(!slugs.is_empty());
    assert!(slugs.iter().all(|slug| slug == "test-server"), "{slugs:?}");

    *source.refusal.lock().unwrap() = Some((404, Some(ErrorCode::PackNotFound)));
    let requests = site.requests().len();
    assert!(matches!(
        installer.versions().pack_state(&source).await,
        Err(InstallError::PackGone)
    ));
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::PackGone)
    ));
    assert_eq!(site.requests().len(), requests);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn newer_release_is_installed_over_the_one_that_is_there() {
    let (installer, site, root, _) = installer("installer-pack-update").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let mods = root.join("instances/dev/mods");

    let loader = format!("neoforge-{VERSION}");
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(41, "added.jar", b"added"),
    ];
    let source = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);
    let source = released_as(source, "1.3.4", 9020000);
    site.remove("/files/41");
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::Downloads(names)) if names == ["added.jar"]
    ));
    assert!(!mods.join("added.jar").exists());

    unreachable(&source, true);
    installer.modpack().install(&source).await.unwrap();
    assert!(installer.profile().await.is_ok());
    assert!(mods.join("optional.jar.disabled").is_file());

    unreachable(&source, false);
    site.page("/files/41", b"added");
    installer.modpack().install(&source).await.unwrap();

    let update = 5 + OVERRIDES_BYTES + source.pack().zip.size;
    assert_eq!(without_files(installer.status()), idle(update, update));
    let progress = installer.status().progress;
    assert_eq!(
        (progress.files_done, progress.files_total),
        (1, 1),
        "the update counts the one file it downloads"
    );
    assert!(mods.join("added.jar").is_file());
    assert!(mods.join("create.jar").is_file());
    assert!(!mods.join("optional.jar.disabled").exists());
    assert!(installer.profile().await.is_ok());

    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    let _ = std::fs::remove_dir_all(&root);
}

fn two_releases(site: &Site) -> FakeSource {
    let older = pack(site);
    let zip = set_aside(site, &older);
    let loader = format!("neoforge-{VERSION}");
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(41, "added.jar", b"added"),
    ];
    let newer = publish_pack(site, "1.21.1", &loader, &files, OVERRIDES);
    listed_with(released_as(newer, "1.3.4", 9020000), &older, zip)
}

fn kept(installed: &str, latest: Option<&str>) -> PackState {
    PackState {
        action: PackAction::Play,
        installed: Some(installed.to_owned()),
        latest: latest.map(str::to_owned),
        kept: true,
        behind: latest.is_some(),
        game: neoforge_game(),
    }
}

fn neoforge_game() -> Option<ReleaseGame> {
    Some(ReleaseGame {
        minecraft_version: "1.21.1".into(),
        loader: Some(LoaderKind::NeoForge),
        loader_version: Some("21.1.249".into()),
    })
}

#[tokio::test]
async fn older_release_replaces_the_newest_and_stays_until_the_newest_is_picked() {
    let (installer, site, root, _) = installer("installer-pack-older").await;
    let source = two_releases(&site);
    installer.modpack().install(&source).await.unwrap();
    let mods = root.join("instances/dev/mods");
    assert!(mods.join("added.jar").is_file());
    assert!(!mods.join("optional.jar.disabled").exists());

    let requests = site.requests().len();
    installer
        .modpack()
        .install_release(&source, "1.3.3")
        .await
        .unwrap();

    let mut asked = site.requests().split_off(requests);
    asked.sort();
    assert_eq!(
        asked,
        ["/files/12", "/files/13", "/files/14", "/pack/1.3.3.zip"]
    );
    assert!(mods.join("create.jar").is_file());
    assert!(mods.join("optional.jar.disabled").is_file());
    assert!(!mods.join("added.jar").exists());
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        kept("1.3.3", Some("1.3.4"))
    );
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        kept("1.3.3", None)
    );

    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    unreachable(&source, true);
    installer.modpack().install(&source).await.unwrap();
    unreachable(&source, false);
    assert_eq!(site.requests().len(), requests);
    assert!(installer.profile().await.is_ok());

    std::fs::remove_file(mods.join("create.jar")).unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert!(mods.join("create.jar").is_file());
    installer.modpack().repair(&source).await.unwrap();
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        kept("1.3.3", Some("1.3.4"))
    );

    installer.modpack().install_newest(&source).await.unwrap();

    assert!(mods.join("added.jar").is_file());
    assert!(!mods.join("optional.jar.disabled").exists());
    let newest = PackState {
        action: PackAction::Play,
        installed: Some("1.3.4".into()),
        latest: Some("1.3.4".into()),
        kept: false,
        behind: false,
        game: neoforge_game(),
    };
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        newest
    );
    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn kept_release_that_left_the_list_is_started_as_it_is_and_installed_no_more() {
    let (installer, site, root, _) = installer("installer-pack-archived").await;
    let source = two_releases(&site);
    installer
        .modpack()
        .install_release(&source, "1.3.3")
        .await
        .unwrap();
    let mods = root.join("instances/dev/mods");
    assert!(mods.join("optional.jar.disabled").is_file());
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        kept("1.3.3", Some("1.3.4"))
    );
    let unavailable = |result: Result<InstallOutcome, InstallError>, release: &str| matches!(result, Err(InstallError::ReleaseUnavailable(version)) if version == release);

    source.older.lock().unwrap().clear();
    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert!(unavailable(
        installer.modpack().repair(&source).await,
        "1.3.3"
    ));
    assert!(unavailable(
        installer.modpack().install_release(&source, "1.3.2").await,
        "1.3.2"
    ));
    assert!(installer.profile().await.is_ok());

    std::fs::remove_file(mods.join("create.jar")).unwrap();
    assert!(unavailable(
        installer.modpack().install(&source).await,
        "1.3.3"
    ));
    assert_eq!(site.requests().len(), requests);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        kept("1.3.3", Some("1.3.4"))
    );

    installer
        .modpack()
        .install_release(&source, "1.3.4")
        .await
        .unwrap();

    assert!(mods.join("create.jar").is_file());
    assert!(mods.join("added.jar").is_file());
    assert!(!installer.versions().pack_state(&source).await.unwrap().kept);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn release_installed_without_its_manifest_gets_it_from_the_check_before_the_game() {
    let (installer, site, root, _) = installer("installer-pack-manifest").await;
    let source = two_releases(&site);
    installer
        .modpack()
        .install_release(&source, "1.3.3")
        .await
        .unwrap();
    let manifest = root.join("instances/dev/manifest.json");
    let shipped = std::fs::read(&manifest).unwrap();
    let requests = site.requests().len();

    std::fs::remove_file(&manifest).unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped);

    std::fs::remove_file(&manifest).unwrap();
    unreachable(&source, true);
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped);

    std::fs::remove_file(&manifest).unwrap();
    unreachable(&source, false);
    source.older.lock().unwrap().clear();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped);
    assert_eq!(site.requests().len(), requests);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn kept_release_that_became_the_newest_is_followed_like_any_other() {
    let (installer, site, root, _) = installer("installer-pack-kept-newest").await;
    let source = two_releases(&site);
    installer
        .modpack()
        .install_release(&source, "1.3.3")
        .await
        .unwrap();
    let newer = source.pack();
    let older = source.older.lock().unwrap()[0].clone();
    let state = |action, latest: &str| PackState {
        action,
        installed: Some("1.3.3".into()),
        latest: Some(latest.to_owned()),
        kept: false,
        behind: action == PackAction::Update,
        game: neoforge_game(),
    };

    let mut republished = older.clone();
    republished.zip.file_id = 7;
    *source.pack.lock().unwrap() = republished;
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Update, "1.3.3")
    );

    *source.pack.lock().unwrap() = older;
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Play, "1.3.3")
    );
    assert!(installer.versions().installed_state().await.unwrap().kept);
    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    assert!(!installer.versions().installed_state().await.unwrap().kept);

    *source.pack.lock().unwrap() = Pack {
        version: "1.3.5".into(),
        ..newer
    };
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Update, "1.3.5")
    );
    installer.modpack().install(&source).await.unwrap();
    assert!(root.join("instances/dev/mods/added.jar").is_file());
    let _ = std::fs::remove_dir_all(&root);
}

async fn forget_details(instance: &Path) {
    let mut record = pack::record(instance).await.unwrap().unwrap();
    for file in &mut record.files {
        file.project_id = None;
        file.source = None;
    }
    marker::write(&instance.join("pack.json"), &record)
        .await
        .unwrap();
    assert!(pack::record(instance)
        .await
        .unwrap()
        .unwrap()
        .lacks_details());
}

fn game_files(instance: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = files_in(instance);
    files.retain(|(name, _)| name != Path::new("pack.json"));
    files
}

#[tokio::test]
async fn check_before_the_game_records_the_projects_of_an_install_from_before_and_downloads_nothing(
) {
    let (installer, site, root, _) = installer("installer-pack-details").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    forget_details(&instance).await;
    let kept = game_files(&instance);
    let requests = site.requests().len();

    unreachable(&source, true);
    installer.modpack().install(&source).await.unwrap();
    assert!(pack::record(&instance)
        .await
        .unwrap()
        .unwrap()
        .lacks_details());

    unreachable(&source, false);
    let asked_before = asked(&source);
    installer.modpack().install(&source).await.unwrap();

    let after = pack::record(&instance).await.unwrap().unwrap();
    assert!(!after.lacks_details());
    let projects: Vec<_> = after.files.iter().map(|file| file.project_id).collect();
    assert_eq!(projects, [Some(1011), Some(1012), Some(1013), Some(1014)]);
    assert_eq!(asked(&source) - asked_before, 2);
    assert_eq!(site.requests().len(), requests);
    assert_eq!(game_files(&instance), kept);

    installer.modpack().install(&source).await.unwrap();
    assert_eq!(asked(&source) - asked_before, 3);

    let contents = installer
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap()
        .items;
    assert_eq!(asked(&source) - asked_before, 3);
    let listed: Vec<_> = contents
        .iter()
        .map(|item| {
            (
                item.entry.path.as_str(),
                item.entry.enabled,
                item.entry.origin.clone(),
            )
        })
        .collect();
    let shipped = |file_id, project_id| ContentOrigin::Pack {
        file_id: Some(file_id),
        project_id: Some(project_id),
        source: Some(PackFileSource::Curseforge),
        replaced_by: None,
        matched: None,
    };
    assert_eq!(
        listed,
        [
            ("mods/create.jar", true, shipped(11, 1011)),
            ("mods/optional.jar.disabled", false, shipped(12, 1012)),
            ("resourcepacks/faithful.zip", true, shipped(13, 1013)),
            ("shaderpacks/shader.zip", true, shipped(14, 1014)),
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn file_the_app_cannot_place_is_asked_about_once_per_run_of_the_launcher() {
    let (installer, site, root, _) = installer("installer-pack-details-unplaced").await;
    let mut source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    forget_details(&instance).await;
    source.files.retain(|file| file.file_id != 13);
    let before = asked(&source);

    installer.modpack().install(&source).await.unwrap();

    assert_eq!(asked(&source) - before, 2);
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert!(record.lacks_details());
    let placed = record
        .files
        .iter()
        .filter(|file| file.project_id.is_some())
        .count();
    assert_eq!(placed, 3);

    installer.modpack().install(&source).await.unwrap();
    assert_eq!(asked(&source) - before, 3);
    assert_eq!(pack::record(&instance).await.unwrap().unwrap(), record);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn kept_release_that_became_the_newest_again_loses_its_mark_and_gets_its_projects() {
    let (installer, site, root, _) = installer("installer-pack-kept-details").await;
    let source = two_releases(&site);
    installer
        .modpack()
        .install_release(&source, "1.3.3")
        .await
        .unwrap();
    let instance = root.join("instances/dev");
    forget_details(&instance).await;
    assert!(pack::record(&instance).await.unwrap().unwrap().kept);
    let older = source.older.lock().unwrap()[0].clone();
    *source.pack.lock().unwrap() = older;

    installer.modpack().install(&source).await.unwrap();

    let record = pack::record(&instance).await.unwrap().unwrap();
    assert!(!record.kept);
    assert!(!record.lacks_details());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn contents_of_an_empty_instance_are_what_the_player_put_there() {
    let (installer, site, root, _) = installer("installer-contents-empty").await;
    let source = pack(&site);
    let mods = root.join("instances/dev/mods");
    std::fs::create_dir_all(&mods).unwrap();
    std::fs::write(mods.join("own.jar"), b"own").unwrap();
    let before = asked(&source);

    let contents = installer
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();

    assert!(!contents.stale);
    let contents = contents.items;
    assert_eq!(contents.len(), 1);
    assert_eq!(contents[0].entry.path, "mods/own.jar");
    assert_eq!(contents[0].entry.origin, ContentOrigin::ByHand);
    assert_eq!(contents[0].title, "own");
    assert_eq!(contents[0].version, None);
    assert_eq!(asked(&source), before);
    let _ = std::fs::remove_dir_all(&root);
}

const HANDMADE_TOML: &[u8] = br#"
modLoader = "javafml"
loaderVersion = "[4,)"
[[mods]]
modId = "handmade"
version = "2.0.0"
displayName = "Handmade Mod"
authors = "The Player"
logoFile = "logo.png"
displayURL = "https://example.com/handmade"
"#;

#[tokio::test]
async fn contents_are_named_by_the_cache_the_app_and_the_files_themselves() {
    let (installers, site, root, _) = installers("installer-contents-named").await;
    let source = pack(&site);
    let instance = first_instance(&root).await;
    installers
        .of(&instance)
        .modpack()
        .install(&source)
        .await
        .unwrap();
    let folder = instance.folder();
    std::fs::write(
        folder.join("mods/handmade.jar"),
        archive_of(&[
            ("META-INF/neoforge.mods.toml", HANDMADE_TOML),
            ("logo.png", b"\x89PNG\r\n\x1a\nfake"),
        ]),
    )
    .unwrap();
    std::fs::write(folder.join("mods/sodium.jar"), b"sodium").unwrap();
    let sodium = Project {
        source: ProjectSource::Modrinth,
        id: "AANobbMI".into(),
        slug: "sodium".into(),
        kind: ContentKind::Mod,
        name: "Sodium".into(),
        summary: Some("Fast".into()),
        author: Some("jellysquid3".into()),
        icon_url: Some("https://cdn.modrinth.com/sodium.png".into()),
        url: "https://modrinth.com/mod/sodium".into(),
        latest_files: Vec::new(),
    };
    content::write_added(
        folder,
        &content::Added {
            files: vec![AddedFile {
                source: AddedSource::Modrinth {
                    project_id: "AANobbMI".into(),
                    version_id: "v1".into(),
                },
                path: "mods/sodium.jar".into(),
                size: 6,
                sha1: crate::hash::Sha1::of(b"sodium"),
                added_at: 1,
                dependencies: Vec::new(),
            }],
            choices: Vec::new(),
        },
    )
    .await
    .unwrap();
    installers
        .shared
        .cache
        .remember(vec![sodium.clone()])
        .await
        .unwrap();
    let before = asked(&source);

    let contents = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap()
        .items;

    assert_eq!(asked(&source), before);
    let titles: Vec<_> = contents
        .iter()
        .map(|item| (item.entry.path.as_str(), item.title.as_str()))
        .collect();
    assert_eq!(
        titles,
        [
            ("mods/create.jar", "Project create.jar"),
            ("mods/handmade.jar", "Handmade Mod"),
            ("mods/optional.jar.disabled", "Project optional.jar"),
            ("mods/sodium.jar", "Sodium"),
            ("resourcepacks/faithful.zip", "Project faithful.zip"),
            ("shaderpacks/shader.zip", "Project shader.zip"),
        ]
    );
    let create = &contents[0];
    assert_eq!(create.author.as_deref(), Some("author"));
    assert_eq!(
        create.icon_url.as_deref(),
        Some("https://media.example/11.png")
    );
    assert_eq!(
        create.page_url.as_deref(),
        Some("https://www.curseforge.com/minecraft/mc-mods/11")
    );
    assert_eq!(create.logo, None);
    let handmade = &contents[1];
    assert_eq!(handmade.version.as_deref(), Some("2.0.0"));
    assert_eq!(handmade.author.as_deref(), Some("The Player"));
    assert_eq!(handmade.logo.as_deref(), Some("logo.png"));
    assert_eq!(handmade.icon_url, None);
    assert_eq!(
        handmade.page_url.as_deref(),
        Some("https://example.com/handmade")
    );
    assert_eq!(handmade.entry.origin, ContentOrigin::ByHand);
    let sodium_item = &contents[3];
    assert_eq!(sodium_item.author.as_deref(), Some("jellysquid3"));
    assert_eq!(sodium_item.summary.as_deref(), Some("Fast"));
    assert_eq!(sodium_item.icon_url, sodium.icon_url);
    assert!(matches!(
        sodium_item.entry.origin,
        ContentOrigin::Added { .. }
    ));

    let fresh = Installers::with(fresh_shared(
        &root,
        Instances::new(&root, Channel::Dev),
        ProjectCache::in_memory().unwrap(),
    ));
    let contents = fresh
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 1);
    assert!(!contents.stale);
    assert_eq!(contents.items[0].title, "Project create.jar");
    assert_eq!(contents.items[3].title, "sodium");
    fresh
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 1);

    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let contents = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 1);
    assert!(contents.stale);
    assert_eq!(contents.items[0].title, "Project create.jar");
    let contents = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 2);
    assert!(!contents.stale);
    let contents = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 2);
    assert!(!contents.stale);

    unreachable(&source, true);
    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let next_run = another_run(&installers, &root);
    let contents = next_run
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 3);
    assert!(!contents.stale);
    assert_eq!(contents.items[0].title, "Project create.jar");
    next_run
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 3);
    let _ = std::fs::remove_dir_all(&root);
}

/// The installers of a later run of the launcher: the same folders and cache, nothing remembered in memory.
fn another_run(installers: &Installers, root: &Path) -> Installers {
    Installers::with(fresh_shared(
        root,
        Instances::new(root, Channel::Dev),
        installers.shared.cache.clone(),
    ))
}

#[tokio::test]
async fn aged_projects_are_asked_about_once_a_day_per_instance_and_run() {
    let (installers, site, root, _) = installers("installer-contents-refresh-daily").await;
    let source = pack(&site);
    let instance = first_instance(&root).await;
    installers
        .of(&instance)
        .modpack()
        .install(&source)
        .await
        .unwrap();
    let before = asked(&source);

    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let listed = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert!(listed.stale);
    assert_eq!(asked(&source), before);
    let refreshed = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert!(!refreshed.stale);
    assert_eq!(asked(&source), before + 1);

    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let listed = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert!(!listed.stale, "the day's refresh is spent");
    installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 1);

    let next_run = another_run(&installers, &root);
    let listed = next_run
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert!(listed.stale);
    next_run
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_placed_pack_file_does_not_age_while_its_project_is_fresh() {
    let (installers, site, root, _) = installers("installer-contents-file-rows-keep").await;
    let source = pack(&site);
    let instance = first_instance(&root).await;
    installers
        .of(&instance)
        .modpack()
        .install(&source)
        .await
        .unwrap();
    let before = asked(&source);

    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let projects: Vec<Project> = source
        .files
        .iter()
        .filter_map(|file| file.project.clone())
        .collect();
    installers.shared.cache.remember(projects).await.unwrap();

    let listed = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert!(!listed.stale);
    installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before);
    assert_eq!(listed.items[0].title, "Project create.jar");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn aged_files_ride_along_with_files_the_cache_never_saw() {
    let (installers, site, root, _) = installers("installer-contents-ride-along").await;
    let source = pack(&site);
    let instance = first_instance(&root).await;
    installers
        .of(&instance)
        .modpack()
        .install(&source)
        .await
        .unwrap();
    let before = asked(&source);

    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    installers
        .shared
        .cache
        .forget_file(source.files[0].file_id)
        .await;
    let listed = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 1, "one batch for all of them");
    assert!(!listed.stale);
    assert_eq!(listed.items[0].title, "Project create.jar");

    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let listed = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert!(!listed.stale, "the day's refresh went with the batch");
    installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 1);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn file_the_app_knows_no_project_for_is_asked_about_once_a_day() {
    let (installers, site, root, _) = installers("installer-contents-no-project").await;
    let mut source = pack(&site);
    source.files[2].project = None;
    source.files[3].project = Some(Project {
        source: ProjectSource::Modrinth,
        id: "shader-on-modrinth".into(),
        slug: "shader".into(),
        kind: ContentKind::Shader,
        name: "Shader from Modrinth".into(),
        summary: None,
        author: None,
        icon_url: None,
        url: "https://modrinth.com/shader/shader".into(),
        latest_files: Vec::new(),
    });
    let instance = first_instance(&root).await;
    installers
        .of(&instance)
        .modpack()
        .install(&source)
        .await
        .unwrap();
    let before = asked(&source);

    let contents = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();

    assert_eq!(asked(&source), before);
    assert!(!contents.stale);
    let titles: Vec<_> = contents
        .items
        .iter()
        .map(|item| item.title.as_str())
        .collect();
    assert_eq!(
        titles,
        [
            "Project create.jar",
            "Project optional.jar",
            "faithful",
            "Shader from Modrinth",
        ]
    );
    installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert_eq!(asked(&source), before);

    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let contents = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 1);
    assert_eq!(contents.items[2].title, "faithful");
    assert_eq!(contents.items[3].title, "Shader from Modrinth");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn release_that_was_withdrawn_leaves_nothing_next_to_the_installed_one() {
    let (installer, site, root, _) = installer("installer-pack-withdrawn").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let instance = root.join("instances/dev");

    let loader = format!("neoforge-{VERSION}");
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(41, "added.jar", b"added"),
        Listed {
            served: false,
            ..Listed::new(21, "blocked.jar", b"blocked mod")
        },
    ];
    let withdrawn = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);
    let withdrawn = released_as(withdrawn, "1.3.4", 9020000);
    assert!(matches!(
        installer.modpack().install(&withdrawn).await,
        Err(InstallError::ManualFiles(_))
    ));
    std::fs::write(instance.join("mods/blocked.jar"), b"blocked mod").unwrap();
    assert!(instance.join("pack.new/mods/added.jar").is_file());

    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();

    assert!(!instance.join("mods/blocked.jar").exists());
    assert!(!instance.join("mods/added.jar").exists());
    assert!(!instance.join("pack.installing.json").exists());
    assert!(!instance.join("pack.new").exists());
    assert!(instance.join("mods/optional.jar.disabled").is_file());
    assert!(installer.profile().await.is_ok());

    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    assert_eq!(installer.status(), idle(0, 0));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn repair_finds_the_files_that_kept_their_size_in_every_part() {
    let (installer, site, root, _) = installer("installer-repair").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let javaw = root
        .join("shared/java")
        .join(COMPONENT)
        .join("bin/javaw.exe");
    let client = root.join("shared/minecraft/1.21.1/client.jar");
    let create = root.join("instances/dev/mods/create.jar");
    let sound: Vec<_> = [&javaw, &client, &create]
        .map(|file| std::fs::read(file).unwrap())
        .into();
    for (file, contents) in [&javaw, &client, &create].into_iter().zip(&sound) {
        std::fs::write(file, vec![b'x'; contents.len()]).unwrap();
    }

    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    assert_eq!(std::fs::read(&javaw).unwrap(), b"xxxxx");

    installer.modpack().repair(&source).await.unwrap();

    for (file, contents) in [&javaw, &client, &create].into_iter().zip(&sound) {
        assert_eq!(&std::fs::read(file).unwrap(), contents);
    }
    let status = installer.status();
    assert!(!status.running);
    assert_eq!(status.step, None);
    assert_eq!(status.progress.done, status.progress.total);
    assert!(status.progress.total > JAVA_BYTES + CLIENT_BYTES + PACK_BYTES);
    assert!(installer.profile().await.is_ok());

    let requests = site.requests().len();
    installer.modpack().repair(&source).await.unwrap();
    let asked: Vec<_> = site.requests().split_off(requests);
    assert!(asked.is_empty(), "{asked:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn repair_needs_the_app_even_when_a_release_is_installed() {
    let (installer, site, root, _) = installer("installer-repair-offline").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();

    unreachable(&source, true);
    let result = installer.modpack().repair(&source).await;

    assert!(matches!(result, Err(InstallError::RepairUnavailable)));
    assert_eq!(
        result.unwrap_err().kind(),
        InstallFailureKind::AppUnavailable
    );
    assert!(installer.profile().await.is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn installed_release_is_not_started_once_the_app_refuses_the_build() {
    let (installer, site, root, _) = installer("installer-pack-outdated").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let requests = site.requests().len();

    *source.refusal.lock().unwrap() = Some((426, Some(ErrorCode::UpdateRequired)));
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::UpdateRequired)
    ));
    assert!(matches!(
        installer.versions().pack_state(&source).await,
        Err(InstallError::UpdateRequired)
    ));
    assert!(matches!(
        installer.modpack().repair(&source).await,
        Err(InstallError::UpdateRequired)
    ));
    assert_eq!(site.requests().len(), requests);
    assert!(installer.profile().await.is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn refusal_of_the_app_is_told_apart_from_an_app_that_is_down() {
    let (installer, site, root, _) = installer("installer-pack-refused").await;
    let source = pack(&site);

    *source.refusal.lock().unwrap() = Some((401, Some(ErrorCode::AuthRequired)));
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::SignedOut)
    ));
    *source.refusal.lock().unwrap() = Some((403, Some(ErrorCode::Banned)));
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::Banned)
    ));
    *source.refusal.lock().unwrap() = Some((404, Some(ErrorCode::PackUnavailable)));
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::NoPack)
    ));
    *source.refusal.lock().unwrap() = None;

    source.pack.lock().unwrap().mod_loader.id = "liteloader-1.12.2".into();
    let result = installer.modpack().install(&source).await;
    assert!(
        matches!(result, Err(InstallError::UnsupportedLoader(name)) if name == "liteloader-1.12.2")
    );
    assert!(site.requests().is_empty());
    assert_eq!(installer.status(), idle(0, 0));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn file_the_player_has_to_fetch_stops_the_install_after_the_game_is_there() {
    let (installer, site, root, _) = installer("installer-pack-manual").await;
    let loader = format!("neoforge-{VERSION}");
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed {
            served: false,
            ..Listed::new(21, "blocked.jar", b"blocked mod")
        },
    ];
    let source = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);

    let result = installer.modpack().install(&source).await;

    assert!(
        matches!(&result, Err(InstallError::ManualFiles(files)) if manual_names(files) == "blocked.jar")
    );
    assert!(root.join("shared/minecraft/1.21.1/client.jar").is_file());
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NotInstalled)
    ));
    assert_eq!(installer.status().step, None);

    let mods = root.join("instances/dev/mods");
    std::fs::create_dir_all(&mods).unwrap();
    std::fs::write(mods.join("blocked.jar"), b"blocked mod").unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert!(installer.profile().await.is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn loader_is_installed_after_the_game_and_changes_how_it_starts() {
    let (installer, site, root, loader_bytes) = installer("installer-loader").await;
    let loader = neoforge();

    installer
        .modpack()
        .install_game("1.21.1", Some(&loader), None)
        .await
        .unwrap();

    let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes;
    assert_eq!(without_files(installer.status()), idle(all, all));
    assert!(root
        .join("shared/neoforge")
        .join(format!("{VERSION}.json"))
        .is_file());
    let with_loader = installer
        .runtime()
        .profile_of(&game("1.21.1", Some(&loader)))
        .await
        .unwrap();
    assert_eq!(
        with_loader.main_class,
        "cpw.mods.bootstraplauncher.BootstrapLauncher"
    );
    assert_eq!(
        with_loader.values["version_name"],
        format!("neoforge-{VERSION}")
    );
    let plain = installer
        .runtime()
        .profile_of(&game("1.21.1", None))
        .await
        .unwrap();
    assert_eq!(plain.main_class, "net.minecraft.client.main.Main");

    let requests = site.requests().len();
    installer
        .modpack()
        .install_game("1.21.1", Some(&loader), None)
        .await
        .unwrap();
    assert_eq!(site.requests().len(), requests);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn loader_is_added_to_a_game_that_is_already_installed() {
    let (installer, site, root, loader_bytes) = installer("installer-loader-later").await;
    let loader = neoforge();
    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();
    assert!(matches!(
        installer
            .runtime()
            .profile_of(&game("1.21.1", Some(&loader)))
            .await,
        Err(InstallError::NotInstalled)
    ));
    let requests = site.requests().len();

    installer
        .modpack()
        .install_game("1.21.1", Some(&loader), None)
        .await
        .unwrap();

    assert_eq!(
        without_files(installer.status()),
        idle(loader_bytes, loader_bytes)
    );
    let asked: Vec<_> = site.requests().split_off(requests);
    assert!(asked.iter().all(|page| page.starts_with("/maven/")));
    assert!(installer
        .runtime()
        .profile_of(&game("1.21.1", Some(&loader)))
        .await
        .is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn loader_made_for_another_minecraft_version_is_refused() {
    let (installer, site, root, _) = installer("installer-loader-mismatch").await;
    publish_versions(
        &site,
        &[
            version(&site, "1.21.1", ASSETS),
            version(&site, "1.21.4", ASSETS),
        ],
    );
    let loader = neoforge();

    let planned = installer
        .modpack()
        .install_game("1.21.4", Some(&loader), None)
        .await;
    assert!(matches!(
        planned,
        Err(InstallError::LoaderMismatch { loader, minecraft })
            if loader == format!("NeoForge {VERSION}") && minecraft == "1.21.4"
    ));

    installer
        .modpack()
        .install_game("1.21.1", Some(&loader), None)
        .await
        .unwrap();
    installer
        .modpack()
        .install_game("1.21.4", None, None)
        .await
        .unwrap();
    let installed = installer
        .modpack()
        .install_game("1.21.4", Some(&loader), None)
        .await;
    assert!(matches!(
        installed,
        Err(InstallError::LoaderMismatch { .. })
    ));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn custom_instance_installs_plain_minecraft_without_asking_the_app() {
    let (installer, site, root, _) = custom_installer("installer-custom", "1.21.1", None).await;
    let source = pack(&site);
    let instance = installer.instance.folder().to_owned();

    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        custom_state(PackAction::Install, None)
    );
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        custom_state(PackAction::Install, None)
    );
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NotInstalled)
    ));

    installer.modpack().install(&source).await.unwrap();

    assert_eq!(asked(&source), 0);
    assert!(source.slugs.lock().unwrap().is_empty());
    let all = JAVA_BYTES + CLIENT_BYTES;
    assert_eq!(without_files(installer.status()), idle(all, all));
    assert!(root.join("shared/minecraft/1.21.1/client.jar").is_file());
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        custom_state(PackAction::Play, None)
    );
    assert!(installer.record().await.unwrap().is_none());
    assert_eq!(
        std::fs::read_dir(&instance).unwrap().count(),
        1,
        "nothing but the instance file goes into the game folder"
    );
    let profile = installer.profile().await.unwrap();
    assert_eq!(profile.main_class, "net.minecraft.client.main.Main");
    assert_eq!(profile.values["version_name"], "1.21.1");
    assert!(profile.values["classpath"].ends_with("client.jar"));

    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    assert_eq!(installer.status(), idle(0, 0));

    std::fs::remove_file(root.join("shared/minecraft/1.21.1/client.jar")).unwrap();
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Install
    );
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NotInstalled)
    ));
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Play
    );
    assert_eq!(asked(&source), 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn custom_instance_with_a_loader_installs_it_and_a_repair_checks_everything() {
    let loader = format!("neoforge-{VERSION}");
    let (installer, site, root, loader_bytes) =
        custom_installer("installer-custom-loader", "1.21.1", Some(&loader)).await;
    let source = pack(&site);

    installer.modpack().install(&source).await.unwrap();

    let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes;
    assert_eq!(without_files(installer.status()), idle(all, all));
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        custom_state(PackAction::Play, Some(&loader))
    );
    let profile = installer.profile().await.unwrap();
    assert_eq!(
        profile.main_class,
        "cpw.mods.bootstraplauncher.BootstrapLauncher"
    );
    assert_eq!(profile.values["version_name"], loader);

    let requests = site.requests().len();
    installer.modpack().repair(&source).await.unwrap();
    let checked = installer.status().progress;
    assert_eq!(checked.done, checked.total);
    assert!(checked.total >= all, "every file was hashed: {checked:?}");
    assert_eq!(site.requests().len(), requests, "nothing was downloaded");
    assert_eq!(asked(&source), 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn custom_instance_with_forge_installs_it_beside_neoforge_and_starts_through_its_bootstrap() {
    let loader = format!("forge-{FORGE_VERSION}");
    let (installer, site, root, _) =
        custom_installer("installer-custom-forge", "1.21.1", Some(&loader)).await;
    let (mut profile, mut version, size) = forge_parts(&site, "1.21.1");
    profile["processors"] = json!([]);
    version["libraries"].as_array_mut().unwrap().truncate(1);
    let installer_bytes = publish_forge_installer(&site, "1.21.1", &profile, &version);
    let source = pack(&site);

    installer.modpack().install(&source).await.unwrap();

    let all = JAVA_BYTES + CLIENT_BYTES + size + installer_bytes;
    assert_eq!(without_files(installer.status()), idle(all, all));
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        custom_state(PackAction::Play, Some(&loader))
    );
    assert!(root.join("shared/forge/1.21.1-52.1.0.json").is_file());
    assert!(!root.join("shared/neoforge").exists());
    let profile = installer.profile().await.unwrap();
    assert_eq!(
        profile.main_class,
        "net.minecraftforge.bootstrap.ForgeBootstrap"
    );
    assert_eq!(profile.values["version_name"], "1.21.1-forge-52.1.0");
    assert!(profile.values["classpath"].contains("forge-1.21.1-52.1.0-universal.jar"));
    assert_eq!(asked(&source), 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn custom_instance_with_fabric_installs_it_without_a_program_and_starts_through_knot() {
    let (installer, site, root, _) =
        custom_installer("installer-custom-fabric", "1.21.1", Some("fabric-0.16.5")).await;
    let meta = fabric::tests::publish(&site, "0.16.5", "1.21.1");
    let source = pack(&site);

    installer.modpack().install(&source).await.unwrap();

    let all = JAVA_BYTES + CLIENT_BYTES + meta.size;
    assert_eq!(without_files(installer.status()), idle(all, all));
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        custom_state(PackAction::Play, Some("fabric-0.16.5"))
    );
    assert!(root.join("shared/fabric/0.16.5-1.21.1.json").is_file());
    assert!(!root.join("shared/neoforge").exists());
    assert!(site
        .requests()
        .iter()
        .all(|page| !page.ends_with("installer.jar")));
    let profile = installer.profile().await.unwrap();
    assert_eq!(
        profile.main_class,
        "net.fabricmc.loader.impl.launch.knot.KnotClient"
    );
    assert_eq!(
        profile.values["version_name"],
        "fabric-loader-0.16.5-1.21.1"
    );
    assert!(profile
        .jvm_arguments
        .contains(&"-DFabricMcEmu= net.minecraft.client.main.Main ".to_owned()));
    assert!(profile.values["classpath"].contains("fabric-loader-0.16.5.jar"));
    assert!(profile.values["classpath"].contains("intermediary-1.21.1.jar"));

    let requests = site.requests().len();
    installer.modpack().repair(&source).await.unwrap();
    let checked = installer.status().progress;
    assert_eq!(checked.done, checked.total);
    assert!(checked.total >= all, "every file was hashed: {checked:?}");
    assert_eq!(site.requests().len(), requests, "nothing was downloaded");

    std::fs::remove_file(
        root.join("shared/libraries/net/fabricmc/fabric-loader/0.16.5/fabric-loader-0.16.5.jar"),
    )
    .unwrap();
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Install
    );
    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(
        without_files(installer.status()),
        idle(meta.size, meta.size)
    );
    let asked_again: Vec<_> = site.requests().split_off(requests);
    assert!(
        asked_again.iter().all(
            |page| page.ends_with("profile/json") || page.ends_with("fabric-loader-0.16.5.jar")
        ),
        "{asked_again:?}"
    );
    assert!(installer.profile().await.is_ok());
    assert_eq!(asked(&source), 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn custom_instance_with_quilt_installs_it_beside_fabric_and_starts_through_its_knot() {
    let loader = format!("quilt-{}", fabric::tests::QUILT_VERSION);
    let (installer, site, root, _) =
        custom_installer("installer-custom-quilt", "1.21.1", Some(&loader)).await;
    let meta = fabric::tests::publish_quilt(&site, fabric::tests::QUILT_VERSION, "1.21.1");
    let source = pack(&site);

    installer.modpack().install(&source).await.unwrap();

    let all = JAVA_BYTES + CLIENT_BYTES + meta.size;
    assert_eq!(without_files(installer.status()), idle(all, all));
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        custom_state(PackAction::Play, Some(&loader))
    );
    assert!(root.join("shared/quilt/0.29.2-1.21.1.json").is_file());
    assert!(!root.join("shared/fabric").exists());
    let profile = installer.profile().await.unwrap();
    assert_eq!(profile.main_class, fabric::tests::QUILT_MAIN_CLASS);
    assert_eq!(profile.values["version_name"], "quilt-loader-0.29.2-1.21.1");
    assert!(profile.values["classpath"].contains("quilt-loader-0.29.2.jar"));
    assert!(profile.values["classpath"].contains("hashed-1.21.1.jar"));
    assert!(profile.values["classpath"].contains("intermediary-1.21.1.jar"));
    assert_eq!(asked(&source), 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn fabric_made_for_another_minecraft_version_is_refused_by_name() {
    let (installer, site, root, _) = custom_installer(
        "installer-custom-fabric-mismatch",
        "1.21.1",
        Some("fabric-0.16.5"),
    )
    .await;
    fabric::tests::publish(&site, "0.16.5", "1.21.4");
    site.page(
        "/meta/versions/intermediary/1.21.1",
        &serde_json::to_vec(&json!([])).unwrap(),
    );
    let source = pack(&site);

    let result = installer.modpack().install(&source).await;

    assert!(matches!(
        result,
        Err(InstallError::LoaderMismatch { loader, minecraft })
            if loader == "Fabric 0.16.5" && minecraft == "1.21.1"
    ));
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Install
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn fabric_and_quilt_versions_are_listed_from_their_meta_servers() {
    let (installers, site, root, _) = installers("installer-fabric-versions").await;
    site.page(
        "/meta/versions/intermediary/1.21.1",
        &serde_json::to_vec(&json!([{"version": "1.21.1"}])).unwrap(),
    );
    site.page(
        "/quilt-meta/versions/intermediary/1.21.1",
        &serde_json::to_vec(&json!([{"version": "1.21.1"}])).unwrap(),
    );
    site.page(
        "/meta/versions/loader",
        &serde_json::to_vec(&json!([
            {"version": "0.20.0", "stable": false},
            {"version": "0.19.5", "stable": true},
        ]))
        .unwrap(),
    );

    let listed = installers
        .loader_versions(LoaderKind::Fabric, "1.21.1")
        .await
        .unwrap();

    assert_eq!(
        listed,
        [
            LoaderVersion {
                version: "0.19.5".into(),
                stable: true
            },
            LoaderVersion {
                version: "0.20.0".into(),
                stable: false
            },
        ]
    );
    site.page(
        "/quilt-meta/versions/loader",
        &serde_json::to_vec(&json!([
            {"version": "0.30.2-beta.1"},
            {"version": "0.29.2"},
        ]))
        .unwrap(),
    );
    let listed = installers
        .loader_versions(LoaderKind::Quilt, "1.21.1")
        .await
        .unwrap();
    let names: Vec<_> = listed
        .iter()
        .map(|loader| (loader.version.as_str(), loader.stable))
        .collect();
    assert_eq!(names, [("0.29.2", true), ("0.30.2-beta.1", false)]);
    assert!(installers
        .loader_versions(LoaderKind::Quilt, "1.99")
        .await
        .unwrap()
        .is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn neoforge_and_forge_versions_are_listed_from_their_mavens_for_the_minecraft_version() {
    let (installers, site, root, _) = installers("installer-maven-versions").await;
    site.page(
        "/maven/net/neoforged/neoforge/maven-metadata.xml",
        b"<metadata><versioning><versions><version>21.1.0-beta</version><version>21.1.9</version><version>21.10.64</version><version>26.3.0.94</version><version>21.1.10</version></versions></versioning></metadata>",
    );
    site.page(
        "/maven/net/minecraftforge/forge/maven-metadata.xml",
        b"<metadata><versioning><versions><version>1.21.1-52.1.2</version><version>1.21.10-60.1.18</version><version>1.21.1-52.1.20</version></versions></versioning></metadata>",
    );
    site.page(
        "/maven/net/neoforged/forge/maven-metadata.xml",
        b"<metadata><versioning><versions><version>1.20.1-47.1.5</version><version>1.20.1-47.1.106</version></versions></versioning></metadata>",
    );

    let neoforge = installers
        .loader_versions(LoaderKind::NeoForge, "1.21.1")
        .await
        .unwrap();
    let forge = installers
        .loader_versions(LoaderKind::Forge, "1.21.1")
        .await
        .unwrap();

    let names = |listed: &[LoaderVersion]| -> Vec<(String, bool)> {
        listed
            .iter()
            .map(|loader| (loader.version.clone(), loader.stable))
            .collect()
    };
    assert_eq!(
        names(&neoforge),
        [
            ("21.1.10".to_owned(), true),
            ("21.1.9".to_owned(), true),
            ("21.1.0-beta".to_owned(), false),
        ]
    );
    assert_eq!(
        names(&forge),
        [("52.1.20".to_owned(), true), ("52.1.2".to_owned(), true)]
    );
    let first_line = installers
        .loader_versions(LoaderKind::NeoForge, "1.20.1")
        .await
        .unwrap();
    assert_eq!(
        names(&first_line),
        [("47.1.106".to_owned(), true), ("47.1.5".to_owned(), true)]
    );
    assert!(installers
        .loader_versions(LoaderKind::NeoForge, "1.19.4")
        .await
        .unwrap()
        .is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn custom_instance_made_for_a_loader_this_launcher_does_not_install_is_reported() {
    let (installers, site, root, _) = installers("installer-custom-unsupported").await;
    let folder = root.join("instances").join("LiteLoader");
    std::fs::create_dir_all(&folder).unwrap();
    let stored = json!({
        "format": 1,
        "id": "liteloader-by-hand",
        "name": "LiteLoader",
        "channel": "dev",
        "origin": { "source": "custom", "minecraftVersion": "1.21.1", "loader": "liteloader-1.12.2" },
        "createdAt": 1_790_000_000,
    });
    std::fs::write(
        folder.join("instance.json"),
        serde_json::to_vec(&stored).unwrap(),
    )
    .unwrap();
    let instance = Instances::new(&root, Channel::Dev)
        .list()
        .await
        .unwrap()
        .remove(0);
    let installer = installers.new_for(&instance);
    let source = pack(&site);

    let refused = |result: Result<_, InstallError>| matches!(result, Err(InstallError::UnsupportedLoader(name)) if name == "liteloader-1.12.2");
    assert!(refused(
        installer.modpack().install(&source).await.map(|_| ())
    ));
    assert!(refused(
        installer.versions().pack_state(&source).await.map(|_| ())
    ));
    assert!(refused(installer.profile().await.map(|_| ())));
    assert_eq!(asked(&source), 0);
    assert!(site.requests().is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn minecraft_versions_are_read_once_and_a_custom_instance_is_made_for_one_of_them() {
    let (installers, site, root, _) = installers("installer-versions").await;
    publish_versions(
        &site,
        &[
            version(&site, "1.21.1", ASSETS),
            version(&site, "1.19", &[]),
            version(&site, "1.18.2", &[]),
        ],
    );
    let manifests = || {
        site.requests()
            .iter()
            .filter(|page| page.as_str() == "/version_manifest_v2.json")
            .count()
    };

    assert_eq!(
        installers.minecraft_versions().await.unwrap(),
        ["1.21.1", "1.19"]
    );
    assert_eq!(
        installers.minecraft_versions().await.unwrap(),
        ["1.21.1", "1.19"]
    );
    assert_eq!(manifests(), 1, "the list is kept for the session");

    assert!(matches!(
        installers.create_custom("Old", "1.18.2", None).await,
        Err(InstallError::UnsupportedVersion(id)) if id == "1.18.2"
    ));
    assert!(matches!(
        installers.create_custom("Typo", "1.21.1.1", None).await,
        Err(InstallError::UnknownVersion(id)) if id == "1.21.1.1"
    ));
    assert!(matches!(
        installers
            .create_custom("LiteLoader", "1.21.1", Some("liteloader-1.12.2"))
            .await,
        Err(InstallError::UnsupportedLoader(_))
    ));
    assert!(std::fs::read_dir(root.join("instances"))
        .map(|folders| folders.count() == 0)
        .unwrap_or(true));

    let made = installers
        .create_custom("Vanilla", "1.21.1", None)
        .await
        .unwrap();
    assert_eq!(
        made.origin,
        Origin::Custom {
            minecraft_version: "1.21.1".into(),
            loader: None,
        }
    );
    assert_eq!(manifests(), 1);
    let _ = std::fs::remove_dir_all(&root);
}

/// The installer of an instance of a Modrinth modpack, with a pack file of `mrpack::tests::FILES` for Minecraft 1.21.1 with NeoForge as release `version`.
pub(crate) async fn pack_file_installer(
    test: &str,
    version: &str,
) -> (Installer, Site, PathBuf, u64) {
    let (installers, site, root, loader_bytes) = installers(test).await;
    let origin = Origin::Modrinth {
        project_id: Some("1KVo5zza".into()),
        version_id: Some("packVers".into()),
    };
    let instance = Instances::new(&root, Channel::Dev)
        .create_pack("Fabulously Optimized", origin, None)
        .await
        .unwrap();
    mrpack::tests::write_pack_file(&site, instance.folder(), version);
    (installers.new_for(&instance), site, root, loader_bytes)
}

fn pack_file_state(action: PackAction, installed: Option<&str>, latest: Option<&str>) -> PackState {
    PackState {
        action,
        installed: installed.map(str::to_owned),
        latest: latest.map(str::to_owned),
        kept: false,
        behind: action == PackAction::Update,
        game: Some(ReleaseGame {
            minecraft_version: "1.21.1".into(),
            loader: Some(LoaderKind::NeoForge),
            loader_version: Some("21.1.249".into()),
        }),
    }
}

#[tokio::test]
async fn pack_file_instance_installs_its_release_and_starts_without_asking_anyone() {
    let (installer, site, root, loader_bytes) =
        pack_file_installer("installer-pack-file", "1.0.0").await;
    let source = pack(&site);
    let instance = installer.instance.folder().to_owned();
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        pack_file_state(PackAction::Install, None, Some("1.0.0"))
    );
    assert_eq!(asked(&source), 0);

    let outcome = installer.modpack().install(&source).await.unwrap();

    assert_eq!(outcome, InstallOutcome::default());
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("mods/sodium.jar"), b"sodium mod");
    assert_eq!(read("mods/lithium.jar"), b"lithium mod");
    assert_eq!(read("resourcepacks/faithful.zip"), b"textures");
    assert_eq!(read("config/sodium.toml"), b"client settings");
    assert_eq!(read("options.txt"), b"pack options");
    assert!(!instance.join("server.properties").exists());
    assert!(!instance.join("manifest.json").exists());
    assert!(instance.join("pack.mrpack").is_file());
    let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes + mrpack::tests::FILES_BYTES + 15 + 12;
    assert_eq!(without_files(installer.status()), idle(all, all));
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.0.0");
    assert_eq!(record.zip_file_id, None);
    assert_eq!(record.loader, "neoforge-21.1.249");
    assert!(record.files.iter().all(|file| file.file_id.is_none()));
    assert!(!record.lacks_details());
    let paths: Vec<_> = record
        .files
        .iter()
        .map(|file| file.file.path.as_str())
        .collect();
    assert_eq!(
        paths,
        [
            "mods/sodium.jar",
            "mods/lithium.jar",
            "resourcepacks/faithful.zip"
        ]
    );
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        pack_file_state(PackAction::Play, Some("1.0.0"), Some("1.0.0"))
    );
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Play
    );
    let profile = installer.profile().await.unwrap();
    assert!(profile.values["classpath"].contains("client.jar"));

    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert!(
        site.requests().split_off(requests).is_empty(),
        "an install of what is installed asks nobody"
    );
    assert_eq!(asked(&source), 0);
    let history = installer.shared.history.entries().await.unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].item.file, "Fabulously Optimized-1.0.0.mrpack");
    assert_eq!(history[0].item.kind, DownloadKind::Modpack);
    assert_eq!(history[0].item.action, DownloadAction::Install);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn newer_pack_file_updates_the_instance_and_keeps_what_the_player_switched_off() {
    let (installer, site, root, _) =
        pack_file_installer("installer-pack-file-update", "1.0.0").await;
    let source = pack(&site);
    let instance = installer.instance.folder().to_owned();
    installer.modpack().install(&source).await.unwrap();
    std::fs::rename(
        instance.join("mods/sodium.jar"),
        instance.join("mods/sodium.jar.disabled"),
    )
    .unwrap();
    std::fs::write(instance.join("options.txt"), b"my options").unwrap();
    std::fs::write(instance.join("mods/own.jar"), b"the player's own").unwrap();

    installer.modpack().install(&source).await.unwrap();
    assert!(instance.join("mods/sodium.jar.disabled").is_file());
    assert!(!instance.join("mods/sodium.jar").exists());
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert!(record
        .files
        .iter()
        .any(|file| file.file.path == "mods/sodium.jar.disabled"));

    let iris = mrpack::tests::Shipped {
        path: "mods/iris.jar",
        contents: b"iris mod",
        page: "/pack/iris.jar",
    };
    let sodium_two = mrpack::tests::Shipped {
        path: "mods/sodium.jar",
        contents: b"sodium mod two",
        page: "/pack/sodium-two.jar",
    };
    let files = vec![
        mrpack::tests::file_entry(&site, &sodium_two, None),
        mrpack::tests::file_entry(&site, &iris, None),
    ];
    let dependencies = mrpack::tests::dependencies("1.21.1", Some(("neoforge", "21.1.249")));
    let index = mrpack::tests::index_json("1.1.0", dependencies, files);
    let newer = mrpack::tests::pack_file(
        &index,
        &[("overrides/config/sodium.toml", b"newer settings")],
    );
    std::fs::write(instance.join("pack.mrpack"), newer).unwrap();
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        pack_file_state(PackAction::Update, Some("1.0.0"), Some("1.1.0"))
    );

    installer.modpack().install(&source).await.unwrap();

    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("mods/iris.jar"), b"iris mod");
    assert_eq!(
        read("mods/sodium.jar.disabled"),
        b"sodium mod two",
        "the changed file stays switched off"
    );
    assert!(!instance.join("mods/sodium.jar").exists());
    assert_eq!(read("mods/own.jar"), b"the player's own");
    assert_eq!(read("config/sodium.toml"), b"newer settings");
    assert_eq!(read("options.txt"), b"my options");
    assert!(!instance.join("mods/lithium.jar").exists());
    assert!(!instance.join("resourcepacks/faithful.zip").exists());
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.1.0");
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        pack_file_state(PackAction::Play, Some("1.1.0"), Some("1.1.0"))
    );
    let history = installer.shared.history.entries().await.unwrap();
    assert_eq!(history[0].item.action, DownloadAction::Update);
    assert_eq!(history[0].item.file, "Fabulously Optimized-1.1.0.mrpack");

    std::fs::remove_file(instance.join("mods/iris.jar")).unwrap();
    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(read("mods/iris.jar"), b"iris mod");
    let asked_for: Vec<_> = site.requests().split_off(requests);
    assert_eq!(
        asked_for,
        ["/pack/iris.jar"],
        "the switched-off file is not asked for again"
    );

    installer.modpack().repair(&source).await.unwrap();
    assert_eq!(read("mods/sodium.jar"), b"sodium mod two");
    assert!(!instance.join("mods/sodium.jar.disabled").exists());
    assert_eq!(asked(&source), 0);

    let index = mrpack::read_kept_index(&instance).await.unwrap();
    let listing = mrpack::listing(
        &instance.join(mrpack::PACK_FILE),
        index,
        &installer.shared.downloader,
    )
    .await
    .unwrap();
    let every_file = listing.files.len() as u64;
    let progress = Progress::new();
    crate::plan::plan_listed(&instance, listing, Some(&progress))
        .await
        .unwrap();
    let checked = progress.snapshot();
    assert_eq!(
        (checked.files_done, checked.files_total),
        (every_file, every_file)
    );
    assert_eq!(every_file, 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn pack_file_with_a_wrong_hash_fails_with_the_file_named() {
    let (installer, site, root, _) =
        pack_file_installer("installer-pack-file-mismatch", "1.0.0").await;
    let source = pack(&site);
    site.page("/pack/lithium.jar", b"not the lithium the index names");

    let failed = installer.modpack().install(&source).await;

    assert!(
        matches!(&failed, Err(InstallError::Downloads(names)) if names == &["lithium.jar"]),
        "{failed:?}"
    );
    let instance = installer.instance.folder();
    assert_eq!(pack::record(instance).await.unwrap(), None);
    assert!(!instance.join("mods/lithium.jar").exists());
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Install
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn pack_file_that_is_gone_is_reported_unless_its_release_is_installed() {
    let (installer, site, root, _) = pack_file_installer("installer-pack-file-gone", "1.0.0").await;
    let source = pack(&site);
    let instance = installer.instance.folder().to_owned();
    let kept = std::fs::read(instance.join("pack.mrpack")).unwrap();
    std::fs::remove_file(instance.join("pack.mrpack")).unwrap();

    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::PackFileGone)
    ));
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        PackState {
            action: PackAction::Install,
            installed: None,
            latest: None,
            kept: false,
            behind: false,
            game: None,
        }
    );
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NotInstalled)
    ));

    std::fs::write(instance.join("pack.mrpack"), kept).unwrap();
    installer.modpack().install(&source).await.unwrap();
    std::fs::remove_file(instance.join("pack.mrpack")).unwrap();

    installer.modpack().install(&source).await.unwrap();

    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        pack_file_state(PackAction::Play, Some("1.0.0"), None)
    );
    assert!(installer.profile().await.is_ok());
    std::fs::remove_file(instance.join("mods/lithium.jar")).unwrap();
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::PackFileGone)
    ));
    assert!(matches!(
        installer.modpack().repair(&source).await,
        Err(InstallError::PackFileGone)
    ));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn pack_file_with_fabric_installs_the_loader_and_starts_through_knot() {
    let (installers, site, root, _) = installers("installer-pack-file-fabric").await;
    fabric::tests::publish(&site, "0.16.5", "1.21.1");
    let origin = Origin::Modrinth {
        project_id: None,
        version_id: None,
    };
    let instance = Instances::new(&root, Channel::Dev)
        .create_pack("Fabric Pack", origin, None)
        .await
        .unwrap();
    let files = vec![mrpack::tests::file_entry(
        &site,
        &mrpack::tests::FILES[0],
        Some(json!({ "client": "optional", "server": "unsupported" })),
    )];
    let dependencies = mrpack::tests::dependencies("1.21.1", Some(("fabric-loader", "0.16.5")));
    let index = mrpack::tests::index_json("2.0.0", dependencies, files);
    std::fs::write(
        instance.folder().join("pack.mrpack"),
        mrpack::tests::pack_file(&index, &[]),
    )
    .unwrap();
    let installer = installers.new_for(&instance);
    let source = pack(&site);

    installer.modpack().install(&source).await.unwrap();

    assert!(instance.folder().join("mods/sodium.jar").is_file());
    let state = installer.versions().installed_state().await.unwrap();
    assert_eq!(state.action, PackAction::Play);
    assert_eq!(state.game.unwrap().loader, Some(LoaderKind::Fabric));
    let profile = installer.profile().await.unwrap();
    assert_eq!(
        profile.main_class,
        "net.fabricmc.loader.impl.launch.knot.KnotClient"
    );
    assert_eq!(asked(&source), 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn pack_file_instance_lists_its_files_as_the_packs_and_switches_them_without_a_choice() {
    let (installer, site, root, _) =
        pack_file_installer("installer-pack-file-contents", "1.0.0").await;
    let source = pack(&site);
    let instance = installer.instance.folder().to_owned();
    installer.modpack().install(&source).await.unwrap();
    std::fs::write(instance.join("mods/own.jar"), b"the player's own").unwrap();

    let contents = installer
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();

    let origins: Vec<_> = contents
        .items
        .iter()
        .map(|item| (item.entry.path.as_str(), item.entry.origin.clone()))
        .collect();
    let of_pack = ContentOrigin::Pack {
        file_id: None,
        project_id: None,
        source: None,
        replaced_by: None,
        matched: None,
    };
    assert_eq!(
        origins,
        [
            ("mods/lithium.jar", of_pack.clone()),
            ("mods/own.jar", ContentOrigin::ByHand),
            ("mods/sodium.jar", of_pack.clone()),
            ("resourcepacks/faithful.zip", of_pack),
        ]
    );
    assert!(!contents.stale);
    assert_eq!(asked(&source), 0, "the app is not asked to place the files");

    installer
        .manage()
        .content_switch("mods/lithium.jar", false)
        .await
        .unwrap();
    assert!(instance.join("mods/lithium.jar.disabled").is_file());
    assert!(!instance.join("added.json").exists());
    installer.modpack().install(&source).await.unwrap();
    assert!(instance.join("mods/lithium.jar.disabled").is_file());

    let refused = installer
        .manage()
        .content_remove(&["mods/sodium.jar".to_owned()])
        .await;
    assert!(
        matches!(&refused, Err(InstallError::PackFile(name)) if name == "sodium.jar"),
        "{refused:?}"
    );
    assert!(instance.join("mods/sodium.jar").is_file());
    installer
        .manage()
        .content_remove(&["mods/own.jar".to_owned()])
        .await
        .unwrap();
    assert!(!instance.join("mods/own.jar").exists());
    let _ = std::fs::remove_dir_all(&root);
}

const PACK_VERSION_ON_MODRINTH: &str = r#"{"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"packVers","project_id":"1KVo5zza","name":"FO 1.0.0","version_number":"1.0.0","changelog":null,"date_published":null,"downloads":1,"version_type":"release","files":[],"dependencies":[]}"#;
const PACK_PROJECT_ON_MODRINTH: &str = r#"{"id":"1KVo5zza","slug":"fabulously-optimized","project_type":"modpack","title":" FO on Modrinth ","description":"Fast","icon_url":"https://cdn.modrinth.com/data/1KVo5zza/icon.png","categories":[],"gallery":[]}"#;

#[tokio::test]
async fn pack_file_is_imported_as_an_instance_named_by_modrinth_or_by_its_index() {
    let (installers, site, root, _) = installers("installer-import").await;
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
    let _ = std::fs::remove_dir_all(&root);
}

/// A CurseForge pack zip of `files` as release `version`, as a zip of `pack::tests::publish_pack` lists them, written into `folder` under the name the instance keeps it by.
fn write_pack_zip(folder: &Path, version: &str, files: &[Listed]) -> Vec<u8> {
    let mut manifest = pack::tests::manifest_of("1.21.1", &format!("neoforge-{VERSION}"), files);
    manifest["version"] = json!(version);
    let zip = pack::tests::zip_of(&manifest, OVERRIDES);
    std::fs::create_dir_all(folder).unwrap();
    std::fs::write(folder.join("pack.zip"), &zip).unwrap();
    zip
}

/// The installer of an instance of a CurseForge modpack that is not the app's, with a pack zip of `files` as release `version`, and the app that resolves them.
async fn curseforge_pack_installer(
    test: &str,
    version: &str,
    files: &[Listed],
) -> (Installer, FakeSource, Site, PathBuf) {
    let (installers, site, root, _) = installers(test).await;
    let source = publish_pack(
        &site,
        "1.21.1",
        &format!("neoforge-{VERSION}"),
        files,
        OVERRIDES,
    );
    let origin = Origin::Curseforge {
        project_id: Some("995001".into()),
        file_id: Some("9010443".into()),
    };
    let instance = Instances::new(&root, Channel::Dev)
        .create_pack("Createrington Pack", origin, None)
        .await
        .unwrap();
    write_pack_zip(instance.folder(), version, files);
    (installers.new_for(&instance), source, site, root)
}

#[tokio::test]
async fn the_newest_version_of_a_pack_is_asked_for_once_a_minute_per_game() {
    let (installers, site, root, _) =
        installers_remembering("installer-cf-pack-newest-kept", LATEST_FRESH_FOR).await;
    let source = publish_pack(
        &site,
        "1.21.1",
        &format!("neoforge-{VERSION}"),
        &MODS,
        OVERRIDES,
    );
    let origin = Origin::Curseforge {
        project_id: Some("995001".into()),
        file_id: Some("9010443".into()),
    };
    let instance = Instances::new(&root, Channel::Dev)
        .create_pack("Createrington Pack", origin, None)
        .await
        .unwrap();
    let zip = write_pack_zip(instance.folder(), "2.0.0", &MODS);
    let installer = installers.new_for(&instance);
    site.page("/packs/old.zip", &zip);
    *source.versions.lock().unwrap() = vec![PackFile {
        project_id: 995001,
        file_id: 9_010_443,
        file_name: "pack-2.0.0.zip".into(),
        size: zip.len() as u64,
        sha1: Sha1::of(&zip).to_string(),
        folder: PackFolder::Mods,
        source: Some(PackFileSource::Curseforge),
        url: Some(site.url("/packs/old.zip")),
        page_url: None,
        project: None,
    }];
    let game = GameVersion::parse("1.21.1", Some(&format!("neoforge-{VERSION}"))).unwrap();
    let asked = || source.asked.load(std::sync::atomic::Ordering::SeqCst);

    let versions = installers
        .of(&instance)
        .versions()
        .pack_versions(&source, ContentPage::default())
        .await
        .unwrap();
    assert_eq!(versions.newest.as_deref(), Some("9010443"));
    assert_eq!(asked(), 1, "the first page names the newest version itself");
    let newest = installer
        .versions()
        .newest_pack_version(&source, &game)
        .await
        .unwrap();
    assert_eq!(newest.map(|file| file.id), Some("9010443".to_owned()));
    assert_eq!(asked(), 1, "what the page said is kept for the next check");

    let other_game = GameVersion::parse("1.20.1", Some(&format!("neoforge-{VERSION}"))).unwrap();
    source.slow.store(true, std::sync::atomic::Ordering::SeqCst);
    let (first, second) = tokio::join!(
        installer
            .versions()
            .newest_pack_version(&source, &other_game),
        installer
            .versions()
            .newest_pack_version(&source, &other_game)
    );
    source
        .slow
        .store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(first.unwrap(), None, "nothing fits the other game");
    assert_eq!(second.unwrap(), None);
    assert_eq!(asked(), 2, "two askers at once share one listing");
    installer
        .versions()
        .newest_pack_version(&source, &other_game)
        .await
        .unwrap();
    assert_eq!(asked(), 2, "an answer that nothing fits is kept too");
}

#[tokio::test]
async fn curseforge_pack_instance_follows_the_newest_file_the_app_lists_and_keeps_the_players_files(
) {
    let (installer, source, site, root) =
        curseforge_pack_installer("installer-cf-pack-update", "2.0.0", &MODS).await;
    publish_versions(
        &site,
        &[
            version(&site, "1.21.1", ASSETS),
            version(&site, "1.19", &[]),
        ],
    );
    let folder = installer.instance.folder().to_owned();
    installer.modpack().install(&source).await.unwrap();
    std::fs::write(folder.join("mods/own.jar"), b"the player's own").unwrap();
    let old = std::fs::read(folder.join("pack.zip")).unwrap();
    let fewer = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed {
            folder: PackFolder::Shaderpacks,
            ..Listed::new(14, "shader.zip", b"shader")
        },
    ];
    let newer = write_pack_zip(&root.join("newer"), "2.1.0", &fewer);
    site.page("/packs/old.zip", &old);
    site.page("/packs/newer.zip", &newer);
    let listed = |file_id: u64, name: &str, page: &str, zip: &[u8]| PackFile {
        project_id: 995001,
        file_id,
        file_name: name.to_owned(),
        size: zip.len() as u64,
        sha1: Sha1::of(zip).to_string(),
        folder: PackFolder::Mods,
        source: Some(PackFileSource::Curseforge),
        url: Some(site.url(page)),
        page_url: None,
        project: None,
    };
    *source.versions.lock().unwrap() = vec![
        listed(9_010_500, "pack-2.1.0.zip", "/packs/newer.zip", &newer),
        listed(9_010_443, "pack-2.0.0.zip", "/packs/old.zip", &old),
    ];
    let expected = |action: PackAction, installed: &str, behind: bool| PackState {
        action,
        installed: Some(installed.into()),
        latest: Some("pack-2.1.0.zip".into()),
        kept: false,
        behind,
        game: Some(ReleaseGame {
            minecraft_version: "1.21.1".into(),
            loader: Some(LoaderKind::NeoForge),
            loader_version: Some("21.1.249".into()),
        }),
    };
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, "2.0.0", true)
    );
    let read = |path: &str| std::fs::read(folder.join(path)).unwrap();

    installer.modpack().install(&source).await.unwrap();

    assert_eq!(
        read("pack.zip"),
        old,
        "an install keeps the version the instance holds"
    );
    assert!(folder.join("resourcepacks/faithful.zip").is_file());

    installer.modpack().install_newest(&source).await.unwrap();

    assert_eq!(read("mods/create.jar"), b"create mod");
    assert_eq!(read("shaderpacks/shader.zip"), b"shader");
    assert_eq!(read("mods/own.jar"), b"the player's own");
    assert!(!folder.join("resourcepacks/faithful.zip").exists());
    assert!(!folder.join("mods/optional.jar.disabled").exists());
    assert_eq!(read("pack.zip"), newer, "the zip is the newest file's");
    let record = pack::record(&folder).await.unwrap().unwrap();
    assert_eq!(record.version, "2.1.0");
    assert_eq!(pack::tests::file_ids(&record), [11, 14]);
    let found = installer
        .shared
        .instances
        .find(&installer.instance.id)
        .await
        .unwrap();
    assert_eq!(
        found.origin,
        Origin::Curseforge {
            project_id: Some("995001".into()),
            file_id: Some("9010500".into()),
        }
    );
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, "2.1.0", false)
    );

    installer
        .modpack()
        .install_release(&source, "9010443")
        .await
        .unwrap();

    assert_eq!(read("resourcepacks/faithful.zip"), b"textures");
    assert_eq!(read("mods/own.jar"), b"the player's own");
    let record = pack::record(&folder).await.unwrap().unwrap();
    assert_eq!(record.version, "2.0.0");
    assert!(record.kept);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, "2.0.0", true)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn curseforge_pack_zip_instance_installs_its_files_through_the_app_and_starts() {
    let (installer, source, site, root) =
        curseforge_pack_installer("installer-cf-pack", "2.0.0", &MODS).await;
    let folder = installer.instance.folder().to_owned();
    let expected = |action: PackAction, installed: Option<&str>| PackState {
        action,
        installed: installed.map(str::to_owned),
        latest: Some("2.0.0".into()),
        kept: false,
        behind: false,
        game: Some(ReleaseGame {
            minecraft_version: "1.21.1".into(),
            loader: Some(LoaderKind::NeoForge),
            loader_version: Some("21.1.249".into()),
        }),
    };
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Install, None)
    );
    assert_eq!(asked(&source), 0, "the state needs nobody");

    let outcome = installer.modpack().install(&source).await.unwrap();

    assert_eq!(outcome, InstallOutcome::default());
    let read = |path: &str| std::fs::read(folder.join(path)).unwrap();
    assert_eq!(read("mods/create.jar"), b"create mod");
    assert!(folder.join("mods/optional.jar.disabled").is_file());
    assert_eq!(read("resourcepacks/faithful.zip"), b"textures");
    assert_eq!(read("shaderpacks/shader.zip"), b"shader");
    assert_eq!(read("config/create.toml"), b"pack settings");
    assert!(
        folder.join("manifest.json").is_file(),
        "the pack's menus read the manifest from the game folder"
    );
    assert!(folder.join("pack.zip").is_file(), "the zip stays");
    let record = pack::record(&folder).await.unwrap().unwrap();
    assert_eq!(record.version, "2.0.0");
    assert_eq!(record.zip_file_id, None);
    assert_eq!(record.loader, format!("neoforge-{VERSION}"));
    assert_eq!(pack::tests::file_ids(&record), [11, 12, 13, 14]);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, Some("2.0.0"))
    );
    assert!(
        source.slugs.lock().unwrap().is_empty(),
        "the app's pack endpoints are for its own packs"
    );
    assert_eq!(
        asked(&source),
        2,
        "the files in one question, their projects in another"
    );
    assert!(installer.profile().await.is_ok());

    installer.modpack().install(&source).await.unwrap();
    assert_eq!(asked(&source), 2, "a complete release asks nothing again");
    assert!(site
        .requests()
        .iter()
        .all(|request| !request.contains("/version_files")));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn curseforge_pack_zip_stops_before_a_blocked_file_and_names_its_page_and_folder() {
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed {
            served: false,
            ..Listed::new(21, "blocked.jar", b"blocked mod")
        },
    ];
    let (installer, source, _, root) =
        curseforge_pack_installer("installer-cf-pack-manual", "1.0.0", &files).await;
    let folder = installer.instance.folder().to_owned();

    let held = installer.modpack().install(&source).await;

    let Err(InstallError::ManualFiles(manual)) = &held else {
        panic!("{held:?}");
    };
    assert_eq!(manual.len(), 1);
    assert_eq!(manual[0].name, "blocked.jar");
    assert_eq!(
        manual[0].page_url.as_deref(),
        Some("https://www.curseforge.com/files/21")
    );
    assert_eq!(manual[0].folder, PackFolder::Mods);
    assert!(folder.join("pack.new/mods/create.jar").is_file());
    assert_eq!(pack::record(&folder).await.unwrap(), None);

    std::fs::create_dir_all(folder.join("mods")).unwrap();
    std::fs::write(folder.join("mods/blocked.jar"), b"blocked mod").unwrap();
    installer.modpack().install(&source).await.unwrap();

    assert_eq!(
        std::fs::read(folder.join("mods/create.jar")).unwrap(),
        b"create mod"
    );
    let record = pack::record(&folder).await.unwrap().unwrap();
    assert_eq!(pack::tests::file_ids(&record), [11, 21]);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn curseforge_pack_zip_that_lists_a_file_nobody_places_names_it_and_installs_nothing() {
    let (installers, site, root, _) = installers("installer-cf-pack-gone").await;
    let served = [Listed::new(11, "create.jar", b"create mod")];
    let source = publish_pack(
        &site,
        "1.21.1",
        &format!("neoforge-{VERSION}"),
        &served,
        OVERRIDES,
    );
    let origin = Origin::Curseforge {
        project_id: None,
        file_id: None,
    };
    let instance = Instances::new(&root, Channel::Dev)
        .create_pack("Old Export", origin, None)
        .await
        .unwrap();
    let listed = [
        served[0],
        Listed::new(99, "gone.jar", b"removed from curseforge"),
        Listed {
            required: false,
            ..Listed::new(98, "gone-optional.jar", b"removed too")
        },
    ];
    write_pack_zip(instance.folder(), "1.0.0", &listed);
    let installer = installers.new_for(&instance);

    let refused = installer.modpack().install(&source).await;

    assert!(
        matches!(&refused, Err(InstallError::PackFilesUnresolved(ids)) if ids == &["file 99"]),
        "{refused:?}"
    );
    assert!(!instance.folder().join("mods").exists());
    assert_eq!(pack::record(instance.folder()).await.unwrap(), None);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn file_curseforge_blocks_comes_from_modrinth_when_it_has_the_same_bytes() {
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed {
            served: false,
            ..Listed::new(21, "blocked.jar", b"blocked mod")
        },
    ];
    let (installer, source, site, root) =
        curseforge_pack_installer("installer-cf-pack-mirror", "1.0.0", &files).await;
    let folder = installer.instance.folder().to_owned();
    let sha1 = Sha1::of(b"blocked mod").to_string();
    site.page("/mirror/blocked.jar", b"blocked mod");
    site.page(
        "/version_files",
        format!(
            r#"{{"{sha1}":{{"id":"mirrorV1","project_id":"mirrorP1","name":"Blocked 1.0","version_number":"1.0","version_type":"release","game_versions":["1.21.1"],"loaders":["neoforge"],"files":[{{"hashes":{{"sha1":"{sha1}"}},"url":"{}","filename":"blocked.jar","primary":true,"size":11}}],"dependencies":[]}}}}"#,
            site.url("/mirror/blocked.jar")
        )
        .as_bytes(),
    );
    site.page(
        "/search",
        br#"{"hits":[{"project_id":"mirrorP1","project_type":"mod","slug":"blocked","author":"someone","title":"Blocked","description":"","categories":["neoforge"],"downloads":1,"icon_url":null}],"offset":0,"limit":1,"total_hits":1}"#,
    );

    installer.modpack().install(&source).await.unwrap();

    assert_eq!(
        std::fs::read(folder.join("mods/blocked.jar")).unwrap(),
        b"blocked mod"
    );
    let record = pack::record(&folder).await.unwrap().unwrap();
    let blocked = record
        .files
        .iter()
        .find(|file| file.file_id == Some(21))
        .unwrap();
    assert_eq!(blocked.source, Some(PackFileSource::Modrinth));
    assert!(site
        .requests()
        .iter()
        .any(|request| request.starts_with("/version_files")));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn curseforge_pack_zip_is_imported_as_an_instance_named_by_curseforge_or_by_its_manifest() {
    let (installers, site, root, _) = installers("installer-cf-import").await;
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
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn curseforge_pack_version_is_added_from_its_zip_or_refused_when_its_author_blocks_it() {
    let (installers, site, root, _) = installers("installer-cf-add").await;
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
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn pack_file_of_an_added_version_is_a_run_of_the_new_instance_and_can_be_cancelled() {
    let (installers, site, root, _) = installers("installer-add-pack-run").await;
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
    site.page("/version/packVers", &serde_json::to_vec(&fitting).unwrap());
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
        () = until(|| !installers.running().is_empty()) => {}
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
    site.page("/version/notPack0", &serde_json::to_vec(&wrong).unwrap());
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
    let _ = std::fs::remove_dir_all(&root);
}

const PACK_SEARCH_ON_MODRINTH: &str = r#"{"hits":[
        {"project_id":"1KVo5zza","project_type":"modpack","slug":"fabulously-optimized","author":"robotkoer","title":"Fabulously Optimized","description":"Fast","categories":["fabric","optimization"],"downloads":5,"icon_url":null},
        {"project_id":"AANobbMI","project_type":"mod","slug":"sodium","author":"jellysquid3","title":"Sodium","description":"","categories":[],"downloads":1,"icon_url":null}
    ],"offset":0,"limit":20,"total_hits":2}"#;

fn pack_version_on_modrinth(
    site: &Site,
    id: &str,
    loader: &str,
    minecraft: &str,
    pack: &[u8],
) -> serde_json::Value {
    pack_version_at(site, id, loader, minecraft, "/files/fo.mrpack", pack)
}

/// A Modrinth version of the pack project whose file is `pack`, served at `page`.
fn pack_version_at(
    site: &Site,
    id: &str,
    loader: &str,
    minecraft: &str,
    page: &str,
    pack: &[u8],
) -> serde_json::Value {
    let name = page.rsplit('/').next().unwrap();
    json!({
        "game_versions": [minecraft], "loaders": [loader], "id": id, "project_id": "1KVo5zza",
        "name": format!("FO {id}"), "version_number": id, "changelog": null, "date_published": null,
        "downloads": 1, "version_type": "release",
        "files": [{"hashes": {"sha1": Sha1::of(pack).to_string()}, "url": site.url(page), "filename": name, "primary": true, "size": pack.len()}],
        "dependencies": []
    })
}

#[tokio::test]
async fn pack_file_instance_follows_the_newest_version_on_modrinth_and_keeps_the_players_files() {
    let (installer, site, root, _) =
        pack_file_installer("installer-pack-file-newest", "1.0.0").await;
    publish_versions(
        &site,
        &[
            version(&site, "1.21.1", ASSETS),
            version(&site, "1.19", &[]),
        ],
    );
    let source = pack(&site);
    let instance = installer.instance.folder().to_owned();
    let old = std::fs::read(instance.join("pack.mrpack")).unwrap();
    let iris = mrpack::tests::Shipped {
        path: "mods/iris.jar",
        contents: b"iris mod",
        page: "/pack/iris.jar",
    };
    let files = vec![
        mrpack::tests::file_entry(&site, &mrpack::tests::FILES[0], None),
        mrpack::tests::file_entry(&site, &iris, None),
    ];
    let dependencies = || mrpack::tests::dependencies("1.21.1", Some(("neoforge", "21.1.249")));
    let newer = mrpack::tests::pack_file(
        &mrpack::tests::index_json("1.1.0", dependencies(), files),
        &[("overrides/config/sodium.toml", b"newer settings")],
    );
    site.page("/files/fo.mrpack", &old);
    site.page("/files/fo-new.mrpack", &newer);
    let fabric = pack_version_at(
        &site,
        "fabVers0",
        "fabric",
        "1.21.1",
        "/files/fo-new.mrpack",
        &newer,
    );
    let newest = pack_version_at(
        &site,
        "newVers0",
        "neoforge",
        "1.21.1",
        "/files/fo-new.mrpack",
        &newer,
    );
    let held = pack_version_on_modrinth(&site, "packVers", "neoforge", "1.21.1", &old);
    site.page("/project/1KVo5zza", PACK_PROJECT_ON_MODRINTH.as_bytes());
    site.page(
        "/project/1KVo5zza/version",
        &serde_json::to_vec(&json!([fabric, newest, held])).unwrap(),
    );
    site.page("/version/newVers0", &serde_json::to_vec(&newest).unwrap());
    site.page("/version/packVers", &serde_json::to_vec(&held).unwrap());
    let expected = |action: PackAction, installed: &str, behind: bool| PackState {
        behind,
        ..pack_file_state(action, Some(installed), Some("newVers0"))
    };

    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        pack_file_state(PackAction::Install, None, Some("1.0.0")),
        "the version the instance was made with is installed first"
    );
    installer.modpack().install(&source).await.unwrap();
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("mods/lithium.jar"), b"lithium mod");
    std::fs::write(instance.join("mods/own.jar"), b"the player's own").unwrap();
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, "1.0.0", true),
        "the Fabric version is not for this instance, the NeoForge one is the newer version"
    );
    let requests = site.requests().len();

    installer.modpack().install(&source).await.unwrap();

    assert_eq!(
        site.requests().len(),
        requests,
        "an install asks nobody and keeps the version the instance holds"
    );
    assert_eq!(read("mods/lithium.jar"), b"lithium mod");
    assert_eq!(read("pack.mrpack"), old);

    installer.modpack().install_newest(&source).await.unwrap();

    assert_eq!(read("mods/iris.jar"), b"iris mod");
    assert_eq!(read("mods/sodium.jar"), b"sodium mod");
    assert_eq!(read("mods/own.jar"), b"the player's own");
    assert_eq!(read("config/sodium.toml"), b"newer settings");
    assert_eq!(read("options.txt"), b"pack options");
    assert!(!instance.join("mods/lithium.jar").exists());
    assert!(!instance.join("resourcepacks/faithful.zip").exists());
    assert_eq!(
        read("pack.mrpack"),
        newer,
        "the pack file is the newest version's"
    );
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.1.0");
    assert!(!record.kept);
    let held_now = |id: &str| Origin::Modrinth {
        project_id: Some("1KVo5zza".into()),
        version_id: Some(id.into()),
    };
    let found = installer
        .shared
        .instances
        .find(&installer.instance.id)
        .await
        .unwrap();
    assert_eq!(found.origin, held_now("newVers0"));
    let listed = installer
        .versions()
        .pack_versions(&source, ContentPage::default())
        .await
        .unwrap();
    assert_eq!(
        listed.held.as_deref(),
        Some("newVers0"),
        "the list marks the version the instance holds now, not the one its installer was made with"
    );
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, "1.1.0", false)
    );
    let history = installer.shared.history.entries().await.unwrap();
    assert_eq!(history[0].item.action, DownloadAction::Update);
    assert_eq!(history[0].item.file, "fo-new.mrpack");

    installer
        .modpack()
        .install_release(&source, "packVers")
        .await
        .unwrap();

    assert_eq!(read("mods/lithium.jar"), b"lithium mod");
    assert!(!instance.join("mods/iris.jar").exists());
    assert_eq!(read("mods/own.jar"), b"the player's own");
    assert_eq!(read("pack.mrpack"), old);
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.0.0");
    assert!(record.kept, "a version picked over the newest is kept");
    let found = installer
        .shared
        .instances
        .find(&installer.instance.id)
        .await
        .unwrap();
    assert_eq!(found.origin, held_now("packVers"));
    let listed = installer
        .versions()
        .pack_versions(&source, ContentPage::default())
        .await
        .unwrap();
    assert_eq!(listed.held.as_deref(), Some("packVers"));
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, "1.0.0", true)
    );
    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert!(
        !site
            .requests()
            .split_off(requests)
            .contains(&"/files/fo-new.mrpack".to_owned()),
        "a kept release is not updated"
    );
    assert_eq!(
        pack::record(&instance).await.unwrap().unwrap().version,
        "1.0.0"
    );

    installer.modpack().install_newest(&source).await.unwrap();

    let record = pack::record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.1.0");
    assert!(!record.kept);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, "1.1.0", false)
    );
    assert!(matches!(
        installer
            .modpack()
            .install_release(&source, "notPack0")
            .await,
        Err(InstallError::ContentNotFound(ProjectSource::Modrinth))
    ));

    let same_files = vec![
        mrpack::tests::file_entry(&site, &mrpack::tests::FILES[0], None),
        mrpack::tests::file_entry(&site, &mrpack::tests::FILES[1], None),
    ];
    let same = mrpack::tests::pack_file(
        &mrpack::tests::index_json("1.1.0", dependencies(), same_files),
        &[],
    );
    site.page("/files/fo-same.mrpack", &same);
    let same_version = pack_version_at(
        &site,
        "sameVers",
        "neoforge",
        "1.21.1",
        "/files/fo-same.mrpack",
        &same,
    );
    site.page(
        "/version/sameVers",
        &serde_json::to_vec(&same_version).unwrap(),
    );
    installer
        .modpack()
        .install_release(&source, "sameVers")
        .await
        .unwrap();
    assert_eq!(
        read("mods/lithium.jar"),
        b"lithium mod",
        "a swapped pack is installed although it names the same version"
    );
    assert!(!instance.join("mods/iris.jar").exists());
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.1.0");
    assert!(record.kept);
    let found = installer
        .shared
        .instances
        .find(&installer.instance.id)
        .await
        .unwrap();
    assert_eq!(found.origin, held_now("sameVers"));

    site.page("/files/not-a-pack.mrpack", b"not a zip");
    let broken = pack_version_at(
        &site,
        "brokenV0",
        "neoforge",
        "1.21.1",
        "/files/not-a-pack.mrpack",
        b"not a zip",
    );
    site.page("/version/brokenV0", &serde_json::to_vec(&broken).unwrap());
    assert!(matches!(
        installer
            .modpack()
            .install_release(&source, "brokenV0")
            .await,
        Err(InstallError::NotAPack)
    ));
    assert_eq!(read("pack.mrpack"), same, "the kept file stays");
    assert!(!instance.join("pack.mrpack.new").exists());
    let found = installer
        .shared
        .instances
        .find(&installer.instance.id)
        .await
        .unwrap();
    assert_eq!(found.origin, held_now("sameVers"));

    let ancient = pack_version_at(
        &site,
        "oldVers0",
        "quilt",
        "1.18.2",
        "/files/fo.mrpack",
        &old,
    );
    site.page("/version/oldVers0", &serde_json::to_vec(&ancient).unwrap());
    assert!(matches!(
        installer
            .modpack()
            .install_release(&source, "oldVers0")
            .await,
        Err(InstallError::PackUnfit)
    ));
    site.page("/version/fabVers0", &serde_json::to_vec(&fabric).unwrap());
    assert!(matches!(
        installer
            .modpack()
            .install_release(&source, "fabVers0")
            .await,
        Err(InstallError::PackForAnotherGame)
    ));
    assert_eq!(read("pack.mrpack"), same);

    std::fs::write(instance.join("pack.mrpack.new"), &newer).unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(
        read("pack.mrpack"),
        newer,
        "a file left by an earlier run is taken"
    );
    assert!(!instance.join("pack.mrpack.new").exists());
    assert_eq!(read("mods/iris.jar"), b"iris mod");
    assert!(!instance.join("mods/lithium.jar").exists());
    assert_eq!(
        asked(&source),
        0,
        "the app is not asked about a Modrinth pack"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn pack_swap_stops_before_the_rename_when_the_instance_file_cannot_be_read() {
    let (installer, site, root, _) =
        pack_file_installer("installer-pack-file-unreadable-instance", "1.0.0").await;
    let instance = installer.instance.folder().to_owned();
    let kept = instance.join("pack.mrpack");
    let old = std::fs::read(&kept).unwrap();
    let files = vec![mrpack::tests::file_entry(
        &site,
        &mrpack::tests::FILES[0],
        None,
    )];
    let dependencies = mrpack::tests::dependencies("1.21.1", Some(("neoforge", "21.1.249")));
    let newer = mrpack::tests::pack_file(
        &mrpack::tests::index_json("1.1.0", dependencies, files),
        &[],
    );
    site.page("/files/fo-new.mrpack", &newer);
    let newest = pack_version_at(
        &site,
        "newVers0",
        "neoforge",
        "1.21.1",
        "/files/fo-new.mrpack",
        &newer,
    );
    site.page("/version/newVers0", &serde_json::to_vec(&newest).unwrap());
    let file = installer
        .shared
        .sites
        .modrinth
        .file("newVers0")
        .await
        .unwrap();
    let instance_file = instance.join("instance.json");
    let written = std::fs::read(&instance_file).unwrap();
    std::fs::remove_file(&instance_file).unwrap();
    std::fs::create_dir(&instance_file).unwrap();

    let refused = installer.versions().fetch_pack_file(&file).await;

    assert!(matches!(refused, Err(InstallError::Disk(_))), "{refused:?}");
    assert_eq!(
        std::fs::read(&kept).unwrap(),
        old,
        "the kept pack file stays"
    );
    assert!(
        !pack::incoming_pack_file(&kept).exists(),
        "the downloaded file is not left for the next run to take"
    );

    std::fs::remove_dir(&instance_file).unwrap();
    std::fs::write(&instance_file, &written).unwrap();
    installer.versions().fetch_pack_file(&file).await.unwrap();

    assert_eq!(std::fs::read(&kept).unwrap(), newer);
    let found = installer
        .shared
        .instances
        .find(&installer.instance.id)
        .await
        .unwrap();
    assert_eq!(found.origin.pack_version_id(), Some("newVers0"));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn packs_are_searched_within_the_fit_and_a_version_becomes_an_instance_from_its_downloaded_file(
) {
    let (installers, site, root, _) = installers("installer-add-pack").await;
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
        &serde_json::to_vec(&json!([fitting, old, fabric])).unwrap(),
    );
    site.page("/version/packVers", &serde_json::to_vec(&fitting).unwrap());
    site.page("/version/oldVers0", &serde_json::to_vec(&old).unwrap());
    let modrinth = Modrinth::at(&site.url("")).unwrap();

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
    let searches = || {
        site.requests()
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

    assert!(matches!(
        installers
            .catalog()
            .add_pack_version(&modrinth, "oldVers0")
            .await,
        Err(InstallError::PackUnfit)
    ));
    let before = site.requests().len();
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
    let asked: Vec<String> = site.requests().split_off(before);
    assert!(
        asked.iter().any(|page| page == "/files/fo.mrpack"),
        "{asked:?}"
    );
    assert!(
        !asked.iter().any(|page| page.starts_with("/version_file/")),
        "the version is known, the file's hash is not looked up: {asked:?}"
    );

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
    let _ = std::fs::remove_dir_all(&root);
}

fn files_in(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        for entry in std::fs::read_dir(next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let name = path.strip_prefix(folder).unwrap().to_owned();
                files.push((name, std::fs::read(&path).unwrap()));
            }
        }
    }
    files.sort();
    files
}

#[tokio::test]
async fn install_from_before_there_were_instances_is_started_without_a_download() {
    let (installers, site, root, _) = installers("installer-adopted").await;
    let source = pack(&site);
    let before = first_instance(&root).await;
    installers
        .of(&before)
        .modpack()
        .install(&source)
        .await
        .unwrap();
    std::fs::remove_file(before.folder().join("instance.json")).unwrap();
    let kept = files_in(before.folder());

    let adopted = first_instance(&root).await;

    assert_eq!(adopted.folder(), before.folder());
    assert_ne!(adopted.id, before.id);
    let installer = installers.of(&adopted);
    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    assert!(installer.profile().await.is_ok());
    let mut now = files_in(adopted.folder());
    now.retain(|(name, _)| name != Path::new("instance.json"));
    assert_eq!(now, kept);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn two_instances_in_one_data_folder_do_not_touch_each_other() {
    let (installers, site, root, _) = installers("installer-two").await;
    let source = pack(&site);
    let first = first_instance(&root).await;
    let second = another_instance(&root, "Createrington").await;
    assert_eq!(second.folder(), root.join("instances/Createrington"));

    installers
        .of(&first)
        .modpack()
        .install(&source)
        .await
        .unwrap();

    assert!(first.folder().join("mods/create.jar").is_file());
    assert_eq!(std::fs::read_dir(second.folder()).unwrap().count(), 1);
    let untouched = installers.of(&second);
    assert_eq!(
        untouched.versions().installed_state().await.unwrap().action,
        PackAction::Install
    );
    assert!(matches!(
        untouched.profile().await,
        Err(InstallError::NotInstalled)
    ));

    std::fs::write(first.folder().join("mods/own.jar"), b"the player's own").unwrap();
    let before = files_in(first.folder());
    let requests = site.requests().len();
    installers
        .of(&second)
        .modpack()
        .install(&source)
        .await
        .unwrap();

    let asked = site.requests().split_off(requests);
    assert!(
        asked
            .iter()
            .all(|page| page.starts_with("/files/") || page == "/pack/pack.zip"),
        "{asked:?}"
    );
    assert!(second.folder().join("mods/create.jar").is_file());
    assert!(!second.folder().join("mods/own.jar").exists());
    assert_eq!(files_in(first.folder()), before);

    let kept = files_in(second.folder());
    installers.remove(&first).await.unwrap();

    assert!(!first.folder().exists());
    assert_eq!(files_in(second.folder()), kept);
    let requests = site.requests().len();
    installers
        .of(&second)
        .modpack()
        .install(&source)
        .await
        .unwrap();
    assert_eq!(site.requests().len(), requests);
    assert!(installers.of(&second).profile().await.is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn two_instances_install_at_the_same_time_and_one_is_cancelled_alone() {
    let (installers, site, root, _) = installers("installer-two-running").await;
    let source = pack(&site);
    let first = first_instance(&root).await;
    let second = another_instance(&root, "Second").await;
    let (one, other) = (installers.of(&first), installers.of(&second));
    let asked_for = |page: &str| {
        let requests = site.requests();
        requests.iter().filter(|request| *request == page).count()
    };
    site.hold("/files/13");

    let (stopped, finished, ()) = tokio::join!(
        one.modpack().install(&source),
        other.modpack().install(&source),
        async {
            until(|| asked_for("/files/13") == 2).await;
            for id in [&first.id, &second.id] {
                let status = installers.status(id);
                assert!(status.running);
                assert_eq!(status.waiting, None);
                assert_eq!(status.step, Some(Step::Pack));
            }
            assert!(installers.cancel(&first.id));
            until(|| !installers.status(&first.id).running).await;
            assert!(installers.status(&second.id).running);
            site.release("/files/13");
        }
    );

    assert!(matches!(stopped, Err(InstallError::Cancelled)));
    finished.unwrap();
    assert!(!first.folder().join("mods").exists());
    assert!(matches!(
        one.profile().await,
        Err(InstallError::NotInstalled)
    ));
    assert!(second.folder().join("mods/create.jar").is_file());
    assert!(other.profile().await.is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn an_instance_keeps_its_installer_until_it_is_removed() {
    let (installers, site, root, _) = installers("installer-of").await;
    let source = pack(&site);
    let instance = first_instance(&root).await;
    let other = another_instance(&root, "Other").await;
    assert_eq!(installers.status(&instance.id), idle(0, 0));
    assert!(!installers.cancel(&instance.id));

    let installer = installers.of(&instance);
    assert!(Arc::ptr_eq(&installer, &installers.of(&instance)));
    assert!(!Arc::ptr_eq(&installer, &installers.of(&other)));

    installer.modpack().install(&source).await.unwrap();
    assert_ne!(installers.status(&instance.id), idle(0, 0));
    assert_eq!(installers.status(&instance.id), installer.status());
    assert_eq!(installers.status(&other.id), idle(0, 0));

    installers.remove(&instance).await.unwrap();

    assert!(!instance.folder().exists());
    assert_eq!(installers.status(&instance.id), idle(0, 0));
    assert!(!Arc::ptr_eq(&installer, &installers.of(&instance)));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn instance_whose_folder_was_renamed_is_installed_into_where_it_is_now() {
    let (installers, site, root, _) = installers("installer-renamed").await;
    let source = pack(&site);
    let instance = first_instance(&root).await;
    let before = installers.of(&instance);
    before.modpack().install(&source).await.unwrap();
    let renamed = root.join("instances").join("renamed by hand");
    std::fs::rename(instance.folder(), &renamed).unwrap();
    let instances = Instances::new(&root, Channel::Dev);
    let moved = instances.find(&instance.id).await.unwrap();
    assert_eq!(moved.folder(), renamed);

    let installer = installers.of(&moved);

    assert!(!Arc::ptr_eq(&installer, &before));
    assert!(Arc::ptr_eq(&installer, &installers.of(&moved)));
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Play
    );
    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    assert!(installer.profile().await.is_ok());
    assert!(!root.join("instances/dev").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn instance_of_a_newer_launcher_is_refused_before_anything_is_asked_and_can_be_removed() {
    let (installers, site, root, _) = installers("installer-newer-instance").await;
    let source = pack(&site);
    let folder = root.join("instances/dev");
    std::fs::create_dir_all(&folder).unwrap();
    let newer = json!({
        "format": 2,
        "id": "made-by-a-newer-launcher",
        "name": "Createrington",
        "channel": "dev",
        "origin": { "source": "createrington" },
        "createdAt": 1_790_000_000,
    });
    std::fs::write(folder.join("instance.json"), newer.to_string()).unwrap();
    let instances = Instances::new(&root, Channel::Dev);
    let instance = instances.list().await.unwrap().remove(0);
    let installer = installers.of(&instance);
    let requests = site.requests().len();

    let refused = [
        installer.modpack().install(&source).await,
        installer.modpack().install_newest(&source).await,
        installer.modpack().install_release(&source, "1.0.0").await,
        installer.modpack().repair(&source).await,
    ];

    for result in refused {
        assert!(matches!(result, Err(InstallError::NewerLauncher)));
    }
    assert!(matches!(
        installer.versions().pack_state(&source).await,
        Err(InstallError::NewerLauncher)
    ));
    assert!(matches!(
        installer.versions().installed_state().await,
        Err(InstallError::NewerLauncher)
    ));
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NewerLauncher)
    ));
    assert_eq!(asked(&source), 0);
    assert_eq!(site.requests().len(), requests);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);

    installers.remove(&instance).await.unwrap();
    assert!(!folder.exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn status_serialises_for_the_ui() {
    let status = InstallStatus {
        running: true,
        step: Some(Step::Minecraft),
        waiting: Some(Waiting::Modpack),
        cancellable: true,
        progress: ProgressSnapshot {
            done: 1,
            total: 2,
            files_done: 3,
            files_total: 4,
        },
    };
    assert_eq!(
        serde_json::to_string(&status).unwrap(),
        r#"{"running":true,"step":"minecraft","waiting":"modpack","cancellable":true,"progress":{"done":1,"total":2,"filesDone":3,"filesTotal":4}}"#
    );
    assert_eq!(
        serde_json::to_string(&Waiting::Launcher).unwrap(),
        r#""launcher""#
    );
    assert_eq!(serde_json::to_string(&idle(0, 0).waiting).unwrap(), "null");
    assert_eq!(serde_json::to_string(&Step::Loader).unwrap(), r#""loader""#);
    assert_eq!(serde_json::to_string(&Step::Verify).unwrap(), r#""verify""#);
    assert_eq!(serde_json::to_string(&Step::Pack).unwrap(), r#""pack""#);
    assert_eq!(serde_json::to_string(&Step::Remove).unwrap(), r#""remove""#);
}
