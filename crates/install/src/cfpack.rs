use std::{collections::HashMap, io, path::Path};

use launcher_api::{ContentFile, PackFile, PackFileSource, PackFiles, Project};
use launcher_content::{ContentSource, HashedFile, Modrinth};
use tokio::fs;

use crate::{
    archive,
    error::{with_causes, InstallError},
    loader::GameVersion,
    pack::{Manifest, MANIFEST_ENTRY, ZIP_FILE},
};

/// The pack zip an instance of a CurseForge modpack keeps, as it was given to the launcher: the same name the zip of a release the app announces has, which such an instance never downloads.
pub(crate) const PACK_ZIP: &str = ZIP_FILE;

/// What the manifest of a pack zip in CurseForge's export format says, checked: the release, what it runs on, and the files it lists by their CurseForge IDs.
pub(crate) struct PackManifest {
    /// The manifest as the zip ships it, for the game folder.
    pub shipped: Vec<u8>,
    pub manifest: Manifest,
    pub game: GameVersion,
}

impl PackManifest {
    pub(crate) fn name(&self) -> &str {
        self.manifest.name.trim()
    }

    pub(crate) fn version(&self) -> &str {
        self.manifest.version.trim()
    }

    /// The IDs of the listed files, each once.
    pub(crate) fn file_ids(&self) -> Vec<u64> {
        self.manifest.file_ids()
    }
}

/// Reads the manifest of the pack zip at `path`. A file that is not a zip, or a zip without a manifest, is `NotAPack`, a manifest in a form this launcher does not read is `Pack`, and a pack with a loader this launcher does not install is refused by the loader's name. A file that cannot be read is `Disk`.
pub(crate) async fn read_manifest(path: &Path) -> Result<PackManifest, InstallError> {
    match fs::metadata(path).await {
        Ok(found) if found.is_file() => {}
        Ok(_) => return Err(InstallError::NotAPack),
        Err(error) => return Err(InstallError::Disk(error)),
    }
    let entries = match archive::entries(path).await {
        Ok(entries) => entries,
        Err(InstallError::Archive(error)) => {
            log::warn!("{} is not a zip file: {error}", path.display());
            return Err(InstallError::NotAPack);
        }
        Err(error) => return Err(error),
    };
    if !entries.iter().any(|entry| entry == MANIFEST_ENTRY) {
        log::warn!("{} has no {MANIFEST_ENTRY}", path.display());
        return Err(InstallError::NotAPack);
    }
    let (shipped, manifest) = Manifest::read(path).await.map_err(|error| match error {
        InstallError::Response(error) => {
            log::error!("the manifest of the pack zip cannot be read: {error}");
            InstallError::Pack
        }
        other => other,
    })?;
    let game = GameVersion::parse(&manifest.minecraft.version, manifest.loader())?;
    Ok(PackManifest {
        shipped,
        manifest,
        game,
    })
}

/// Reads the manifest of the pack zip an instance keeps. `PackFileGone` when the instance no longer has it.
pub(crate) async fn read_kept_manifest(instance: &Path) -> Result<PackManifest, InstallError> {
    match read_manifest(&instance.join(PACK_ZIP)).await {
        Err(InstallError::Disk(error)) if error.kind() == io::ErrorKind::NotFound => {
            Err(InstallError::PackFileGone)
        }
        read => read,
    }
}

/// What the Downloads page calls the pack zip of a release.
pub(crate) fn download_name(manifest: &PackManifest) -> String {
    format!("{}-{}.zip", manifest.name(), manifest.version())
}

/// Where each of these CurseForge files comes from, in the shape the app answers for its own packs: asked of `curseforge` at once, and of `modrinth` by hash for the files CurseForge does not hand out, whose byte-identical copy there is taken over a manual download. A file CurseForge does not know, or of a project this launcher places in no folder, comes back unresolved. `modrinth` not answering leaves the blocked files manual.
pub(crate) async fn resolve(
    ids: &[u64],
    curseforge: &impl ContentSource,
    modrinth: Option<&Modrinth>,
) -> Result<PackFiles, InstallError> {
    let mut resolved = PackFiles::default();
    if ids.is_empty() {
        return Ok(resolved);
    }
    let asked: Vec<String> = ids.iter().map(u64::to_string).collect();
    let asked: Vec<&str> = asked.iter().map(String::as_str).collect();
    let files = curseforge.files_by_id(&asked).await?;
    let mut project_ids: Vec<&str> = Vec::new();
    for file in &files {
        if !project_ids.contains(&file.project_id.as_str()) {
            project_ids.push(&file.project_id);
        }
    }
    let projects: HashMap<String, Project> = curseforge
        .projects(&project_ids)
        .await?
        .into_iter()
        .map(|project| (project.id.clone(), project))
        .collect();
    let blocked: Vec<HashedFile> = files
        .iter()
        .filter(|file| file.download.url.is_none())
        .map(|file| HashedFile {
            sha1: file.sha1.clone(),
            fingerprint: 0,
        })
        .collect();
    let elsewhere: HashMap<String, ContentFile> = match modrinth {
        Some(modrinth) if !blocked.is_empty() => match modrinth.identify(&blocked).await {
            Ok(found) => found
                .into_iter()
                .map(|found| (found.sha1, found.file))
                .collect(),
            Err(error) => {
                log::warn!(
                    "Modrinth did not say whether it has the {} files CurseForge blocks: {}",
                    blocked.len(),
                    with_causes(&error)
                );
                HashMap::new()
            }
        },
        _ => HashMap::new(),
    };
    for id in ids {
        let placed = files
            .iter()
            .find(|file| file.id == id.to_string())
            .and_then(|file| {
                let project = projects.get(&file.project_id)?;
                let folder = project.kind.folder()?;
                let project_id = file.project_id.parse().ok()?;
                let (source, url) = match &file.download.url {
                    Some(url) => (file.download.served_by.clone(), Some(url.clone())),
                    None => match elsewhere
                        .get(&file.sha1)
                        .and_then(|twin| twin.download.url.clone())
                    {
                        Some(url) => {
                            log::info!(
                                "{} is blocked on CurseForge, Modrinth serves the same file",
                                file.file_name
                            );
                            (PackFileSource::Modrinth, Some(url))
                        }
                        None => (PackFileSource::Manual, None),
                    },
                };
                Some(PackFile {
                    project_id,
                    file_id: *id,
                    file_name: file.file_name.clone(),
                    size: file.size,
                    sha1: file.sha1.clone(),
                    folder,
                    source: Some(source),
                    url,
                    page_url: Some(file.page_url.clone()),
                    project: Some(project.clone()),
                })
            });
        match placed {
            Some(file) => resolved.files.push(file),
            None => resolved.unresolved_file_ids.push(*id),
        }
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use launcher_api::{ContentKind, PackFolder, ProjectSource};

    use super::*;
    use crate::{
        manage::tests::FakeContent,
        pack::tests::{manifest_of, zip_of, MODS, OVERRIDES},
        testing::{archive_of, scratch_dir, Site},
    };

    #[tokio::test]
    async fn manifest_names_the_release_the_game_and_the_files_and_refuses_what_is_no_pack() {
        let folder = scratch_dir("cfpack-read");
        std::fs::create_dir_all(&folder).unwrap();
        let loader = "neoforge-21.1.249";
        let mut listed_twice = MODS.to_vec();
        listed_twice.push(MODS[0]);
        let zip = folder.join("pack.zip");
        std::fs::write(
            &zip,
            zip_of(&manifest_of("1.21.1", loader, &listed_twice), OVERRIDES),
        )
        .unwrap();

        let manifest = read_manifest(&zip).await.unwrap();

        assert_eq!(manifest.name(), "Createrington");
        assert_eq!(manifest.version(), "1.3.3");
        assert_eq!(manifest.game.minecraft, "1.21.1");
        assert_eq!(
            manifest.game.loader.as_ref().map(|loader| loader.id()),
            Some(loader.to_owned())
        );
        assert_eq!(
            manifest.file_ids(),
            [11, 12, 13, 14],
            "a file listed twice counts once"
        );
        assert_eq!(download_name(&manifest), "Createrington-1.3.3.zip");

        let text = folder.join("notes.txt");
        std::fs::write(&text, b"not a zip").unwrap();
        assert!(matches!(
            read_manifest(&text).await,
            Err(InstallError::NotAPack)
        ));
        let other = folder.join("other.zip");
        std::fs::write(&other, archive_of(&[("readme.txt", b"hi")])).unwrap();
        assert!(matches!(
            read_manifest(&other).await,
            Err(InstallError::NotAPack)
        ));
        let broken = folder.join("broken.zip");
        std::fs::write(&broken, archive_of(&[(MANIFEST_ENTRY, b"{\"files\": 1}")])).unwrap();
        assert!(matches!(
            read_manifest(&broken).await,
            Err(InstallError::Pack)
        ));
        let liteloader = folder.join("liteloader.zip");
        std::fs::write(
            &liteloader,
            zip_of(&manifest_of("1.21.1", "liteloader-1.12.2", &MODS), &[]),
        )
        .unwrap();
        assert!(matches!(
            read_manifest(&liteloader).await,
            Err(InstallError::UnsupportedLoader(id)) if id == "liteloader-1.12.2"
        ));
        assert!(
            matches!(read_manifest(&folder).await, Err(InstallError::NotAPack)),
            "a folder is no pack"
        );
        assert!(matches!(
            read_kept_manifest(&folder.join("nowhere")).await,
            Err(InstallError::PackFileGone)
        ));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[tokio::test]
    async fn files_are_placed_by_their_projects_folder_and_the_rest_comes_back_unresolved() {
        let site = Site::open().await;
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("1011", "create", ContentKind::Mod)
            .project("1013", "faithful", ContentKind::Resourcepack)
            .project("1099", "a-pack", ContentKind::Modpack)
            .file(&site, "1011", "11", "create.jar", Some(b"create mod"), &[])
            .file(&site, "1013", "13", "faithful.zip", Some(b"textures"), &[])
            .file(&site, "1011", "21", "blocked.jar", None, &[])
            .file(&site, "1099", "99", "pack.zip", Some(b"zip"), &[])
            .file(&site, "7", "70", "orphan.jar", Some(b"orphan"), &[]);

        let resolved = resolve(&[11, 21, 13, 99, 70, 5], &curseforge, None)
            .await
            .unwrap();

        assert_eq!(resolved.unresolved_file_ids, [99, 70, 5]);
        let ids: Vec<u64> = resolved.files.iter().map(|file| file.file_id).collect();
        assert_eq!(ids, [11, 21, 13], "in the order asked");
        let create = &resolved.files[0];
        assert_eq!(create.project_id, 1011);
        assert_eq!(create.folder, PackFolder::Mods);
        assert_eq!(create.source, Some(PackFileSource::Curseforge));
        assert_eq!(
            create.url.as_deref(),
            Some(site.url("/content/create.jar").as_str())
        );
        assert_eq!(
            create.page_url.as_deref(),
            Some("https://site.example/files/11")
        );
        assert_eq!(
            create.project.as_ref().map(|project| project.slug.as_str()),
            Some("create")
        );
        let blocked = &resolved.files[1];
        assert_eq!(blocked.source, Some(PackFileSource::Manual));
        assert_eq!(blocked.url, None);
        assert_eq!(resolved.files[2].folder, PackFolder::Resourcepacks);
        assert_eq!(
            curseforge.asked(),
            [
                r#"files by id ["11", "21", "13", "99", "70", "5"]"#,
                r#"projects ["1011", "1013", "1099", "7"]"#
            ]
        );
        assert!(resolve(&[], &curseforge, None)
            .await
            .unwrap()
            .files
            .is_empty());
        assert_eq!(curseforge.asked().len(), 2, "nothing is asked for no files");
    }
}
