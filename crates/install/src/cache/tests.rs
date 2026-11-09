use super::*;
use crate::{
    content::Identified,
    inspect::{FileInfo, INSPECTOR_VERSION},
    testing::scratch_dir,
};

fn create() -> Project {
    Project {
        source: ProjectSource::Curseforge,
        id: "328085".into(),
        slug: "create".into(),
        kind: ContentKind::Mod,
        name: "Create".into(),
        summary: Some("Building Tools and Aesthetic Technology".into()),
        author: Some("simibubi".into()),
        icon_url: Some("https://media.forgecdn.net/avatars/create.png".into()),
        url: "https://www.curseforge.com/minecraft/mc-mods/create".into(),
        latest_files: Vec::new(),
    }
}

fn sodium() -> Project {
    Project {
        source: ProjectSource::Modrinth,
        id: "AANobbMI".into(),
        slug: "sodium".into(),
        kind: ContentKind::Mod,
        name: "Sodium".into(),
        summary: None,
        author: None,
        icon_url: None,
        url: "https://modrinth.com/mod/sodium".into(),
        latest_files: Vec::new(),
    }
}

fn key(project: &Project) -> (ProjectSource, String) {
    (project.source.clone(), project.id.clone())
}

#[tokio::test]
async fn what_a_file_said_is_kept_per_instance_and_path_and_forgotten_with_the_file() {
    let cache = ProjectCache::in_memory().unwrap();
    let read = |path: &str, size: u64, version: &str| CachedInspection {
        path: path.into(),
        size,
        modified: 1_790_000_000,
        info: FileInfo {
            name: Some("Create".into()),
            version: Some(version.into()),
            other_mod_ids: vec!["create_extras".into()],
            requires: vec!["neoforge".into(), "flywheel".into()],
            ..FileInfo::default()
        },
    };
    let listed = |paths: &[&str]| paths.iter().map(|path| (*path).to_owned()).collect();
    let both = ["mods/create.jar", "mods/sodium.jar"];
    cache
        .remember_inspections(
            "one",
            vec![
                read("mods/create.jar", 10, "6.0.6"),
                read("mods/sodium.jar", 5, "0.6"),
            ],
            listed(&both),
        )
        .await;
    cache
        .remember_inspections(
            "two",
            vec![read("mods/create.jar", 11, "6.0.7")],
            listed(&["mods/create.jar"]),
        )
        .await;

    let mut found = cache.lookup_inspections("one").await.unwrap();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(
        found,
        [
            read("mods/create.jar", 10, "6.0.6"),
            read("mods/sodium.jar", 5, "0.6")
        ]
    );
    let other = cache.lookup_inspections("two").await.unwrap();
    assert_eq!(
        other,
        [read("mods/create.jar", 11, "6.0.7")],
        "instances are kept apart"
    );

    cache
        .remember_inspections(
            "one",
            vec![read("mods/create.jar", 12, "6.0.8")],
            listed(&["mods/create.jar"]),
        )
        .await;
    let after = cache.lookup_inspections("one").await.unwrap();
    assert_eq!(
        after,
        [read("mods/create.jar", 12, "6.0.8")],
        "a file read again replaces its row, a file no longer listed is forgotten"
    );
    cache
        .remember_inspections("one", Vec::new(), listed(&["mods/sodium.jar"]))
        .await;
    assert_eq!(
        cache.lookup_inspections("one").await.unwrap(),
        [],
        "a listing that read nothing still forgets what is gone"
    );

    cache
        .connection
        .lock()
        .unwrap()
        .execute(
            "UPDATE inspections SET inspector = ?1",
            params![INSPECTOR_VERSION - 1],
        )
        .unwrap();
    assert_eq!(
        cache.lookup_inspections("two").await.unwrap(),
        [],
        "what an older inspector read is not believed"
    );
    let old = now() - i64::try_from(INSPECTIONS_KEPT_FOR.as_secs()).unwrap() - 1;
    cache
        .connection
        .lock()
        .unwrap()
        .execute(
            "UPDATE inspections SET inspector = ?1, seen_at = ?2",
            params![INSPECTOR_VERSION, old],
        )
        .unwrap();
    let later = ProjectCache::prepared(
        Arc::try_unwrap(cache.connection)
            .ok()
            .unwrap()
            .into_inner()
            .unwrap(),
        BUSY_TIMEOUT,
    )
    .unwrap();
    assert_eq!(
        later.lookup_inspections("two").await.unwrap(),
        [],
        "a reading nobody listed for a month is swept on open"
    );
}

#[tokio::test]
async fn hashes_are_kept_per_instance_and_path_and_identities_per_hash() {
    let cache = ProjectCache::in_memory().unwrap();
    let hashed = |path: &str, size: u64| CachedHashes {
        path: path.into(),
        size,
        modified: 1_790_000_000,
        sha1: format!("{size:040}"),
        fingerprint: u32::MAX,
    };
    let listed = |paths: &[&str]| paths.iter().map(|path| (*path).to_owned()).collect();
    cache
        .remember_hashes(
            "one",
            vec![hashed("mods/a.jar", 1), hashed("mods/b.jar", 2)],
            listed(&["mods/a.jar", "mods/b.jar"]),
        )
        .await;
    cache
        .remember_hashes(
            "two",
            vec![hashed("mods/a.jar", 3)],
            listed(&["mods/a.jar"]),
        )
        .await;

    let mut found = cache.lookup_hashes("one").await.unwrap();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(found, [hashed("mods/a.jar", 1), hashed("mods/b.jar", 2)]);
    assert_eq!(
        cache.lookup_hashes("two").await.unwrap(),
        [hashed("mods/a.jar", 3)],
        "instances are kept apart and a fingerprint survives the trip whole"
    );
    cache
        .remember_hashes("one", Vec::new(), listed(&["mods/b.jar"]))
        .await;
    assert_eq!(
        cache.lookup_hashes("one").await.unwrap(),
        [hashed("mods/b.jar", 2)],
        "a file no longer listed is forgotten"
    );

    let sodium = Identified {
        source: ProjectSource::Modrinth,
        project_id: "AANobbMI".into(),
        file_id: "uMOpc5uV".into(),
    };
    let answer =
        |sha1: &str, identified: Option<Identified>, unknown_on: &[ProjectSource]| IdentityAnswer {
            sha1: sha1.into(),
            identified,
            unknown_on: unknown_on.to_vec(),
            since: None,
        };
    cache
        .remember_identities(vec![
            answer("aaaa", Some(sodium.clone()), &[]),
            answer("bbbb", None, &[ProjectSource::Modrinth]),
            answer("dddd", None, &[]),
        ])
        .await;
    let first = cache.lookup_identities(vec!["bbbb".into()]).await.unwrap()[0].seen_at;
    cache
        .remember_identities(vec![IdentityAnswer {
            sha1: "bbbb".into(),
            identified: None,
            unknown_on: vec![ProjectSource::Modrinth, ProjectSource::Curseforge],
            since: Some(first - 100),
        }])
        .await;
    let found = cache
        .lookup_identities(vec![
            "aaaa".into(),
            "bbbb".into(),
            "cccc".into(),
            "dddd".into(),
        ])
        .await
        .unwrap();
    assert_eq!(found.len(), 3, "a hash never asked about is left out");
    assert_eq!(found[0].sha1, "aaaa");
    assert_eq!(found[0].identified, Some(sodium));
    assert!(found[0].unknown_on.is_empty());
    assert!(found[0].seen_at > 0);
    assert_eq!(found[1].sha1, "bbbb");
    assert_eq!(found[1].identified, None);
    assert_eq!(
        found[1].unknown_on,
        [ProjectSource::Modrinth, ProjectSource::Curseforge]
    );
    assert_eq!(
        found[1].seen_at,
        first - 100,
        "a site joining the unknown ones keeps the date the first one said so"
    );
    assert!(found[2].unknown_on.is_empty());
    assert!(cache
        .lookup_identities(Vec::new())
        .await
        .unwrap()
        .is_empty());

    cache
        .remember_hashes(
            "one",
            vec![CachedHashes {
                path: "mods/held.jar".into(),
                size: 1,
                modified: 1,
                sha1: "aaaa".into(),
                fingerprint: 1,
            }],
            listed(&["mods/held.jar"]),
        )
        .await;
    let old = now() - i64::try_from(INSPECTIONS_KEPT_FOR.as_secs()).unwrap() - 1;
    cache
        .connection
        .lock()
        .unwrap()
        .execute("UPDATE identities SET seen_at = ?1", params![old])
        .unwrap();
    let later = ProjectCache::prepared(
        Arc::try_unwrap(cache.connection)
            .ok()
            .unwrap()
            .into_inner()
            .unwrap(),
        BUSY_TIMEOUT,
    )
    .unwrap();
    let kept: Vec<String> = later
        .lookup_identities(vec!["aaaa".into(), "bbbb".into(), "dddd".into()])
        .await
        .unwrap()
        .into_iter()
        .map(|found| found.sha1)
        .collect();
    assert_eq!(
        kept,
        ["aaaa"],
        "an old identity goes on open unless a file still has its hash"
    );
}

#[tokio::test]
async fn projects_are_kept_and_found_by_source_and_id() {
    let cache = ProjectCache::in_memory().unwrap();
    cache.remember(vec![create(), sodium()]).await.unwrap();

    let found = cache
        .lookup(vec![
            key(&sodium()),
            (ProjectSource::Curseforge, "1".into()),
            key(&create()),
        ])
        .await
        .unwrap();

    let mut projects: Vec<_> = found.iter().map(|cached| cached.project.clone()).collect();
    projects.sort_by(|one, other| one.name.cmp(&other.name));
    assert_eq!(projects, [create(), sodium()]);
    assert!(found.iter().all(|cached| cached.seen_at > 1_700_000_000));
    assert!(cache.lookup(Vec::new()).await.unwrap().is_empty());
}

#[tokio::test]
async fn what_the_app_says_later_replaces_what_it_said_before() {
    let cache = ProjectCache::in_memory().unwrap();
    cache.remember(vec![create()]).await.unwrap();
    let renamed = Project {
        name: "Create: Rails".into(),
        icon_url: None,
        ..create()
    };

    cache.remember(vec![renamed.clone()]).await.unwrap();

    let found = cache.lookup(vec![key(&create())]).await.unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].project, renamed);
    let other = Project {
        source: ProjectSource::Other("gitea".into()),
        ..create()
    };
    cache.remember(vec![other.clone()]).await.unwrap();
    let found = cache.lookup(vec![key(&other)]).await.unwrap();
    assert_eq!(found[0].project.source, other.source);
}

#[tokio::test]
async fn cache_survives_the_launcher_and_a_damaged_one_is_made_again() {
    let dir = scratch_dir("cache-file");
    let path = dir.join("projects.sqlite");
    {
        let cache = ProjectCache::open(&path).unwrap();
        cache.remember(vec![create()]).await.unwrap();
    }
    let reopened = ProjectCache::open(&path).unwrap();
    let found = reopened.lookup(vec![key(&create())]).await.unwrap();
    assert_eq!(found[0].project, create());
    drop(reopened);

    std::fs::write(&path, b"not a database at all, just text").unwrap();
    let remade = ProjectCache::open(&path).unwrap();
    assert!(remade
        .lookup(vec![key(&create())])
        .await
        .unwrap()
        .is_empty());
    remade.remember(vec![sodium()]).await.unwrap();
    assert_eq!(
        remade.lookup(vec![key(&sodium())]).await.unwrap()[0].project,
        sodium()
    );
    drop(remade);
    let aside = dir.join("projects.sqlite.damaged");
    assert_eq!(
        std::fs::read(aside).unwrap(),
        b"not a database at all, just text"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn cache_that_cannot_be_opened_right_now_is_left_as_it_is() {
    let dir = scratch_dir("cache-busy");
    let path = dir.join("projects.sqlite");
    {
        let cache = ProjectCache::open(&path).unwrap();
        cache.remember(vec![create()]).await.unwrap();
    }
    let holder = Connection::open(&path).unwrap();
    holder.execute_batch("BEGIN EXCLUSIVE").unwrap();

    let opened = ProjectCache::open_within(&path, Duration::from_millis(50)).unwrap();

    assert!(opened
        .lookup(vec![key(&create())])
        .await
        .unwrap()
        .is_empty());
    opened.remember(vec![sodium()]).await.unwrap();
    assert_eq!(
        opened.lookup(vec![key(&sodium())]).await.unwrap()[0].project,
        sodium()
    );
    drop(opened);
    holder.execute_batch("ROLLBACK").unwrap();
    drop(holder);
    assert!(!dir.join("projects.sqlite.damaged").exists());
    let reopened = ProjectCache::open(&path).unwrap();
    let found = reopened.lookup(vec![key(&create())]).await.unwrap();
    assert_eq!(found[0].project, create());
    drop(reopened);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn cache_of_another_version_is_emptied_and_kept_working() {
    let dir = scratch_dir("cache-version");
    let path = dir.join("projects.sqlite");
    {
        let cache = ProjectCache::open(&path).unwrap();
        cache.remember(vec![create()]).await.unwrap();
    }
    {
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch("ALTER TABLE projects ADD COLUMN extra TEXT; PRAGMA user_version = 99")
            .unwrap();
    }

    let reopened = ProjectCache::open(&path).unwrap();

    assert!(reopened
        .lookup(vec![key(&create())])
        .await
        .unwrap()
        .is_empty());
    reopened.remember(vec![create()]).await.unwrap();
    assert_eq!(
        reopened.lookup(vec![key(&create())]).await.unwrap()[0].project,
        create()
    );
    let connection = Connection::open(&path).unwrap();
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, SCHEMA_VERSION);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn what_the_app_said_about_each_pack_file_is_kept_with_or_without_a_project() {
    let cache = ProjectCache::in_memory().unwrap();
    let file = |file_id, project: Option<Project>| launcher_api::PackFile {
        project_id: 1,
        file_id,
        file_name: "x.jar".into(),
        size: 1,
        sha1: String::new(),
        folder: launcher_api::PackFolder::Mods,
        source: None,
        url: None,
        page_url: None,
        project,
    };
    let answer = PackFiles {
        files: vec![
            file(11, Some(create())),
            file(12, None),
            file(13, Some(sodium())),
        ],
        unresolved_file_ids: vec![14],
    };

    cache.remember_files(&answer).await;

    let mut files = cache.lookup_files(vec![11, 12, 13, 14, 15]).await.unwrap();
    files.sort_by_key(|file| file.file_id);
    let summary: Vec<_> = files
        .iter()
        .map(|file| (file.file_id, file.project.clone()))
        .collect();
    assert_eq!(
        summary,
        [
            (11, Some(key(&create()))),
            (12, None),
            (13, Some(key(&sodium()))),
            (14, None),
        ]
    );
    assert!(files.iter().all(|file| file.seen_at > 1_700_000_000));
    assert_eq!(
        cache.lookup(vec![key(&sodium())]).await.unwrap()[0].project,
        sodium()
    );
    cache.backdate(100).await;
    let aged = cache.lookup_files(vec![11]).await.unwrap();
    assert!(aged[0].seen_at <= files[0].seen_at - 100);
}

fn content_file(id: &str, dependencies: Vec<(&str, bool)>) -> ContentFile {
    ContentFile {
        source: ProjectSource::Modrinth,
        project_id: "AANobbMI".into(),
        id: id.into(),
        file_name: format!("{id}.jar"),
        size: 1,
        sha1: String::new(),
        page_url: String::new(),
        download: launcher_api::ContentDownload {
            served_by: launcher_api::PackFileSource::Modrinth,
            url: None,
        },
        display_name: id.into(),
        version: None,
        release_type: launcher_api::ReleaseType::Release,
        published_at: None,
        game_versions: Vec::new(),
        loaders: Vec::new(),
        dependencies: dependencies
            .into_iter()
            .map(|(project_id, required)| ContentDependency {
                source: ProjectSource::Modrinth,
                project_id: project_id.into(),
                required,
            })
            .collect(),
        downloads: None,
        changelog: None,
    }
}

#[tokio::test]
async fn dependencies_of_a_file_replace_what_the_site_said_before() {
    let cache = ProjectCache::in_memory().unwrap();
    cache
        .remember_dependencies(&[
            content_file("v1", vec![("P7dR8mSH", true), ("EE4vxUHj", false)]),
            content_file("v2", vec![]),
        ])
        .await;

    let first = cache
        .lookup_dependencies(ProjectSource::Modrinth, "v1")
        .await
        .unwrap();
    assert_eq!(first.len(), 2);
    assert!(first
        .iter()
        .any(|dependency| dependency.project_id == "P7dR8mSH" && dependency.required));
    assert!(first
        .iter()
        .any(|dependency| dependency.project_id == "EE4vxUHj" && !dependency.required));
    assert!(cache
        .lookup_dependencies(ProjectSource::Modrinth, "v2")
        .await
        .unwrap()
        .is_empty());

    cache
        .remember_dependencies(&[content_file("v1", vec![("P7dR8mSH", true)])])
        .await;
    let again = cache
        .lookup_dependencies(ProjectSource::Modrinth, "v1")
        .await
        .unwrap();
    assert_eq!(again.len(), 1);
    assert!(cache
        .lookup_dependencies(ProjectSource::Curseforge, "v1")
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn newest_files_are_kept_per_installed_file_with_nothing_newer_as_an_answer_too() {
    let cache = ProjectCache::in_memory().unwrap();
    let installed = |project_id: &str, file_id: &str| InstalledContent {
        project_id: project_id.into(),
        file_id: file_id.into(),
        sha1: String::new(),
        kind: ContentKind::Mod,
    };
    let newest = NewestFile {
        project_id: "1".into(),
        installed_id: "10".into(),
        file_id: "20".into(),
        file_name: "one-2.0.jar".into(),
        version: Some("2.0".into()),
    };
    let target = "1.21.1/neoforge";
    cache
        .remember_updates(
            ProjectSource::Curseforge,
            target,
            vec![
                (installed("1", "10"), Some(newest.clone())),
                (installed("2", "30"), None),
            ],
        )
        .await;

    let mut found = cache
        .lookup_updates(
            ProjectSource::Curseforge,
            target,
            vec![
                installed("1", "10"),
                installed("2", "30"),
                installed("3", "1"),
                installed("1", "20"),
            ],
        )
        .await
        .unwrap();
    found.sort_by(|one, other| one.project_id.cmp(&other.project_id));

    assert_eq!(found.len(), 2);
    assert_eq!(found[0].newest, Some(newest));
    assert_eq!(found[0].installed_id, "10");
    assert_eq!(found[1].newest, None);
    assert!(found.iter().all(|update| update.seen_at > 1_700_000_000));
    assert!(cache
        .lookup_updates(ProjectSource::Modrinth, target, vec![installed("1", "10")])
        .await
        .unwrap()
        .is_empty());
    assert!(cache
        .lookup_updates(
            ProjectSource::Curseforge,
            "1.21.4/neoforge",
            vec![installed("1", "10")]
        )
        .await
        .unwrap()
        .is_empty());
}
