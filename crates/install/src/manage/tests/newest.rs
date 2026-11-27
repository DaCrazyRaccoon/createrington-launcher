use super::*;

fn typed(id: &str, release_type: ReleaseType) -> ContentFile {
    ContentFile {
        release_type,
        ..content_file(ProjectSource::Modrinth, "p", id, &format!("{id}.jar"))
    }
}

fn newest_of<'a>(
    files: &'a [ContentFile],
    installed: Option<&str>,
    level: ReleaseLevel,
) -> Option<&'a str> {
    let finished = |file: &ContentFile| level.admits(&file.release_type);
    newest_among(files, installed, |_| true, finished).map(|file| file.id.as_str())
}

#[test]
fn the_newest_file_is_the_first_finished_one_ahead_of_the_installed_one() {
    let files = [
        typed("beta-2", ReleaseType::Beta),
        typed("release-1", ReleaseType::Release),
        typed("beta-1", ReleaseType::Beta),
    ];

    let release = ReleaseLevel::Release;
    assert_eq!(
        newest_of(&files, Some("beta-1"), release),
        Some("release-1")
    );
    assert_eq!(
        newest_of(&files, Some("beta-1"), ReleaseLevel::Beta),
        Some("beta-2")
    );
    assert_eq!(newest_of(&files, None, release), Some("release-1"));
    assert_eq!(
        newest_of(&files, Some("beta-2"), release),
        Some("beta-2"),
        "an installed file above the level stays, an older one is never offered"
    );
    assert_eq!(
        newest_of(&files, Some("release-1"), release),
        Some("release-1"),
        "the beta ahead of it is not finished enough"
    );
    assert_eq!(
        newest_of(&files, Some("older"), release),
        Some("release-1"),
        "every listed file is newer than an installed one that is not listed"
    );
    assert_eq!(newest_of(&[], Some("beta-1"), release), None);
}

#[test]
fn an_installed_file_that_is_not_listed_is_offered_nothing_less_finished_than_the_level() {
    let betas = [
        typed("beta-2", ReleaseType::Beta),
        typed("beta-1", ReleaseType::Beta),
    ];

    assert_eq!(
        newest_of(&betas, Some("older"), ReleaseLevel::Release),
        None,
        "an update to a beta is not offered at the release level"
    );
    assert_eq!(
        newest_of(&betas, Some("older"), ReleaseLevel::Beta),
        Some("beta-2")
    );
    assert_eq!(
        newest_of(&betas, None, ReleaseLevel::Release),
        Some("beta-2"),
        "a project the instance does not hold still installs"
    );
}

#[test]
fn a_project_without_a_finished_file_still_installs_its_newest_fitting_one() {
    let betas = [
        typed("beta-2", ReleaseType::Beta),
        typed("beta-1", ReleaseType::Beta),
    ];
    let finished = |file: &ContentFile| ReleaseLevel::Release.admits(&file.release_type);

    assert_eq!(
        newest_of(&betas, None, ReleaseLevel::Release),
        Some("beta-2")
    );
    let only_the_older_fits = |file: &ContentFile| file.id == "beta-1";
    assert_eq!(
        newest_among(&betas, None, only_the_older_fits, finished).map(|file| file.id.as_str()),
        Some("beta-1")
    );
    assert!(newest_among(&betas, None, |_| false, finished).is_none());
    assert_eq!(
        newest_among(&betas, Some("beta-1"), |_| false, |_| true).map(|file| file.id.as_str()),
        Some("beta-1"),
        "the held one stays the answer when nothing newer fits"
    );
}

fn files_asked(site: &FakeContent) -> usize {
    let asked = site.asked();
    asked.iter().filter(|asked| *asked == "files 1011").count()
}

#[tokio::test]
async fn the_versions_of_a_project_name_the_file_install_means_on_every_page() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("manage-versions-newest").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .file(&site, "1011", "7002", "create-9b.jar", Some(b"nine"), &[])
        .file(&site, "1011", "7001", "create-8.jar", Some(b"eight"), &[])
        .file(&site, "1011", "7000", "create-7b.jar", Some(b"seven"), &[])
        .file(&site, "1011", "11", "create.jar", Some(b"create mod"), &[])
        .beta("7002")
        .beta("7000");
    let first = ContentPage { page: 0, limit: 2 };
    let second = ContentPage { page: 1, limit: 2 };
    let versions = |page, level| {
        let manage = installer.manage();
        let curseforge = &curseforge;
        async move {
            manage
                .content_versions(curseforge, "1011", page, level)
                .await
                .unwrap()
        }
    };
    let newest = |versions: &ContentVersions| versions.newest.as_ref().map(|file| file.id.clone());

    let everything = versions(first, ReleaseLevel::Alpha).await;
    assert_eq!(everything.installed.as_deref(), Some("11"));
    assert_eq!(newest(&everything).as_deref(), Some("7002"));
    let releases = versions(first, ReleaseLevel::Release).await;
    assert_eq!(
        newest(&releases).as_deref(),
        Some("7001"),
        "the beta ahead of it is not finished enough"
    );
    assert_eq!(
        files_asked(&curseforge),
        2,
        "a first page that says it costs no second request"
    );

    let later = versions(second, ReleaseLevel::Release).await;
    let ids: Vec<&str> = later.files.iter().map(|file| file.id.as_str()).collect();
    assert_eq!(ids, ["7000", "11"]);
    assert_eq!(
        newest(&later).as_deref(),
        Some("7001"),
        "a later page names the same file"
    );
    assert_eq!(files_asked(&curseforge), 4);

    installer
        .adding()
        .content_install(&curseforge, "7001", None, &[])
        .await
        .unwrap();
    let held = versions(first, ReleaseLevel::Release).await;
    assert_eq!(held.installed.as_deref(), Some("7001"));
    assert_eq!(
        newest(&held).as_deref(),
        Some("7001"),
        "nothing finished is newer, so the installed file is the answer"
    );
}

#[tokio::test]
async fn a_first_page_of_unfinished_files_asks_further_for_the_file_install_means() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("manage-versions-newest-further").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .file(&site, "1011", "7003", "create-10b.jar", Some(b"ten"), &[])
        .file(&site, "1011", "7002", "create-9b.jar", Some(b"nine"), &[])
        .file(&site, "1011", "7001", "create-8.jar", Some(b"eight"), &[])
        .file(&site, "1011", "7000", "create-7.jar", Some(b"seven"), &[])
        .beta("7003")
        .beta("7002");
    let first = ContentPage { page: 0, limit: 2 };

    let versions = installer
        .manage()
        .content_versions(&curseforge, "1011", first, ReleaseLevel::Release)
        .await
        .unwrap();

    assert_eq!(versions.installed.as_deref(), Some("11"));
    assert_eq!(
        versions.newest.map(|file| file.id).as_deref(),
        Some("7001"),
        "the release past the first page, as a search row installs it"
    );
    assert_eq!(files_asked(&curseforge), 2);
    let row = installer
        .adding()
        .content_plan_newest(&curseforge, "1011", ReleaseLevel::Release)
        .await
        .unwrap();
    assert_eq!(row.file.id, "7001");
}

#[tokio::test]
async fn an_installed_file_the_site_no_longer_lists_is_offered_no_update_below_the_level() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("manage-versions-newest-unlisted").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .file(&site, "1011", "7003", "create-10b.jar", Some(b"ten"), &[])
        .file(&site, "1011", "7002", "create-9b.jar", Some(b"nine"), &[])
        .beta("7003")
        .beta("7002");
    let first = ContentPage { page: 0, limit: 20 };
    let versions = |level| {
        let manage = installer.manage();
        let curseforge = &curseforge;
        async move {
            manage
                .content_versions(curseforge, "1011", first, level)
                .await
                .unwrap()
        }
    };

    let releases = versions(ReleaseLevel::Release).await;
    assert_eq!(releases.installed.as_deref(), Some("11"));
    assert_eq!(
        releases.newest, None,
        "the pack's file is not listed and only betas are newer"
    );
    let betas = versions(ReleaseLevel::Beta).await;
    assert_eq!(betas.newest.map(|file| file.id).as_deref(), Some("7003"));
}
