use super::*;

struct ByHand {
    installer: Installer,
    source: crate::pack::tests::FakeSource,
    instance: PathBuf,
    alpha: Vec<u8>,
    beta: Vec<u8>,
    shader: Vec<u8>,
    modrinth: FakeContent,
    curseforge: FakeContent,
    by_hand: [&'static str; 4],
    _site: Site,
    _root: launcher_testing::Scratch,
}

async fn files_put_in_by_hand(test: &str) -> ByHand {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer(test).await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let alpha = jar("alpha");
    let beta = jar("beta");
    let shader = b"a shader somebody downloaded".to_vec();
    std::fs::write(instance.join("mods/alpha.jar"), &alpha).unwrap();
    std::fs::write(instance.join("mods/beta.jar"), &beta).unwrap();
    std::fs::write(instance.join("mods/gamma.jar"), jar("gamma")).unwrap();
    std::fs::write(instance.join("shaderpacks/Dropped.zip"), &shader).unwrap();
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("AANobbMI", "alpha", ContentKind::Mod)
        .project("both-m", "beta", ContentKind::Mod)
        .file(
            &site,
            "AANobbMI",
            "alpha-v1",
            "alpha.jar",
            Some(&alpha),
            &[("libm", true)],
        );
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("2000", "beta", ContentKind::Mod)
        .project("3000", "shader", ContentKind::Shader)
        .file(&site, "2000", "8001", "beta-newer.jar", Some(b"newer"), &[])
        .file(&site, "2000", "8000", "beta-cf.jar", Some(&beta), &[])
        .file(&site, "3000", "9000", "Shader.zip", Some(&shader), &[]);
    let by_hand = [
        "mods/alpha.jar",
        "mods/beta.jar",
        "mods/gamma.jar",
        "shaderpacks/Dropped.zip",
    ];
    ByHand {
        installer,
        source,
        instance,
        alpha,
        beta,
        shader,
        modrinth,
        curseforge,
        by_hand,
        _site: site,
        _root: root,
    }
}

#[tokio::test]
async fn files_put_there_by_hand_are_asked_about_but_not_recorded_while_the_instance_is_busy() {
    let ByHand {
        installer,
        source,
        instance,
        modrinth,
        curseforge,
        by_hand,
        _site,
        _root,
        ..
    } = files_put_in_by_hand("manage-identify-busy").await;

    let held = {
        let _running = installer.claim().unwrap();
        installer
            .listing()
            .contents(&source, &modrinth, &curseforge, false)
            .await
            .unwrap()
            .items
    };
    assert!(
        held.iter()
            .filter(|item| by_hand.contains(&item.entry.path.as_str()))
            .all(|item| item.entry.origin == ContentOrigin::ByHand),
        "while the instance is busy nothing is recorded"
    );
    assert_eq!(modrinth.asked(), ["identify 4"]);
    assert_eq!(curseforge.asked(), ["identify 3"]);
    assert!(added_record(&instance).await.files.is_empty());
}

#[tokio::test]
async fn files_put_there_by_hand_are_matched_by_hash_on_modrinth_first_and_curseforge_for_the_rest()
{
    let ByHand {
        installer,
        source,
        instance,
        alpha,
        beta,
        shader,
        modrinth,
        curseforge,
        _site,
        _root,
        ..
    } = files_put_in_by_hand("manage-identify").await;
    installer
        .listing()
        .contents(&source, &modrinth, &curseforge, false)
        .await
        .unwrap();

    let listed = installer
        .listing()
        .contents(&source, &modrinth, &curseforge, false)
        .await
        .unwrap()
        .items;

    assert_eq!(modrinth.asked().len(), 1, "every answer was remembered");
    assert_eq!(curseforge.asked().len(), 1);
    let item = |path: &str| {
        listed
            .iter()
            .find(|item| item.entry.path == path)
            .unwrap_or_else(|| panic!("{path} is listed"))
    };
    let source_of = |path: &str| match &item(path).entry.origin {
        ContentOrigin::Added { source, .. } => Some(source.clone()),
        _ => None,
    };
    assert_eq!(
        source_of("mods/alpha.jar"),
        Some(AddedSource::Modrinth {
            project_id: "AANobbMI".into(),
            version_id: "alpha-v1".into(),
        }),
        "a matched file is recorded as added from the site that matched it"
    );
    assert_eq!(item("mods/alpha.jar").title, "Project alpha");
    assert_eq!(item("mods/alpha.jar").author.as_deref(), Some("author"));
    assert_eq!(item("mods/alpha.jar").version.as_deref(), Some("1.0"));
    assert_eq!(
        source_of("mods/beta.jar"),
        Some(AddedSource::Curseforge {
            project_id: 2000,
            file_id: 8000,
        }),
        "CurseForge answers for what Modrinth does not know"
    );
    assert_eq!(
        source_of("shaderpacks/Dropped.zip"),
        Some(AddedSource::Curseforge {
            project_id: 3000,
            file_id: 9000,
        })
    );
    assert_eq!(item("shaderpacks/Dropped.zip").title, "Project shader");
    assert_eq!(item("mods/gamma.jar").entry.origin, ContentOrigin::ByHand);
    assert_eq!(item("mods/gamma.jar").title, "gamma");
    let record = added_record(&instance).await;
    type Recorded = (String, u64, Sha1, Vec<(String, bool)>);
    let recorded: Vec<Recorded> = record
        .files
        .iter()
        .map(|file| {
            (
                file.path.clone(),
                file.size,
                file.sha1,
                file.dependencies
                    .iter()
                    .map(|dependency| (dependency.project_id.clone(), dependency.required))
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        recorded,
        [
            (
                "mods/alpha.jar".to_owned(),
                alpha.len() as u64,
                Sha1::of(&alpha),
                vec![("libm".to_owned(), true)]
            ),
            (
                "mods/beta.jar".to_owned(),
                beta.len() as u64,
                Sha1::of(&beta),
                Vec::new()
            ),
            (
                "shaderpacks/Dropped.zip".to_owned(),
                shader.len() as u64,
                Sha1::of(&shader),
                Vec::new()
            ),
        ],
        "the record holds the file as the site described it"
    );
}

#[tokio::test]
async fn a_file_matched_by_hash_is_replaced_and_offered_a_newer_file_like_any_added_file() {
    let ByHand {
        installer,
        source,
        modrinth,
        curseforge,
        _site,
        _root,
        ..
    } = files_put_in_by_hand("manage-identify-then-add").await;
    installer
        .listing()
        .contents(&source, &modrinth, &curseforge, false)
        .await
        .unwrap();

    let plan = installer
        .adding()
        .content_plan(&modrinth, "alpha-v1", None)
        .await
        .unwrap();
    assert_eq!(
        plan.replaces.as_deref(),
        Some("mods/alpha.jar"),
        "the recorded file is replaced by an install of its project like any added file"
    );
    let updates = installer
        .manage()
        .content_updates(&curseforge, false, ReleaseLevel::Release)
        .await
        .unwrap();
    let newer: Vec<(String, String)> = updates
        .updates
        .iter()
        .map(|update| (update.path.clone(), update.newest.file_id.clone()))
        .collect();
    assert_eq!(
        newer,
        [("mods/beta.jar".to_owned(), "8001".to_owned())],
        "the recorded file is offered the newer file of its project"
    );
}

#[tokio::test]
async fn a_hash_no_site_knew_is_asked_about_again_after_a_day_and_a_recorded_one_never() {
    let ByHand {
        installer,
        source,
        modrinth,
        curseforge,
        _site,
        _root,
        ..
    } = files_put_in_by_hand("manage-identify-again").await;
    installer
        .listing()
        .contents(&source, &modrinth, &curseforge, false)
        .await
        .unwrap();

    installer.shared.cache.backdate(UNKNOWN_FOR_SECS + 1).await;
    installer
        .listing()
        .contents(&source, &modrinth, &curseforge, false)
        .await
        .unwrap();
    let identifications = |asked: Vec<String>| -> Vec<String> {
        asked
            .into_iter()
            .filter(|asked| asked.starts_with("identify"))
            .collect()
    };
    assert_eq!(
        identifications(modrinth.asked()),
        ["identify 4", "identify 1"],
        "a hash no site knew is asked about again after a day, the recorded ones never"
    );
    assert_eq!(
        identifications(curseforge.asked()),
        ["identify 3", "identify 1"]
    );
}

#[tokio::test]
async fn files_of_a_pack_listed_by_hash_are_matched_on_modrinth_by_the_hash_of_the_record() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = pack_file_installer("manage-identify-pack-file", "1.0.0").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = installer.instance.folder().to_owned();
    std::fs::rename(
        instance.join("mods/sodium.jar"),
        instance.join("mods/sodium.jar.disabled"),
    )
    .unwrap();
    let newer = jar("sodium");
    std::fs::write(instance.join("mods/sodium-newer.jar"), &newer).unwrap();
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("AANobbMI", "sodium", ContentKind::Mod)
        .file(
            &site,
            "AANobbMI",
            "sodium-v1",
            "sodium.jar",
            Some(b"sodium mod"),
            &[],
        )
        .file(
            &site,
            "AANobbMI",
            "sodium-v2",
            "sodium-newer.jar",
            Some(&newer),
            &[],
        );
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("4000", "faithful", ContentKind::Resourcepack)
        .file(
            &site,
            "4000",
            "9100",
            "faithful.zip",
            Some(b"textures"),
            &[],
        );

    let listed = installer
        .listing()
        .contents(&source, &modrinth, &curseforge, false)
        .await
        .unwrap()
        .items;

    assert_eq!(
        modrinth.asked(),
        ["identify 4"],
        "the pack's files are asked about together with the file put there by hand"
    );
    assert!(
        curseforge.asked().is_empty(),
        "a pack's file is asked about on Modrinth only"
    );
    let item = |items: &[ContentItem], path: &str| {
        items
            .iter()
            .find(|item| item.entry.path == path)
            .cloned()
            .unwrap_or_else(|| panic!("{path} is listed"))
    };
    let of_pack = |matched| ContentOrigin::Pack {
        file_id: None,
        project_id: None,
        source: None,
        replaced_by: None,
        matched,
    };
    let sodium = item(&listed, "mods/sodium.jar.disabled");
    assert_eq!(
        sodium.entry.origin,
        of_pack(Some(Identified {
            source: ProjectSource::Modrinth,
            project_id: "AANobbMI".into(),
            file_id: "sodium-v1".into(),
        })),
        "a file switched off is matched by the hash the record has for it"
    );
    assert_eq!(sodium.title, "Project sodium");
    assert_eq!(sodium.author.as_deref(), Some("author"));
    assert_eq!(
        item(&listed, "mods/lithium.jar").entry.origin,
        of_pack(None)
    );
    assert_eq!(item(&listed, "mods/lithium.jar").title, "lithium");
    assert_eq!(
        item(&listed, "resourcepacks/faithful.zip").entry.origin,
        of_pack(None)
    );
    assert_eq!(
        item(&listed, "mods/sodium-newer.jar").entry.origin,
        ContentOrigin::ByHand,
        "a file put there by hand of a project the pack holds is left as it is"
    );
    assert!(added_record(&instance).await.files.is_empty());

    let again = installer
        .listing()
        .contents(&source, &modrinth, &curseforge, false)
        .await
        .unwrap()
        .items;

    assert_eq!(
        modrinth.asked().len(),
        1,
        "the matches and Modrinth's word on the rest are remembered"
    );
    assert!(curseforge.asked().is_empty());
    assert_eq!(
        item(&again, "mods/sodium.jar.disabled").title,
        "Project sodium"
    );
}

#[tokio::test]
async fn a_site_that_does_not_answer_leaves_the_files_unmatched_until_it_does() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-identify-failing").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let alpha = jar("alpha");
    std::fs::write(instance.join("mods/alpha.jar"), &alpha).unwrap();
    std::fs::write(instance.join("mods/gamma.jar"), jar("gamma")).unwrap();
    let silent = FakeContent::new(ProjectSource::Modrinth).down();
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("2000", "alpha", ContentKind::Mod)
        .file(&site, "2000", "8000", "alpha-cf.jar", Some(&alpha), &[]);
    let origin_of = |items: &[crate::content::ContentItem], path: &str| {
        items
            .iter()
            .find(|item| item.entry.path == path)
            .unwrap()
            .entry
            .origin
            .clone()
    };

    let listed = installer
        .listing()
        .contents(&source, &silent, &curseforge, false)
        .await
        .unwrap()
        .items;

    assert_eq!(
        origin_of(&listed, "mods/alpha.jar"),
        ContentOrigin::ByHand,
        "while Modrinth does not answer, CurseForge is not asked, so nothing is decided"
    );
    assert_eq!(silent.asked(), ["identify 2"]);
    assert!(curseforge.asked().is_empty());

    installer
        .listing()
        .contents(&source, &silent, &curseforge, false)
        .await
        .unwrap();
    assert_eq!(
        silent.asked(),
        ["identify 2"],
        "a site that failed is left alone for a while"
    );
    assert!(curseforge.asked().is_empty());

    installer.backoffs().modrinth_failed_at = None;
    let blank = FakeContent::new(ProjectSource::Modrinth);
    let listed = installer
        .listing()
        .contents(&source, &blank, &curseforge, false)
        .await
        .unwrap()
        .items;
    assert!(
        matches!(
            origin_of(&listed, "mods/alpha.jar"),
            ContentOrigin::Added {
                source: AddedSource::Curseforge { file_id: 8000, .. },
                ..
            }
        ),
        "once Modrinth has answered, CurseForge answers for what Modrinth does not know"
    );
    assert_eq!(blank.asked(), ["identify 2"]);
    assert_eq!(curseforge.asked(), ["identify 2"]);
    installer
        .listing()
        .contents(&source, &blank, &curseforge, false)
        .await
        .unwrap();
    assert_eq!(blank.asked(), ["identify 2"], "the unknown one waits a day");
    assert_eq!(curseforge.asked(), ["identify 2"]);
}

#[tokio::test]
async fn a_match_of_a_project_the_modpack_holds_already_is_left_as_it_is() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-identify-held").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let twin_a = jar("twin-a");
    let twin_b = jar("twin-b");
    std::fs::write(instance.join("mods/twin-a.jar"), &twin_a).unwrap();
    std::fs::write(instance.join("mods/twin-b.jar"), &twin_b).unwrap();
    std::fs::write(instance.join("mods/create-copy.jar"), b"create mod").unwrap();
    let modrinth = FakeContent::new(ProjectSource::Modrinth);
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("2000", "twin", ContentKind::Mod)
        .project("1011", "create", ContentKind::Mod)
        .file(&site, "2000", "8000", "twin-a.jar", Some(&twin_a), &[])
        .file(&site, "2000", "8001", "twin-b.jar", Some(&twin_b), &[])
        .file(
            &site,
            "1011",
            "6000",
            "create.jar",
            Some(b"create mod"),
            &[],
        );

    let listed = installer
        .listing()
        .contents(&source, &modrinth, &curseforge, false)
        .await
        .unwrap()
        .items;

    let origin_of = |path: &str| {
        listed
            .iter()
            .find(|item| item.entry.path == path)
            .unwrap()
            .entry
            .origin
            .clone()
    };
    assert!(
        matches!(
            origin_of("mods/twin-a.jar"),
            ContentOrigin::Added {
                source: AddedSource::Curseforge { file_id: 8000, .. },
                ..
            }
        ),
        "the first file of a project is recorded"
    );
    assert_eq!(
        origin_of("mods/twin-b.jar"),
        ContentOrigin::ByHand,
        "a second file of the same project is not: one entry per project"
    );
    assert_eq!(
        origin_of("mods/create-copy.jar"),
        ContentOrigin::ByHand,
        "a copy of a file the pack ships is not recorded: the pack's copy would take its place"
    );
    assert!(matches!(
        origin_of("mods/create.jar"),
        ContentOrigin::Pack { .. }
    ));
    let paths: Vec<String> = added_record(&instance)
        .await
        .files
        .iter()
        .map(|file| file.path.clone())
        .collect();
    assert_eq!(paths, ["mods/twin-a.jar"]);
}

#[tokio::test]
async fn a_release_that_ships_a_project_the_player_added_takes_its_place_and_says_so() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-custom-replaced").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1099", "extra", ContentKind::Mod)
        .project("394468", "sodium", ContentKind::Mod)
        .file(&site, "1099", "9000", "extra.jar", Some(b"extra"), &[])
        .file(
            &site,
            "394468",
            "6000",
            "sodium-cf.jar",
            Some(&jar("sodium")),
            &[],
        );
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("AANobbMI", "sodium", ContentKind::Mod)
        .project("shader-m", "shader", ContentKind::Shader)
        .file(
            &site,
            "AANobbMI",
            "sodium-v1",
            "sodium-modrinth.jar",
            Some(&jar("sodium")),
            &[],
        )
        .file(
            &site,
            "shader-m",
            "shader-m-v1",
            "shader-m.zip",
            Some(b"another shader with the same slug"),
            &[],
        );
    for (fake, id) in [(&curseforge, "9000"), (&modrinth, "sodium-v1")] {
        installer
            .adding()
            .content_install(fake, id, None, &[])
            .await
            .unwrap();
    }
    let shader_refused = installer
        .adding()
        .content_install(&modrinth, "shader-m-v1", None, &[])
        .await;
    assert!(matches!(
        shader_refused,
        Err(InstallError::ContentInPack(name)) if name == "Project shader"
    ));
    let shader_bytes = b"another shader with the same slug";
    std::fs::write(instance.join("shaderpacks/shader-m.zip"), shader_bytes).unwrap();
    let mut added = added_record(&instance).await;
    added.files.push(AddedFile {
        source: AddedSource::Modrinth {
            project_id: "shader-m".into(),
            version_id: "shader-m-v1".into(),
        },
        path: "shaderpacks/shader-m.zip".into(),
        size: shader_bytes.len() as u64,
        sha1: Sha1::of(shader_bytes),
        added_at: 1,
        dependencies: Vec::new(),
    });
    content::write_added(&instance, &added).await.unwrap();
    installer
        .shared
        .cache
        .remember(modrinth.projects.clone())
        .await;
    assert_eq!(
        names(&mods),
        [
            "create.jar",
            "extra.jar",
            "optional.jar.disabled",
            "sodium-modrinth.jar"
        ]
    );
    assert_eq!(added_record(&instance).await.files.len(), 3);
    let in_pack = installer
        .adding()
        .content_plan(&curseforge, "9000", None)
        .await
        .unwrap();
    assert_eq!(in_pack.replaces.as_deref(), Some("mods/extra.jar"));
    let elsewhere = installer
        .adding()
        .content_plan(&curseforge, "6000", None)
        .await;
    assert!(matches!(
        elsewhere,
        Err(InstallError::ContentAddedFrom { name, site: ProjectSource::Modrinth }) if name == "Project sodium"
    ));

    let sodium_jar: &'static [u8] = Box::leak(jar("sodium").into_boxed_slice());
    let release = [
        MODS[0],
        MODS[1],
        MODS[2],
        MODS[3],
        Listed::new(99, "extra-1.1.jar", b"extra one one"),
        Listed::new(50, "sodium.jar", sodium_jar),
    ];
    let release = pack_of(&site, &release, "1.3.4");
    let outcome = installer.modpack().install(&release).await.unwrap();

    assert_eq!(
        names(&mods),
        [
            "create.jar",
            "extra-1.1.jar",
            "optional.jar.disabled",
            "sodium.jar"
        ]
    );
    assert_eq!(
        names(&instance.join("shaderpacks")),
        ["shader-m.zip", "shader.zip"],
        "a shader that only shares its slug stays"
    );
    let mut replaced = outcome.replaced.clone();
    replaced.sort_by(|one, other| one.path.cmp(&other.path));
    assert_eq!(
        replaced,
        [
            pack::Replaced {
                name: "Project extra-1.1.jar".into(),
                path: "mods/extra.jar".into(),
            },
            pack::Replaced {
                name: "Project sodium.jar".into(),
                path: "mods/sodium-modrinth.jar".into(),
            },
        ]
    );
    let added = added_record(&instance).await;
    assert_eq!(added.files.len(), 1);
    assert_eq!(added.files[0].path, "shaderpacks/shader-m.zip");
    let listed = paths_and_origins(&installer).await;
    assert!(listed.contains(&("mods/sodium.jar".into(), true, "pack".into())));
    assert!(listed.contains(&("shaderpacks/shader-m.zip".into(), true, "added".into())));
    let refused = installer
        .adding()
        .content_plan(&modrinth, "sodium-v1", None)
        .await;
    assert!(matches!(refused, Err(InstallError::ContentInPack(name)) if name == "Project sodium"));
}
