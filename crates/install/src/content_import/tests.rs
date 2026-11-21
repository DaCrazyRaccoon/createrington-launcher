use launcher_api::{ContentKind, ProjectSource};

use super::*;
use crate::{
    installer::tests::{installer, pack, pack_of, InstallerSetup},
    manage::tests::FakeContent,
    pack::tests::Listed,
    testing::archive_of,
};

fn jar(mod_id: &str, version: &str) -> Vec<u8> {
    let toml = format!(
        "modLoader = \"javafml\"\nloaderVersion = \"[4,)\"\n[[mods]]\nmodId = \"{mod_id}\"\ndisplayName = \"Mod {mod_id}\"\nversion = \"{version}\"\n"
    );
    archive_of(&[("META-INF/neoforge.mods.toml", toml.as_bytes())])
}

fn shader() -> Vec<u8> {
    archive_of(&[("shaders/final.fsh", b"void main() {}")])
}

fn resource_pack() -> Vec<u8> {
    archive_of(&[(
        "pack.mcmeta",
        br#"{"pack":{"pack_format":34,"description":"Crisp textures"}}"#,
    )])
}

fn picked(folder: &Path, files: &[(&str, &[u8])]) -> Vec<String> {
    std::fs::create_dir_all(folder).unwrap();
    files
        .iter()
        .map(|(name, bytes)| {
            let path = folder.join(name);
            std::fs::write(&path, bytes).unwrap();
            path.to_string_lossy().into_owned()
        })
        .collect()
}

fn verdicts(files: &[ImportFile]) -> Vec<(&str, ImportVerdict)> {
    files
        .iter()
        .map(|file| (file.file_name.as_str(), file.verdict.clone()))
        .collect()
}

fn add(folder: PackFolder, replaces: Option<&str>) -> ImportVerdict {
    ImportVerdict::Add {
        folder,
        replaces: replaces.map(str::to_owned),
    }
}

#[tokio::test]
async fn picked_files_are_told_apart_matched_and_checked_against_the_instance() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("import-plan").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let instance = root.join("instances/dev");
    std::fs::write(instance.join("mods/own.jar"), jar("own", "1.0")).unwrap();
    std::fs::write(instance.join("mods/old-beta.jar"), jar("beta", "1.0")).unwrap();
    let alpha = jar("alpha", "2.1");
    let shader = shader();
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("AANobbMI", "alpha", ContentKind::Mod)
        .file(
            &site,
            "AANobbMI",
            "alpha-v2",
            "alpha.jar",
            Some(&alpha),
            &[],
        );
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("3000", "shader", ContentKind::Shader)
        .file(&site, "3000", "9000", "Shader.zip", Some(&shader), &[]);
    let modpack = archive_of(&[("manifest.json", b"{}"), ("overrides/", b"")]);
    let paths = picked(
        &root.join("downloads"),
        &[
            ("alpha.jar", &alpha),
            ("Sunlit.zip", &shader),
            ("Crisp.zip", &resource_pack()),
            ("own-copy.jar", &jar("own", "1.0")),
            ("beta-2.jar", &jar("beta", "2.0")),
            ("create.jar", &jar("create", "6.0")),
            ("alpha-again.jar", &alpha),
            ("Pack.zip", &modpack),
            ("Pack.mrpack", &modpack),
            ("notes.txt", b"notes"),
            ("broken.jar", b"not an archive"),
        ],
    );
    let mut asked = paths.clone();
    asked.push(paths[0].clone());
    asked.push(
        root.join("downloads/gone.jar")
            .to_string_lossy()
            .into_owned(),
    );

    let files = installer
        .content_import()
        .plan(&asked, &modrinth, &curseforge)
        .await
        .unwrap();

    assert_eq!(
        verdicts(&files),
        [
            ("alpha.jar", add(PackFolder::Mods, None)),
            ("Sunlit.zip", add(PackFolder::Shaderpacks, None)),
            ("Crisp.zip", add(PackFolder::Resourcepacks, None)),
            (
                "own-copy.jar",
                ImportVerdict::Installed {
                    at: "mods/own.jar".into()
                }
            ),
            (
                "beta-2.jar",
                add(PackFolder::Mods, Some("mods/old-beta.jar"))
            ),
            (
                "create.jar",
                ImportVerdict::InModpack {
                    at: "mods/create.jar".into()
                }
            ),
            (
                "alpha-again.jar",
                ImportVerdict::Twice {
                    of: "alpha.jar".into()
                }
            ),
            ("Pack.zip", ImportVerdict::Modpack),
            ("Pack.mrpack", ImportVerdict::Modpack),
            ("notes.txt", ImportVerdict::Unsupported),
            ("broken.jar", ImportVerdict::Unreadable),
            ("gone.jar", ImportVerdict::Unreadable),
        ],
        "each path once, in the order given"
    );
    let file = |name: &str| files.iter().find(|file| file.file_name == name).unwrap();
    assert_eq!(file("alpha.jar").title, "Project alpha");
    assert_eq!(file("alpha.jar").version.as_deref(), Some("2.1"));
    assert_eq!(
        file("alpha.jar")
            .project
            .as_ref()
            .map(|project| &project.source),
        Some(&ProjectSource::Modrinth)
    );
    assert_eq!(file("Sunlit.zip").title, "Project shader");
    assert_eq!(file("Crisp.zip").title, "Crisp");
    assert_eq!(file("Crisp.zip").project, None);
    assert_eq!(file("beta-2.jar").title, "Mod beta");
    assert_eq!(file("alpha.jar").size, alpha.len() as u64);
    assert_eq!(modrinth.asked(), ["identify 6"]);
    assert_eq!(
        curseforge.asked(),
        ["identify 5"],
        "CurseForge is asked about what Modrinth does not know"
    );
}

#[tokio::test]
async fn added_files_are_copied_in_matched_ones_recorded_and_replaced_ones_taken_out() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("import-add").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let instance = root.join("instances/dev");
    std::fs::write(
        instance.join("mods/old-beta.jar.disabled"),
        jar("beta", "1.0"),
    )
    .unwrap();
    let alpha = jar("alpha", "2.1");
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("AANobbMI", "alpha", ContentKind::Mod)
        .file(
            &site,
            "AANobbMI",
            "alpha-v2",
            "alpha.jar",
            Some(&alpha),
            &[("libm", true)],
        );
    let curseforge = FakeContent::new(ProjectSource::Curseforge);
    let paths = picked(
        &root.join("downloads"),
        &[
            ("alpha.jar", &alpha),
            ("Crisp.zip", &resource_pack()),
            ("beta-2.jar", &jar("beta", "2.0")),
            ("create.jar", &jar("create", "6.0")),
        ],
    );

    let done = installer
        .content_import()
        .add(&paths, &modrinth, &curseforge)
        .await
        .unwrap();

    assert_eq!(
        done.installed,
        [
            "mods/alpha.jar",
            "resourcepacks/Crisp.zip",
            "mods/beta-2.jar.disabled"
        ],
        "a file that replaces a switched off one is switched off too"
    );
    assert_eq!(done.skipped, ["create.jar"]);
    assert_eq!(
        std::fs::read(instance.join("mods/alpha.jar")).unwrap(),
        alpha
    );
    assert!(!instance.join("mods/old-beta.jar.disabled").exists());
    assert!(std::fs::read(instance.join("mods/create.jar")).unwrap() != jar("create", "6.0"));
    assert!(
        root.join("downloads/alpha.jar").exists(),
        "the picked file stays"
    );
    assert!(!instance.join(CONTENT_STAGING_DIR).exists());
    let added = content::added(&instance).await.unwrap();
    assert_eq!(added.files.len(), 1, "only the matched file is recorded");
    assert_eq!(added.files[0].path, "mods/alpha.jar");
    assert_eq!(
        added.files[0].source,
        AddedSource::Modrinth {
            project_id: "AANobbMI".into(),
            version_id: "alpha-v2".into(),
        }
    );
    assert_eq!(added.files[0].sha1, Sha1::of(&alpha));
    assert_eq!(added.files[0].dependencies.len(), 1);
}

#[tokio::test]
async fn a_file_takes_the_place_of_the_entry_at_its_name_before_another_of_its_mod() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("import-name-first").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let instance = root.join("instances/dev");
    std::fs::write(
        instance.join("mods/jei-1.0.jar.disabled"),
        jar("jei", "1.0"),
    )
    .unwrap();
    std::fs::write(instance.join("mods/jei-2.0.jar"), jar("jei", "2.0")).unwrap();
    let site_of = || FakeContent::new(ProjectSource::Modrinth);
    let picked_jar = jar("jei", "2.0-fixed");
    let paths = picked(&root.join("downloads"), &[("jei-2.0.jar", &picked_jar)]);

    let files = installer
        .content_import()
        .plan(&paths, &site_of(), &site_of())
        .await
        .unwrap();
    assert_eq!(
        verdicts(&files),
        [(
            "jei-2.0.jar",
            add(PackFolder::Mods, Some("mods/jei-2.0.jar"))
        )],
        "the entry at the name is the one in the way, whichever copy of the mod comes first"
    );

    let done = installer
        .content_import()
        .add(&paths, &site_of(), &site_of())
        .await
        .unwrap();
    assert_eq!(done.installed, ["mods/jei-2.0.jar"]);
    assert_eq!(
        std::fs::read(instance.join("mods/jei-2.0.jar")).unwrap(),
        picked_jar
    );
    assert!(instance.join("mods/jei-1.0.jar.disabled").exists());
}

#[tokio::test]
async fn a_file_named_like_a_player_file_of_a_pack_mod_is_left_out() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("import-pack-mod").await;
    let create: &'static [u8] = Box::leak(jar("create", "6.0").into_boxed_slice());
    let release = pack_of(&site, &[Listed::new(11, "create.jar", create)], "1.3.4");
    installer.modpack().install(&release).await.unwrap();
    let instance = root.join("instances/dev");
    std::fs::write(instance.join("mods/own.jar"), jar("own", "1.0")).unwrap();
    let site_of = || FakeContent::new(ProjectSource::Modrinth);
    let paths = picked(
        &root.join("downloads"),
        &[("own.jar", &jar("create", "6.1"))],
    );

    let files = installer
        .content_import()
        .plan(&paths, &site_of(), &site_of())
        .await
        .unwrap();

    assert_eq!(
        verdicts(&files),
        [(
            "own.jar",
            ImportVerdict::InModpack {
                at: "mods/create.jar".into()
            }
        )]
    );
}

#[tokio::test]
async fn adding_waits_while_the_instance_is_busy() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("import-busy").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let site_of = || FakeContent::new(ProjectSource::Modrinth);
    let paths = picked(&root.join("downloads"), &[("Crisp.zip", &resource_pack())]);

    let result = {
        let _running = installer.claim().unwrap();
        installer
            .content_import()
            .add(&paths, &site_of(), &site_of())
            .await
    };

    assert!(matches!(result, Err(InstallError::InProgress)));
    assert!(!root.join("instances/dev/resourcepacks/Crisp.zip").exists());
}
