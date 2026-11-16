use super::*;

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
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-pack-details").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    forget_details(&instance).await;
    let kept = game_files(&instance);
    let requests = site.targets().len();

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
    assert_eq!(site.targets().len(), requests);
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
}

#[tokio::test]
async fn file_the_app_cannot_place_is_asked_about_once_per_run_of_the_launcher() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-pack-details-unplaced").await;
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
}

#[tokio::test]
async fn kept_release_that_became_the_newest_again_loses_its_mark_and_gets_its_projects() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-pack-kept-details").await;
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
}
