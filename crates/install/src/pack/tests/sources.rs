use super::*;

fn served_from(pack: &mut Pack, served_by: Option<PackFileSource>, project: Option<ProjectSource>) {
    pack.zip.served_by = served_by;
    match project {
        Some(project) => pack.project.as_mut().unwrap().source = project,
        None => pack.project = None,
    }
}

#[tokio::test]
async fn pack_zip_is_asked_for_on_the_hosts_of_its_source_else_of_where_the_pack_comes_from() {
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    let app = || Some(ProjectSource::Other("createrington".into()));
    for (served_by, project, hosts) in [
        (
            Some(PackFileSource::Curseforge),
            Some(ProjectSource::Curseforge),
            Hosts::Curseforge,
        ),
        (Some(PackFileSource::Storage), app(), Hosts::Storage),
        (Some(PackFileSource::Storage), None, Hosts::Storage),
        (
            Some(PackFileSource::Storage),
            Some(ProjectSource::Curseforge),
            Hosts::Storage,
        ),
        (
            Some(PackFileSource::Other("mirror".into())),
            Some(ProjectSource::Curseforge),
            Hosts::Unknown,
        ),
        (None, Some(ProjectSource::Curseforge), Hosts::Curseforge),
        (None, Some(ProjectSource::Modrinth), Hosts::Modrinth),
        (None, app(), Hosts::Storage),
        (
            None,
            Some(ProjectSource::Other("gitea".into())),
            Hosts::Unknown,
        ),
        (None, None, Hosts::Curseforge),
    ] {
        let mut pack = source.pack();
        served_from(&mut pack, served_by.clone(), project.clone());
        assert_eq!(zip_hosts(&pack), hosts, "{served_by:?} {project:?}");
    }
}

#[tokio::test]
async fn pack_zip_of_a_source_this_launcher_does_not_know_is_refused_before_it_is_asked_for() {
    let instance = scratch_dir("pack-zip-hosts");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);

    let unknown = Some(PackFileSource::Other("mirror".into()));
    served_from(&mut source.pack.lock().unwrap(), unknown, None);
    let refused = install(&instance, &source, &Progress::new()).await;
    assert!(matches!(refused, Err(InstallError::Refused(names)) if names == [ZIP_FILE]));
    assert_eq!(asked_for(&site, "/pack/pack.zip"), 0);

    let storage = Some(PackFileSource::Storage);
    served_from(&mut source.pack.lock().unwrap(), storage, None);
    install(&instance, &source, &Progress::new()).await.unwrap();
    assert_eq!(asked_for(&site, "/pack/pack.zip"), 1);
    assert!(instance.join("mods/create.jar").is_file());
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn file_listed_twice_is_asked_for_and_installed_once() {
    let instance = scratch_dir("pack-twice");
    let site = Site::open().await;
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(41, "create.jar", b"same name, other file"),
    ];
    let overrides: Overrides = &[("mods/create.jar", b"an override in its place")];
    let source = publish_pack(&site, "1.21.1", LOADER, &files, overrides);

    install(&instance, &source, &Progress::new()).await.unwrap();

    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(file_ids(&record), [11]);
    assert!(record.overrides.is_empty());
    assert_eq!(
        std::fs::read(instance.join("mods/create.jar")).unwrap(),
        b"create mod"
    );
    let _ = std::fs::remove_dir_all(&instance);
}
