use super::*;

/// The oldest instance of the real dev channel under `LAUNCHER_LIVE_ROOT`, with the channel's own cache.
async fn live_installer() -> (crate::Installers, crate::Instance) {
    let root = std::path::PathBuf::from(
        std::env::var("LAUNCHER_LIVE_ROOT").expect("LAUNCHER_LIVE_ROOT is the data root"),
    );
    let instances = crate::Instances::new(&root, launcher_core::config::Channel::Dev);
    let installers = crate::Installers::new(
        &root,
        instances.clone(),
        crate::testing::no_app(),
        crate::installer::tests::test_sites(),
    )
    .unwrap();
    let instance = instances.list().await.unwrap().remove(0);
    (installers, instance)
}

/// Against the real dev instance and the real Modrinth: switches the pack file `LAUNCHER_LIVE_SWITCH` off and installs the Modrinth version `LAUNCHER_LIVE_VERSION` with its required dependencies. Run the launcher's check before Play after it, then `live_switch_on_and_remove`.
#[tokio::test]
#[ignore = "touches the dev instance: LAUNCHER_LIVE_ROOT, LAUNCHER_LIVE_SWITCH and LAUNCHER_LIVE_VERSION set, --nocapture"]
async fn live_switch_off_and_add() {
    let (installers, instance) = live_installer().await;
    let installer = installers.of(&instance);
    let switch = std::env::var("LAUNCHER_LIVE_SWITCH").unwrap();
    installer
        .manage()
        .content_switch(&switch, false)
        .await
        .unwrap();
    println!("switched off {switch}");

    let modrinth = launcher_content::Modrinth::new().unwrap();
    let version = std::env::var("LAUNCHER_LIVE_VERSION").unwrap();
    let plan = installer
        .adding()
        .content_plan(&modrinth, &version)
        .await
        .unwrap();
    println!("plan: {}", serde_json::to_string_pretty(&plan).unwrap());
    let chosen: Vec<String> = plan
        .dependencies
        .iter()
        .filter(|dependency| {
            dependency.required && matches!(dependency.state, DependencyState::Install { .. })
        })
        .map(|dependency| dependency.project_id.clone())
        .collect();
    let installed = installer
        .adding()
        .content_install(&modrinth, &version, &chosen)
        .await
        .unwrap();
    println!("installed: {installed:?}");
    let updates = installer
        .manage()
        .content_updates(&modrinth, true, ReleaseLevel::Release)
        .await
        .unwrap();
    println!("updates: {updates:?}");
    let record = std::fs::read_to_string(instance.folder().join("added.json")).unwrap();
    println!("added.json: {record}");
}

/// The second half: switches `LAUNCHER_LIVE_SWITCH` back on and removes what `live_switch_off_and_add` installed (`LAUNCHER_LIVE_REMOVE`, paths separated by `;`).
#[tokio::test]
#[ignore = "touches the dev instance: LAUNCHER_LIVE_ROOT, LAUNCHER_LIVE_SWITCH and LAUNCHER_LIVE_REMOVE set, --nocapture"]
async fn live_switch_on_and_remove() {
    let (installers, instance) = live_installer().await;
    let installer = installers.of(&instance);
    let switch = std::env::var("LAUNCHER_LIVE_SWITCH").unwrap();
    installer
        .manage()
        .content_switch(&switch, true)
        .await
        .unwrap();
    println!("switched on {switch}");
    let remove: Vec<String> = std::env::var("LAUNCHER_LIVE_REMOVE")
        .unwrap()
        .split(';')
        .map(str::to_owned)
        .collect();
    for path in &remove {
        let plan = installer.manage().content_remove_plan(path).await.unwrap();
        println!("removing {path}: {plan:?}");
    }
    installer.manage().content_remove(&remove).await.unwrap();
    let record = std::fs::read_to_string(instance.folder().join("added.json"));
    println!("added.json afterwards: {record:?}");
}
