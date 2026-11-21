use launcher_testing::Scratch;
use serde_json::{json, Value};

use super::*;

fn file_of(folder: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(folder.join(INSTANCE_FILE)).unwrap()).unwrap()
}

fn folders(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root.join("instances"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The one instance of the dev channel in `root`, in a folder the player gave a name of their own.
pub(crate) async fn first_instance(root: &Path) -> Instance {
    let folder = root.join("instances/dev");
    std::fs::create_dir_all(&folder).unwrap();
    let stored = Stored {
        id: InstanceId::new(),
        name: CREATERINGTON.into(),
        channel: Channel::Dev,
        origin: StoredOrigin::Createrington,
        slug: Some(MAIN_PACK_SLUG.into()),
        created_at: launcher_core::time::seconds_now(),
        project: None,
        unnamed_folder: false,
    };
    marker::write(&folder.join(INSTANCE_FILE), &stored)
        .await
        .unwrap();
    let mut instances = Instances::new(root, Channel::Dev).list().await.unwrap();
    assert_eq!(instances.len(), 1);
    instances.remove(0)
}

/// One more instance of the dev channel in `root`.
pub(crate) async fn another_instance(root: &Path, name: &str) -> Instance {
    let origin = Origin::Createrington {
        slug: MAIN_PACK_SLUG.into(),
    };
    Instances::new(root, Channel::Dev)
        .create(name, origin, None, false)
        .await
        .unwrap()
}

fn project(name: &str) -> Project {
    Project {
        source: launcher_api::ProjectSource::Curseforge,
        id: "995001".into(),
        slug: "createrington-pack".into(),
        kind: launcher_api::ContentKind::named("modpack"),
        name: name.into(),
        summary: Some("A synthetic test pack".into()),
        author: Some("author".into()),
        icon_url: Some("https://media.example/pack.png".into()),
        url: "https://www.curseforge.com/minecraft/modpacks/createrington-pack".into(),
        latest_files: Vec::new(),
    }
}

#[tokio::test]
async fn an_instance_is_named_after_the_project_it_is_described_with() {
    let root = Scratch::new("instance-describe");
    let instances = Instances::new(&root, Channel::Dev);
    let first = instances.list().await.unwrap().remove(0);
    assert_eq!(first.project, None);
    assert_eq!(file_of(first.folder()).get("project"), None);
    let pack = project(" Createrington Pack ");

    assert!(first.describe(&pack).await.unwrap());
    assert!(!first.describe(&pack).await.unwrap());

    let described = instances.find(&first.id).await.unwrap();
    assert_eq!(described.name, "Createrington Pack");
    assert_eq!(described.folder(), first.folder());
    assert_eq!(file_of(first.folder())["channel"], json!("dev"));
    assert_eq!(
        file_of(first.folder())["project"],
        json!({
            "name": "Createrington Pack",
            "summary": "A synthetic test pack",
            "iconUrl": "https://media.example/pack.png",
            "url": "https://www.curseforge.com/minecraft/modpacks/createrington-pack",
        })
    );
    assert_eq!(
        serde_json::to_value(&described).unwrap()["project"],
        file_of(first.folder())["project"]
    );

    let renamed = project("Createrington Pack: Reloaded");
    assert!(described.describe(&renamed).await.unwrap());
    assert_eq!(
        instances.find(&first.id).await.unwrap().name,
        "Createrington Pack: Reloaded"
    );
    assert_eq!(instances.list().await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_project_without_a_name_or_an_icon_leaves_the_instance_its_own() {
    let root = Scratch::new("instance-describe-bare");
    let instances = Instances::new(&root, Channel::Dev);
    let first = instances.list().await.unwrap().remove(0);
    let bare = Project {
        icon_url: Some(String::new()),
        ..project("  ")
    };

    assert!(first.describe(&bare).await.unwrap());

    let described = instances.find(&first.id).await.unwrap();
    assert_eq!(described.name, "Createrington");
    assert_eq!(described.project.unwrap().icon_url, None);
    assert!(!first.describe(&bare).await.unwrap());
}

#[tokio::test]
async fn an_instance_whose_stored_project_cannot_be_read_is_still_that_instance() {
    let root = Scratch::new("instance-project-unreadable");
    let folder = root.join("instances").join("Createrington Pack");
    for (number, unreadable) in [json!("createrington"), json!({ "name": 7 }), json!(null)]
        .into_iter()
        .enumerate()
    {
        std::fs::create_dir_all(&folder).unwrap();
        let stored = json!({
            "format": 1,
            "id": "described-before",
            "name": "Createrington Pack",
            "channel": "dev",
            "origin": { "source": "createrington" },
            "createdAt": 1_790_000_000,
            "project": unreadable,
        });
        std::fs::write(
            folder.join(INSTANCE_FILE),
            serde_json::to_vec(&stored).unwrap(),
        )
        .unwrap();
        let instances = Instances::new(&root, Channel::Dev);

        let listed = instances.list().await.unwrap();

        assert_eq!(listed.len(), 1, "project {number}");
        assert_eq!(listed[0].folder(), folder);
        assert_eq!(listed[0].name, "Createrington Pack");
        assert_eq!(listed[0].project, None);
        assert_eq!(folders(&root), ["Createrington Pack"]);

        assert!(listed[0]
            .describe(&project("Createrington Pack"))
            .await
            .unwrap());
        let healed = instances.find(&listed[0].id).await.unwrap();
        assert_eq!(healed.project.unwrap().name, "Createrington Pack");
    }
}

#[tokio::test]
async fn an_instance_from_before_packs_had_names_is_the_main_pack() {
    let root = Scratch::new("instance-slug");
    let folder = |name: &str| root.join("instances").join(name);
    for (name, slug) in [("Old", None), ("Test", Some("test-server"))] {
        std::fs::create_dir_all(folder(name)).unwrap();
        let mut stored = json!({
            "format": 1,
            "id": name,
            "name": name,
            "channel": "dev",
            "origin": { "source": "createrington" },
            "createdAt": 1_790_000_000,
        });
        if let Some(slug) = slug {
            stored["slug"] = json!(slug);
        }
        std::fs::write(
            folder(name).join(INSTANCE_FILE),
            serde_json::to_vec(&stored).unwrap(),
        )
        .unwrap();
    }
    let instances = Instances::new(&root, Channel::Dev);

    let listed = instances.list().await.unwrap();

    let slugs: Vec<_> = listed.iter().map(Instance::pack_slug).collect();
    assert_eq!(slugs, [Some("createrington"), Some("test-server")]);
    let old = &listed[0];
    assert!(old.describe(&project("Createrington Pack")).await.unwrap());
    assert_eq!(file_of(old.folder())["slug"], json!("createrington"));
    assert_eq!(
        instances.find(&listed[1].id).await.unwrap().pack_slug(),
        Some("test-server")
    );
}

#[tokio::test]
async fn a_pack_gets_an_instance_of_its_own_once() {
    let root = Scratch::new("instance-of-pack");
    let instances = Instances::new(&root, Channel::Dev);
    let main = instances.list().await.unwrap().remove(0);

    let test = instances
        .of_pack("test-server", " Test server ", None)
        .await
        .unwrap();

    assert_ne!(test.id, main.id);
    assert_eq!(test.pack_slug(), Some("test-server"));
    assert_eq!(test.name, "Test server");
    assert_eq!(test.project, None);
    assert_eq!(test.folder(), root.join("instances/Test server"));
    assert!(!test.waits_for_its_name());
    assert_eq!(file_of(test.folder())["slug"], json!("test-server"));
    assert_eq!(file_of(test.folder()).get("unnamedFolder"), None);
    assert_eq!(std::fs::read_dir(test.folder()).unwrap().count(), 1);

    let again = instances
        .of_pack("test-server", "Renamed", None)
        .await
        .unwrap();
    assert_eq!(again, test);
    assert_eq!(
        instances.of_pack("createrington", "x", None).await.unwrap(),
        main
    );
    assert_eq!(instances.list().await.unwrap(), [main, test]);
    assert_eq!(folders(&root), ["Createrington", "Test server"]);
}

#[tokio::test]
async fn a_new_instance_of_a_pack_is_named_after_its_project() {
    let root = Scratch::new("instance-of-pack-project");
    let instances = Instances::new(&root, Channel::Dev);
    let pack = project("Createrington Test: Snapshot");

    let test = instances
        .of_pack(
            "test-server",
            "Test server",
            Some(InstanceProject::of(&pack)),
        )
        .await
        .unwrap();

    assert_eq!(test.name, "Createrington Test: Snapshot");
    assert_eq!(
        test.folder(),
        root.join("instances/Createrington Test Snapshot")
    );
    assert_eq!(test.project, Some(InstanceProject::of(&pack)));
    assert_eq!(instances.find(&test.id).await.unwrap(), test);
    assert!(!test.describe(&pack).await.unwrap());

    let nameless = instances
        .of_pack(
            "nameless",
            "Nameless",
            Some(InstanceProject {
                name: " ".into(),
                summary: None,
                icon_url: Some(String::new()),
                url: "https://www.curseforge.com/minecraft/modpacks/nameless".into(),
            }),
        )
        .await
        .unwrap();
    assert_eq!(nameless.name, "Nameless");
    assert_eq!(nameless.folder(), root.join("instances/Nameless"));
    assert_eq!(
        nameless
            .project
            .as_ref()
            .map(|project| project.name.as_str()),
        Some("")
    );
    assert_eq!(
        nameless
            .project
            .as_ref()
            .and_then(|project| project.icon_url.as_deref()),
        None
    );

    let padded = instances
        .of_pack(
            "padded",
            "Padded",
            Some(InstanceProject {
                name: " Padded Pack ".into(),
                summary: None,
                icon_url: None,
                url: "https://www.curseforge.com/minecraft/modpacks/padded".into(),
            }),
        )
        .await
        .unwrap();
    assert_eq!(padded.name, "Padded Pack");
    assert_eq!(padded.folder(), root.join("instances/Padded Pack"));
}

#[tokio::test]
async fn a_pack_asked_for_first_in_a_new_channel_comes_after_createrington() {
    let root = Scratch::new("instance-of-pack-first");
    let instances = Instances::new(&root, Channel::Dev);

    let test = instances
        .of_pack("test-server", "Test server", None)
        .await
        .unwrap();

    let listed = instances.list().await.unwrap();
    let slugs: Vec<_> = listed.iter().map(Instance::pack_slug).collect();
    assert_eq!(slugs, [Some("createrington"), Some("test-server")]);
    assert!(listed[0].waits_for_its_name());
    assert_eq!(listed[1], test);
    assert_eq!(
        instances.of_pack("createrington", "x", None).await.unwrap(),
        listed[0]
    );
}

#[tokio::test]
async fn a_channel_without_an_instance_gets_an_empty_one_for_createrington() {
    let root = Scratch::new("instance-first");
    let instances = Instances::new(&root, Channel::Staging);

    let listed = instances.list().await.unwrap();

    assert_eq!(listed.len(), 1);
    let instance = &listed[0];
    let folder = root.join("instances").join("Createrington");
    assert_eq!(instance.folder(), folder);
    assert_eq!(instance.folder_name(), "Createrington");
    assert_eq!(instance.name, "Createrington");
    assert_eq!(
        instance.origin,
        Origin::Createrington {
            slug: "createrington".into()
        }
    );
    assert!(instance.created_at > 0);
    assert!(instance.usable().is_ok());
    assert_eq!(
        file_of(&folder),
        json!({
            "format": 1,
            "id": instance.id,
            "name": "Createrington",
            "channel": "staging",
            "origin": { "source": "createrington" },
            "slug": "createrington",
            "createdAt": instance.created_at,
            "unnamedFolder": true,
        })
    );
    assert!(instance.waits_for_its_name());
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);

    assert_eq!(instances.list().await.unwrap(), listed);
    assert_eq!(folders(&root), ["Createrington"]);
}

#[tokio::test]
async fn no_channel_puts_its_name_on_the_folder() {
    for channel in [Channel::Dev, Channel::Staging, Channel::Production] {
        let root = Scratch::new(&format!("instance-channel-{channel:?}"));

        let listed = Instances::new(&root, channel).list().await.unwrap();

        assert_eq!(listed[0].folder(), root.join("instances/Createrington"));
    }
}

#[tokio::test]
async fn a_game_folder_without_an_instance_file_is_left_as_it_is() {
    let root = Scratch::new("instance-no-file");
    let folder = root.join("instances").join("staging");
    std::fs::create_dir_all(folder.join("mods")).unwrap();
    std::fs::write(folder.join("pack.json"), b"{\"version\":\"1.3.3\"}").unwrap();
    std::fs::write(folder.join("mods/create.jar"), b"create").unwrap();

    let listed = Instances::new(&root, Channel::Staging)
        .list()
        .await
        .unwrap();

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].folder(), root.join("instances/Createrington"));
    assert!(!folder.join(INSTANCE_FILE).exists());
    assert_eq!(folders(&root), ["Createrington", "staging"]);
}

#[tokio::test]
async fn an_instance_another_channel_left_in_the_folder_is_not_listed() {
    let root = Scratch::new("instance-channels");
    let staging = Instances::new(&root, Channel::Staging);
    let production = Instances::new(&root, Channel::Production);

    let tester = staging.list().await.unwrap();
    let player = production.list().await.unwrap();

    assert_eq!(player.len(), 1);
    assert_eq!(player[0].folder(), root.join("instances/Createrington (2)"));
    assert_ne!(player[0].id, tester[0].id);
    assert_eq!(staging.list().await.unwrap(), tester);
    assert!(matches!(
        staging.find(&player[0].id).await,
        Err(InstallError::UnknownInstance)
    ));
    assert_eq!(production.find(&player[0].id).await.unwrap(), player[0]);
}

#[tokio::test]
async fn a_folder_name_that_is_taken_gets_a_number() {
    let root = Scratch::new("instance-taken");
    std::fs::create_dir_all(root.join("instances/Createrington/saves")).unwrap();
    std::fs::write(root.join("instances/Createrington (2)"), b"a file").unwrap();

    let listed = Instances::new(&root, Channel::Dev).list().await.unwrap();

    assert_eq!(listed[0].folder(), root.join("instances/Createrington (3)"));
    assert!(!root.join("instances/Createrington/instance.json").exists());
}

#[tokio::test]
async fn an_empty_folder_of_that_name_is_taken_over() {
    let root = Scratch::new("instance-empty-folder");
    std::fs::create_dir_all(root.join("instances/Createrington")).unwrap();

    let listed = Instances::new(&root, Channel::Dev).list().await.unwrap();

    assert_eq!(listed[0].folder(), root.join("instances/Createrington"));
    assert_eq!(folders(&root), ["Createrington"]);
}

fn waiting(root: &Path, folder: &str, format: u32) -> PathBuf {
    let folder = root.join("instances").join(folder);
    std::fs::create_dir_all(&folder).unwrap();
    let stored = json!({
        "format": format,
        "id": folder.file_name().unwrap().to_string_lossy(),
        "name": "Createrington Pack",
        "channel": "dev",
        "origin": { "source": "createrington" },
        "createdAt": 1_790_000_000,
        "project": {
            "name": "Createrington Pack",
            "summary": null,
            "iconUrl": null,
            "url": "https://www.curseforge.com/minecraft/modpacks/createrington-pack",
        },
        "unnamedFolder": true,
    });
    std::fs::write(
        folder.join(INSTANCE_FILE),
        serde_json::to_vec(&stored).unwrap(),
    )
    .unwrap();
    folder
}

#[tokio::test]
async fn the_folder_of_the_first_instance_is_named_after_its_modpack_once() {
    let root = Scratch::new("instance-name-folder");
    let instances = Instances::new(&root, Channel::Dev);
    let first = instances.list().await.unwrap().remove(0);
    let named_now = || instances.name_folder(&first.id);

    assert_eq!(named_now().await.unwrap(), Named::NotYet);
    assert_eq!(folders(&root), ["Createrington"]);

    let pack = project("Createrington Rails 'n Sails");
    first.describe(&pack).await.unwrap();
    assert_eq!(named_now().await.unwrap(), Named::Moved);

    let named = instances.find(&first.id).await.unwrap();
    let folder = root.join("instances/Createrington Rails 'n Sails");
    assert_eq!(named.folder(), folder);
    assert_eq!(named.name, "Createrington Rails 'n Sails");
    assert!(!named.waits_for_its_name());
    assert_eq!(file_of(&folder)["id"], json!(first.id));
    assert_eq!(file_of(&folder)["project"]["name"], json!(named.name));
    assert_eq!(file_of(&folder).get("unnamedFolder"), None);
    assert_eq!(folders(&root), ["Createrington Rails 'n Sails"]);

    named
        .describe(&project("Createrington Skies"))
        .await
        .unwrap();
    assert_eq!(named_now().await.unwrap(), Named::InPlace);

    let renamed = instances.find(&first.id).await.unwrap();
    assert_eq!(renamed.name, "Createrington Skies");
    assert_eq!(renamed.folder(), folder);
    assert_eq!(instances.list().await.unwrap(), [renamed]);
}

#[tokio::test]
async fn a_folder_that_has_the_name_of_the_modpack_already_stays_and_waits_no_longer() {
    let root = Scratch::new("instance-name-same");
    let instances = Instances::new(&root, Channel::Dev);
    let first = instances.list().await.unwrap().remove(0);
    first.describe(&project("createrington")).await.unwrap();

    let named = instances.name_folder(&first.id).await.unwrap();

    assert_eq!(named, Named::InPlace);
    assert_eq!(folders(&root), ["Createrington"]);
    let kept = instances.find(&first.id).await.unwrap();
    assert!(!kept.waits_for_its_name());
    assert_eq!(kept.name, "createrington");
}

#[tokio::test]
async fn a_folder_that_is_kept_waits_no_longer_and_is_never_moved() {
    let root = Scratch::new("instance-keep-folder");
    let instances = Instances::new(&root, Channel::Dev);
    let first = instances.list().await.unwrap().remove(0);
    let pack = project("Createrington Pack");
    first.describe(&pack).await.unwrap();

    assert!(first.keep_folder().await.unwrap());
    assert!(!first.keep_folder().await.unwrap());

    let kept = instances.find(&first.id).await.unwrap();
    assert!(!kept.waits_for_its_name());
    assert_eq!(kept.name, "Createrington Pack");
    assert_eq!(file_of(first.folder()).get("unnamedFolder"), None);
    let named = instances.name_folder(&first.id).await.unwrap();
    assert_eq!(named, Named::InPlace);
    assert_eq!(folders(&root), ["Createrington"]);
}

#[tokio::test]
async fn a_folder_whose_name_is_taken_gets_a_number() {
    let root = Scratch::new("instance-name-taken");
    std::fs::create_dir_all(root.join("instances/Createrington Pack/saves")).unwrap();
    std::fs::write(root.join("instances/Createrington Pack (2)"), b"a file").unwrap();
    let folder = waiting(&root, "Createrington", 1);
    let instances = Instances::new(&root, Channel::Dev);
    let id = instances.list().await.unwrap().remove(0).id;

    assert_eq!(instances.name_folder(&id).await.unwrap(), Named::Moved);

    assert!(!folder.exists());
    assert_eq!(
        instances.find(&id).await.unwrap().folder(),
        root.join("instances/Createrington Pack (3)")
    );
}

#[tokio::test]
async fn an_instance_that_does_not_wait_for_a_name_is_never_moved() {
    let root = Scratch::new("instance-name-own");
    let own = first_instance(&root).await;
    own.describe(&project("Createrington Pack")).await.unwrap();
    let newer = waiting(&root, "newer", 2);
    let instances = Instances::new(&root, Channel::Dev);
    let listed = instances.list().await.unwrap();
    let newer_id = &listed.iter().find(|one| one.folder() == newer).unwrap().id;

    for id in [&own.id, newer_id, &InstanceId::new()] {
        assert_eq!(instances.name_folder(id).await.unwrap(), Named::InPlace);
    }

    assert_eq!(folders(&root), ["dev", "newer"]);
    assert_eq!(file_of(&newer)["unnamedFolder"], json!(true));
}

#[tokio::test]
async fn a_copied_folder_is_an_instance_of_its_own() {
    let root = Scratch::new("instance-copy");
    let instances = Instances::new(&root, Channel::Dev);
    let first = instances.list().await.unwrap().remove(0);
    let copy = root.join("instances").join("Createrington - Copy");
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::copy(first.folder().join(INSTANCE_FILE), copy.join(INSTANCE_FILE)).unwrap();

    let listed = instances.list().await.unwrap();

    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0], first);
    assert_eq!(listed[1].folder(), copy);
    assert_ne!(listed[1].id, first.id);
    assert_eq!(file_of(&copy)["id"], json!(listed[1].id));
    assert_eq!(file_of(first.folder())["id"], json!(first.id));
    assert!(listed[0].waits_for_its_name());
    assert!(!listed[1].waits_for_its_name());
    assert_eq!(file_of(&copy).get("unnamedFolder"), None);
    assert_eq!(instances.list().await.unwrap(), listed);
    assert_eq!(instances.find(&listed[1].id).await.unwrap(), listed[1]);
}

#[cfg(any(windows, target_os = "macos"))]
#[tokio::test]
async fn a_copy_whose_name_comes_first_does_not_take_the_place_of_the_original() {
    let root = Scratch::new("instance-copy-first");
    let instances = Instances::new(&root, Channel::Dev);
    let first = instances.list().await.unwrap().remove(0);
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let copy = root.join("instances").join("Backup");
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::copy(first.folder().join(INSTANCE_FILE), copy.join(INSTANCE_FILE)).unwrap();
    std::fs::metadata(&copy)
        .and_then(|found| found.created())
        .expect("this system says when a folder was made");

    let listed = instances.list().await.unwrap();

    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0], first);
    assert_eq!(listed[1].folder(), copy);
    assert_ne!(listed[1].id, first.id);
    assert_eq!(file_of(first.folder())["id"], json!(first.id));
}

#[tokio::test]
async fn finding_an_instance_creates_nothing() {
    let root = Scratch::new("instance-find");
    let instances = Instances::new(&root, Channel::Dev);
    let unknown = InstanceId::new();

    assert!(matches!(
        instances.find(&unknown).await,
        Err(InstallError::UnknownInstance)
    ));
    assert!(!root.join("instances").exists());

    let created = instances.list().await.unwrap().remove(0);
    assert_eq!(instances.find(&created.id).await.unwrap(), created);

    std::fs::remove_dir_all(created.folder()).unwrap();
    assert!(matches!(
        instances.find(&created.id).await,
        Err(InstallError::UnknownInstance)
    ));
}

#[cfg(unix)]
#[tokio::test]
async fn a_folder_that_vanishes_while_the_list_is_read_is_left_out() {
    let root = Scratch::new("instance-vanished");
    let folder = root.join("instances").join("Createrington");
    std::fs::create_dir_all(&folder).unwrap();
    let mut entries = fs::read_dir(root.join("instances")).await.unwrap();
    let entry = entries.next_entry().await.unwrap().unwrap();
    std::fs::remove_dir_all(&folder).unwrap();

    assert!(found_metadata(&entry).await.is_none());
}

#[tokio::test]
async fn an_instance_of_a_newer_launcher_is_listed_and_left_as_it_is() {
    let root = Scratch::new("instance-newer");
    let folder = root.join("instances").join("Createrington");
    std::fs::create_dir_all(&folder).unwrap();
    let newer = json!({
        "format": 2,
        "id": "made-by-a-newer-launcher",
        "name": "Createrington",
        "channel": "dev",
        "origin": { "source": "createrington" },
        "createdAt": 1_790_000_000,
        "somethingNew": true,
    });
    let written = serde_json::to_vec(&newer).unwrap();
    std::fs::write(folder.join(INSTANCE_FILE), &written).unwrap();

    let listed = Instances::new(&root, Channel::Dev).list().await.unwrap();

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].folder(), folder);
    assert!(matches!(
        listed[0].usable(),
        Err(InstallError::NewerLauncher)
    ));
    assert_eq!(std::fs::read(folder.join(INSTANCE_FILE)).unwrap(), written);
    assert_eq!(folders(&root), ["Createrington"]);
}

#[tokio::test]
async fn instances_that_cannot_be_read_say_so_and_not_that_the_disk_is_full() {
    let root = Scratch::new("instance-unlisted");
    std::fs::write(root.join("instances"), b"not a folder").unwrap();

    let result = Instances::new(&root, Channel::Dev).list().await;

    let error = result.unwrap_err();
    assert!(matches!(error, InstallError::Unlisted(_)), "{error:?}");
    let failure = crate::InstallFailure::from(error);
    assert_eq!(failure.kind, crate::InstallFailureKind::Disk);
    assert!(
        failure.message.contains("data folder"),
        "{}",
        failure.message
    );
}

#[tokio::test]
async fn an_instance_file_that_cannot_be_read_is_an_error_and_stays_as_it_is() {
    let root = Scratch::new("instance-reread");
    let origin = Origin::Modrinth {
        project_id: Some("1KVo5zza".into()),
        version_id: Some("packVers".into()),
    };
    let instance = Instances::new(&root, Channel::Dev)
        .create_pack("Fabulously Optimized", origin, None)
        .await
        .unwrap();
    let file = instance.folder().join(INSTANCE_FILE);
    let written = std::fs::read(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();

    let unreadable = [
        instance.hold_pack_version("newVers0").await,
        instance.describe(&project("Fabulously Optimized")).await,
        instance.keep_folder().await,
    ];

    for result in unreadable {
        assert!(matches!(result, Err(InstallError::Disk(_))), "{result:?}");
    }
    std::fs::remove_dir(&file).unwrap();
    assert!(matches!(
        instance.hold_pack_version("newVers0").await,
        Err(InstallError::Disk(error)) if error.kind() == io::ErrorKind::NotFound
    ));

    let damaged: [&[u8]; 3] = [
        b"{ not json",
        br#"{"format":"two","id":"kept"}"#,
        br#"{"id":"kept"}"#,
    ];
    for bytes in damaged {
        std::fs::write(&file, bytes).unwrap();
        let result = instance.hold_pack_version("newVers0").await;
        assert!(
            matches!(
                result,
                Err(InstallError::Disk(ref error)) if error.kind() == io::ErrorKind::InvalidData
            ),
            "{result:?}"
        );
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
    }

    let mut newer: Value = serde_json::from_slice(&written).unwrap();
    newer["format"] = json!(Stored::FORMAT + 1);
    let newer = serde_json::to_vec(&newer).unwrap();
    std::fs::write(&file, &newer).unwrap();
    assert!(matches!(
        instance.hold_pack_version("newVers0").await,
        Err(InstallError::NewerLauncher)
    ));
    assert_eq!(std::fs::read(&file).unwrap(), newer);

    std::fs::write(&file, &written).unwrap();
    assert!(instance.hold_pack_version("newVers0").await.unwrap());
    assert_eq!(
        file_of(instance.folder())["origin"]["versionId"],
        json!("newVers0")
    );
}

#[tokio::test]
async fn a_folder_without_a_readable_instance_file_is_not_an_instance() {
    let root = Scratch::new("instance-unreadable");
    let broken = root.join("instances").join("dev-broken");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join(INSTANCE_FILE), b"{ not json").unwrap();
    std::fs::create_dir_all(root.join("instances/dev-plain/saves")).unwrap();
    let before = root.join("instances").join("dev");
    std::fs::create_dir_all(&before).unwrap();
    let unknown = br#"{"id":"kept","name":"Other","channel":"dev","origin":{"source":"somewhere-new"},"createdAt":1}"#;
    std::fs::write(before.join(INSTANCE_FILE), unknown).unwrap();

    let listed = Instances::new(&root, Channel::Dev).list().await.unwrap();

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].folder(), root.join("instances/Createrington"));
    assert_eq!(
        std::fs::read(broken.join(INSTANCE_FILE)).unwrap(),
        b"{ not json"
    );
    assert_eq!(std::fs::read(before.join(INSTANCE_FILE)).unwrap(), unknown);
}

#[test]
fn a_folder_is_named_as_its_modpack_is() {
    for name in [
        "Createrington",
        "Createrington Rails 'n Sails",
        "All the Mods 10!",
        "Čeština",
        "Console",
        "COM10",
        "v1.2 (beta)",
    ] {
        assert_eq!(folder_name(name), name);
    }
}

#[test]
fn a_folder_name_leaves_out_what_a_file_system_refuses() {
    assert_eq!(
        folder_name("Createrington: Reloaded"),
        "Createrington Reloaded"
    );
    assert_eq!(folder_name("  All  the\tMods\n10  "), "All the Mods 10");
    assert_eq!(folder_name("a<b>c\"d/e\\f|g?h*i"), "a b c d e f g h i");
    assert_eq!(folder_name("../..\\evil"), "evil");
    assert_eq!(folder_name("Pack v1."), "Pack v1");
    assert_eq!(folder_name(".hidden"), "hidden");
    for nameless in ["", "???", "...", " . ", "\u{7}"] {
        assert_eq!(folder_name(nameless), "Modpack", "{nameless:?}");
    }
}

#[test]
fn a_folder_is_never_named_as_a_device_is() {
    for (name, folder) in [
        ("CON", "_CON"),
        ("nul", "_nul"),
        ("Aux.old", "_Aux.old"),
        ("PRN .txt", "_PRN .txt"),
        ("com1", "_com1"),
        ("LPT9.pack", "_LPT9.pack"),
        ("COM²", "_COM²"),
    ] {
        assert_eq!(folder_name(name), folder);
    }
}

#[test]
fn a_long_folder_name_is_cut_at_a_character() {
    let long = folder_name(&"abc ".repeat(40));
    assert_eq!(long.chars().count(), FOLDER_NAME_LENGTH - 1);
    assert!(long.ends_with("abc"));

    let accented = folder_name(&"š".repeat(100));
    assert_eq!(accented.chars().count(), FOLDER_NAME_LENGTH);
}

#[test]
fn a_folder_name_fits_a_file_system_that_counts_bytes() {
    let trains = folder_name(&"🚂".repeat(100));

    assert_eq!(trains.len(), FOLDER_NAME_BYTES);
    assert_eq!(trains.chars().count(), FOLDER_NAME_BYTES / 4);
    let previous_log = format!("game-{}.previous.log", numbered(&trains, 99));
    assert!(previous_log.len() <= 255, "{}", previous_log.len());

    let mixed = folder_name(&format!("{}é", "🚂".repeat(49)));
    assert_eq!(mixed.len(), 49 * 4 + 2);
    let cut = folder_name(&format!("{}éé🚂", "🚂".repeat(49)));
    assert_eq!(cut.len(), FOLDER_NAME_BYTES);
    assert!(cut.ends_with("éé"));
}

#[test]
fn a_taken_folder_name_is_counted_from_two() {
    assert_eq!(numbered("Createrington", 1), "Createrington");
    assert_eq!(numbered("Createrington", 2), "Createrington (2)");
    assert!(is_same_name("Createrington Pack", "createrington pack"));
    assert!(!is_same_name("Createrington", "Createrington (2)"));
}

#[test]
fn an_instance_is_told_to_the_ui_without_its_folder() {
    let instance = Instance {
        id: InstanceId("an-id".into()),
        name: "Createrington".into(),
        origin: Origin::Createrington {
            slug: "createrington".into(),
        },
        created_at: 1_790_000_000,
        project: None,
        folder: PathBuf::from("instances").join("Createrington"),
        newer: false,
        unnamed_folder: true,
    };

    assert_eq!(
        serde_json::to_value(&instance).unwrap(),
        json!({
            "id": "an-id",
            "name": "Createrington",
            "origin": { "source": "createrington", "slug": "createrington" },
            "createdAt": 1_790_000_000,
            "project": null,
        })
    );

    let custom = Instance {
        origin: Origin::Custom {
            minecraft_version: "1.21.1".into(),
            loader: None,
        },
        ..instance
    };
    assert_eq!(
        serde_json::to_value(&custom).unwrap()["origin"],
        json!({ "source": "custom", "minecraftVersion": "1.21.1", "loader": null })
    );

    let modrinth = Instance {
        origin: Origin::Modrinth {
            project_id: Some("1KVo5zza".into()),
            version_id: None,
        },
        ..custom
    };
    assert_eq!(
        serde_json::to_value(&modrinth).unwrap()["origin"],
        json!({ "source": "modrinth", "projectId": "1KVo5zza", "versionId": null })
    );
}

#[tokio::test]
async fn a_modrinth_instance_keeps_its_ids_and_project_and_is_read_without_them() {
    let root = Scratch::new("instance-modrinth");
    let instances = Instances::new(&root, Channel::Dev);
    let project = InstanceProject {
        name: "Fabulously Optimized".into(),
        summary: Some("Fast".into()),
        icon_url: None,
        url: "https://modrinth.com/modpack/fabulously-optimized".into(),
    };

    let known = instances
        .create_pack(
            "Fabulously Optimized",
            Origin::Modrinth {
                project_id: Some("1KVo5zza".into()),
                version_id: Some("packVers".into()),
            },
            Some(project.clone()),
        )
        .await
        .unwrap();
    let unknown = instances
        .create_pack(
            "My Pack",
            Origin::Modrinth {
                project_id: None,
                version_id: None,
            },
            None,
        )
        .await
        .unwrap();

    assert_eq!(known.pack_slug(), None);
    assert_eq!(known.folder(), root.join("instances/Fabulously Optimized"));
    assert!(!known.waits_for_its_name());
    assert_eq!(known.project, Some(project));
    assert_eq!(
        file_of(known.folder())["origin"],
        json!({ "source": "modrinth", "projectId": "1KVo5zza", "versionId": "packVers" })
    );
    assert_eq!(unknown.name, "My Pack");
    assert_eq!(unknown.project, None);
    assert_eq!(
        file_of(unknown.folder())["origin"],
        json!({ "source": "modrinth", "projectId": null, "versionId": null })
    );

    let by_hand = root.join("instances").join("By Hand");
    std::fs::create_dir_all(&by_hand).unwrap();
    let stored = json!({
        "format": 1,
        "id": "by-hand",
        "name": "By Hand",
        "channel": "dev",
        "origin": { "source": "modrinth" },
        "createdAt": 1_790_000_000,
    });
    std::fs::write(
        by_hand.join(INSTANCE_FILE),
        serde_json::to_vec(&stored).unwrap(),
    )
    .unwrap();

    let listed = instances.list().await.unwrap();

    assert_eq!(listed.len(), 3);
    assert!(listed.contains(&known));
    assert!(listed.contains(&unknown));
    let read = listed
        .iter()
        .find(|instance| instance.name == "By Hand")
        .unwrap();
    assert_eq!(
        read.origin,
        Origin::Modrinth {
            project_id: None,
            version_id: None,
        }
    );
}

#[tokio::test]
async fn a_custom_instance_is_made_for_its_game_and_has_no_pack() {
    let root = Scratch::new("instance-custom");
    let instances = Instances::new(&root, Channel::Dev);

    let plain = instances
        .create_custom(" Vanilla ", "1.21.1", None)
        .await
        .unwrap();
    let with_loader = instances
        .create_custom("", "1.21.1", Some("neoforge-21.1.249"))
        .await
        .unwrap();

    assert_eq!(plain.name, "Vanilla");
    assert_eq!(plain.pack_slug(), None);
    assert_eq!(
        plain.origin,
        Origin::Custom {
            minecraft_version: "1.21.1".into(),
            loader: None,
        }
    );
    assert_eq!(plain.folder(), root.join("instances/Vanilla"));
    assert!(!plain.waits_for_its_name());
    assert_eq!(
        file_of(plain.folder()),
        json!({
            "format": 1,
            "id": plain.id,
            "name": "Vanilla",
            "channel": "dev",
            "origin": { "source": "custom", "minecraftVersion": "1.21.1", "loader": null },
            "createdAt": plain.created_at,
        })
    );
    assert_eq!(with_loader.name, "Minecraft 1.21.1 with NeoForge 21.1.249");
    assert_eq!(
        file_of(with_loader.folder())["origin"],
        json!({ "source": "custom", "minecraftVersion": "1.21.1", "loader": "neoforge-21.1.249" })
    );

    let listed = instances.list().await.unwrap();
    assert_eq!(listed.len(), 2);
    assert!(listed.contains(&plain));
    assert!(listed.contains(&with_loader));
    assert_eq!(instances.find(&plain.id).await.unwrap(), plain);
    let main = instances
        .of_pack("createrington", "Createrington", None)
        .await
        .unwrap();
    assert_ne!(main.id, plain.id);
    assert_eq!(main.pack_slug(), Some("createrington"));
    assert_eq!(instances.list().await.unwrap().len(), 3);
}

#[tokio::test]
async fn a_custom_instance_with_a_loader_this_launcher_does_not_install_is_refused() {
    let root = Scratch::new("instance-custom-loader");
    let instances = Instances::new(&root, Channel::Dev);

    let refused = instances
        .create_custom("LiteLoader", "1.21.1", Some("liteloader-1.12.2"))
        .await;

    assert!(matches!(
        refused,
        Err(InstallError::UnsupportedLoader(name)) if name == "liteloader-1.12.2"
    ));
    assert!(!root.join("instances").exists());
}

#[tokio::test]
async fn a_custom_instance_written_by_hand_is_read() {
    let root = Scratch::new("instance-custom-by-hand");
    let folder = root.join("instances").join("Vanilla 1.19");
    std::fs::create_dir_all(&folder).unwrap();
    let stored = json!({
        "format": 1,
        "id": "by-hand",
        "name": "Vanilla 1.19",
        "channel": "dev",
        "origin": { "source": "custom", "minecraftVersion": "1.19", "loader": null },
        "createdAt": 1_790_000_000,
    });
    std::fs::write(
        folder.join(INSTANCE_FILE),
        serde_json::to_vec(&stored).unwrap(),
    )
    .unwrap();

    let listed = Instances::new(&root, Channel::Dev).list().await.unwrap();

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "Vanilla 1.19");
    assert_eq!(
        listed[0].origin,
        Origin::Custom {
            minecraft_version: "1.19".into(),
            loader: None,
        }
    );
    assert_eq!(folders(&root), ["Vanilla 1.19"]);
}
