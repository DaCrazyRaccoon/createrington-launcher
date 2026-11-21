use super::*;
use crate::{clear_marked_webview, CacheUsage, Tidied};

const THUMBNAIL: &str = "cache/thumbnails/a.jpg";
const WEB_CACHE: &str = "cache/webview/Cache/data_0";
const LEFTOVER: &str = "shared/minecraft/client.jar.part";

struct Installed {
    installers: Installers,
    site: Site,
    root: Scratch,
    instance: Instance,
}

async fn installed_with_a_cache(test: &str) -> Installed {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers(test).await;
    let instance = first_instance(&root).await;
    let installer = installers.of(&instance);
    installer.modpack().install(&pack(&site)).await.unwrap();
    for made in [THUMBNAIL, WEB_CACHE, LEFTOVER] {
        let path = root.join(made);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"bytes").unwrap();
    }
    Installed {
        installers,
        site,
        root,
        instance,
    }
}

async fn refusals(installers: &Installers, game_running: bool) -> [Result<(), InstallError>; 3] {
    [
        installers.clear_cache(|| game_running).await,
        installers.free_unused(|| game_running).await.map(|_| ()),
        installers.remove_java(|| game_running).await,
    ]
}

async fn nothing_went(setup: &Installed) {
    let shared = setup.root.join("shared");
    for kept in [THUMBNAIL, WEB_CACHE, LEFTOVER] {
        assert!(setup.root.join(kept).is_file(), "{kept}");
    }
    assert!(!setup.root.join("cache/webview.clear").exists());
    assert!(java::installed(&shared, COMPONENT).await.unwrap().is_some());
    assert!(minecraft::installed(&shared, "1.21.1")
        .await
        .unwrap()
        .is_some());
    let cached = setup.installers.shared.cache.lookup_files(vec![11]).await;
    assert_eq!(cached.len(), 1);
}

#[tokio::test]
async fn nothing_is_cleared_while_another_launcher_holds_the_shared_folder() {
    let setup = installed_with_a_cache("upkeep-held").await;
    let other = SharedLock::try_claim(&setup.root.join("shared"))
        .unwrap()
        .unwrap();

    for refused in refusals(&setup.installers, false).await {
        assert!(
            matches!(refused, Err(InstallError::InProgress)),
            "{refused:?}"
        );
    }

    nothing_went(&setup).await;
    drop(other);
}

#[tokio::test]
async fn nothing_is_cleared_while_a_run_of_any_instance_is_on() {
    let setup = installed_with_a_cache("upkeep-running").await;
    let installer = setup.installers.of(&setup.instance);
    let run = installer.claim().unwrap();

    for refused in refusals(&setup.installers, false).await {
        assert!(
            matches!(refused, Err(InstallError::InProgress)),
            "{refused:?}"
        );
    }

    nothing_went(&setup).await;
    drop(run);
    assert_eq!(setup.installers.shared.holding.load(Ordering::Acquire), 0);
}

#[tokio::test]
async fn nothing_is_cleared_while_a_game_runs() {
    let setup = installed_with_a_cache("upkeep-game").await;

    for refused in refusals(&setup.installers, true).await {
        assert!(
            matches!(refused, Err(InstallError::GameRunning)),
            "{refused:?}"
        );
    }

    nothing_went(&setup).await;
    assert_eq!(setup.installers.shared.holding.load(Ordering::Acquire), 0);
}

#[tokio::test]
async fn a_cleared_cache_forgets_the_projects_and_marks_the_web_cache_to_go_at_the_next_start() {
    let setup = installed_with_a_cache("upkeep-clear-cache").await;
    let shared = setup.root.join("shared");
    let before = setup.installers.cache_usage().await;
    assert_eq!(
        (before.leftovers, before.previews, before.webview),
        (5, 5, 5)
    );
    assert!(!before.webview_clearing);

    setup.installers.clear_cache(|| false).await.unwrap();

    let cached = setup.installers.shared.cache.lookup_files(vec![11]).await;
    assert!(cached.is_empty());
    assert_eq!(
        setup.installers.cache_usage().await,
        CacheUsage {
            webview: 5,
            total: 5,
            webview_clearing: true,
            ..CacheUsage::default()
        }
    );
    assert!(setup.root.join(WEB_CACHE).is_file());
    assert!(java::installed(&shared, COMPONENT).await.unwrap().is_some());
    assert!(setup.root.join("instances/dev/mods/create.jar").is_file());
    assert_eq!(setup.installers.shared.holding.load(Ordering::Acquire), 0);

    assert!(clear_marked_webview(&setup.installers.shared.layout).unwrap());
    assert_eq!(setup.installers.cache_usage().await, CacheUsage::default());
}

#[tokio::test]
async fn freeing_what_is_unused_takes_what_no_instance_runs_on_and_says_what_went() {
    let setup = installed_with_a_cache("upkeep-free-unused").await;
    let shared = setup.root.join("shared");
    let kept = setup.installers.free_unused(|| false).await.unwrap();
    assert_eq!(kept, Tidied::default());
    assert!(java::installed(&shared, COMPONENT).await.unwrap().is_some());
    setup.installers.remove(&setup.instance).await.unwrap();

    let mut freed = setup.installers.free_unused(|| false).await.unwrap();

    freed.parts.sort();
    assert_eq!(
        freed.parts,
        [
            format!("java/{COMPONENT}"),
            "minecraft/1.21.1".to_owned(),
            format!("neoforge/{VERSION}"),
        ]
    );
    assert!(freed.freed > 0);
    assert!(java::installed(&shared, COMPONENT).await.unwrap().is_none());
    assert!(setup.root.join(THUMBNAIL).is_file());
    assert_eq!(setup.installers.shared.holding.load(Ordering::Acquire), 0);
}

#[tokio::test]
async fn removed_java_is_downloaded_again_by_the_next_install() {
    let setup = installed_with_a_cache("upkeep-remove-java").await;
    let shared = setup.root.join("shared");
    let asked = setup.site.targets().len();

    setup.installers.remove_java(|| false).await.unwrap();

    assert!(!shared.join(java::JAVA_DIR).exists());
    assert!(java::installed(&shared, COMPONENT).await.unwrap().is_none());
    assert!(minecraft::installed(&shared, "1.21.1")
        .await
        .unwrap()
        .is_some());
    assert!(setup.root.join(THUMBNAIL).is_file());
    assert_eq!(setup.installers.shared.holding.load(Ordering::Acquire), 0);
    setup.installers.remove_java(|| false).await.unwrap();

    let installer = setup.installers.of(&setup.instance);
    installer
        .modpack()
        .install(&pack(&setup.site))
        .await
        .unwrap();

    assert!(java::installed(&shared, COMPONENT).await.unwrap().is_some());
    assert!(setup.site.targets().len() > asked);
}
