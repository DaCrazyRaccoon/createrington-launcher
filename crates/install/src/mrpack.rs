use std::{
    collections::{hash_map::Entry, HashMap},
    io,
    path::Path,
};

use serde::Deserialize;
use tokio::fs;

use crate::{
    archive,
    download::{Downloader, Hosts},
    error::InstallError,
    layout::safe_relative,
    loader::GameVersion,
    marker::InstalledFile,
    pack::{self, PackRecord},
    plan::{self, ListedFile, Listing},
};

/// The pack file an instance of a Modrinth modpack keeps, as it was given to the launcher.
pub(crate) const PACK_FILE: &str = "pack.mrpack";
pub(crate) const INDEX_ENTRY: &str = "modrinth.index.json";
const FORMAT_VERSION: u64 = 1;
const GAME: &str = "minecraft";
const OVERRIDES: &str = "overrides/";
const CLIENT_OVERRIDES: &str = "client-overrides/";
const SERVER_OVERRIDES: &str = "server-overrides/";
const UNSUPPORTED: &str = "unsupported";
const MINECRAFT: &str = "minecraft";
/// The loaders the format names in a pack's dependencies, each with the prefix a pack manifest gives the loader. A loader this launcher does not install is refused by that name.
const LOADERS: [(&str, &str); 4] = [
    ("neoforge", "neoforge-"),
    ("fabric-loader", "fabric-"),
    ("forge", "forge-"),
    ("quilt-loader", "quilt-"),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Index {
    format_version: u64,
    game: String,
    version_id: String,
    name: String,
    #[serde(default)]
    files: Vec<IndexFile>,
    #[serde(default)]
    dependencies: HashMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndexFile {
    path: String,
    hashes: Hashes,
    #[serde(default)]
    env: Option<Env>,
    #[serde(default)]
    downloads: Vec<String>,
    file_size: u64,
}

#[derive(Deserialize)]
struct Hashes {
    #[serde(default)]
    sha1: Option<String>,
}

#[derive(Deserialize)]
struct Env {
    #[serde(default)]
    client: Option<String>,
}

/// What the index of a pack file says, checked: the release, what it runs on, and the files the game on this computer needs, each with the addresses the pack offers it from.
pub(crate) struct PackIndex {
    pub version: String,
    pub name: String,
    pub game: GameVersion,
    files: Vec<IndexedFile>,
}

impl PackIndex {
    /// How many files the game on this computer needs from the pack.
    pub(crate) fn file_count(&self) -> usize {
        self.files.len()
    }
}

struct IndexedFile {
    file: InstalledFile,
    downloads: Vec<String>,
}

/// Reads the index of the pack file at `path`. A file that is not a Modrinth pack is `NotAPack`, one in a form this launcher does not read is `Pack`, a pack with a loader this launcher does not install is refused by the loader's name, and a listed file outside the game folder is `UnsafePath`. A file that cannot be read is `Disk`.
pub(crate) async fn read_index(path: &Path) -> Result<PackIndex, InstallError> {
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
    if !entries.iter().any(|entry| entry == INDEX_ENTRY) {
        log::warn!("{} has no {INDEX_ENTRY}", path.display());
        return Err(InstallError::NotAPack);
    }
    let json = archive::read(path, &[INDEX_ENTRY]).await?.remove(0);
    let index: Index = serde_json::from_slice(&json).map_err(|error| {
        log::error!("the index of the pack file cannot be read: {error}");
        InstallError::Pack
    })?;
    index_of(index)
}

/// Reads the index of the pack file an instance keeps. `PackFileGone` when the instance no longer has it.
pub(crate) async fn read_kept_index(instance: &Path) -> Result<PackIndex, InstallError> {
    match read_index(&instance.join(PACK_FILE)).await {
        Err(InstallError::Disk(error)) if error.kind() == io::ErrorKind::NotFound => {
            Err(InstallError::PackFileGone)
        }
        read => read,
    }
}

fn index_of(index: Index) -> Result<PackIndex, InstallError> {
    if index.format_version != FORMAT_VERSION || index.game != GAME {
        log::error!(
            "the pack file is format {} for {:?}, this launcher reads format {FORMAT_VERSION} for {GAME}",
            index.format_version,
            index.game
        );
        return Err(InstallError::Pack);
    }
    let Some(minecraft) = index.dependencies.get(MINECRAFT) else {
        log::error!("the pack file names no Minecraft version");
        return Err(InstallError::Pack);
    };
    let mut named = LOADERS.iter().filter_map(|(dependency, prefix)| {
        let version = index.dependencies.get(*dependency)?;
        Some(format!("{prefix}{version}"))
    });
    let loader = named.next();
    if let Some(other) = named.next() {
        log::warn!(
            "the pack file names more than one loader, {} is taken over {other}",
            loader.as_deref().unwrap_or_default()
        );
    }
    let game = GameVersion::parse(minecraft, loader.as_deref())?;
    let mut files = Vec::new();
    for file in index.files {
        let client = file.env.as_ref().and_then(|env| env.client.as_deref());
        if client == Some(UNSUPPORTED) {
            log::info!(
                "skipping {}, which the pack does not ship to the game",
                file.path
            );
            continue;
        }
        checked(&file.path)?;
        if pack::is_launcher_file(&file.path) {
            log::warn!(
                "skipping {} of the pack: the launcher keeps its own file there",
                file.path
            );
            continue;
        }
        let sha1 = file
            .hashes
            .sha1
            .as_deref()
            .and_then(|sha1| sha1.parse().ok())
            .ok_or_else(|| {
                log::error!("{} has no SHA-1 in the index", file.path);
                InstallError::Pack
            })?;
        files.push(IndexedFile {
            file: InstalledFile {
                path: file.path,
                size: file.file_size,
                sha1,
            },
            downloads: file.downloads,
        });
    }
    Ok(PackIndex {
        version: index.version_id,
        name: index.name,
        game,
        files,
    })
}

/// A path of the pack that stays inside the game folder on every OS: relative, with forward slashes only.
fn checked(path: &str) -> Result<(), InstallError> {
    if path.contains('\\') {
        return Err(InstallError::UnsafePath);
    }
    safe_relative(path).ok_or(InstallError::UnsafePath)?;
    Ok(())
}

/// The release as the pack file at `path` holds it, for `pack::plan_listed`: every listed file with the first of its addresses that `downloader` takes, and the overrides read from the file, the client's over the common ones and the server's left out. A file without an address on a host the format allows is refused before anything is downloaded.
pub(crate) async fn listing(
    path: &Path,
    index: PackIndex,
    downloader: &Downloader,
) -> Result<Listing, InstallError> {
    let mut refused = Vec::new();
    let mut files = Vec::new();
    for IndexedFile { file, downloads } in index.files {
        let url = downloads
            .iter()
            .find(|url| downloader.admits(Hosts::ModrinthPack, url));
        match url {
            Some(url) => files.push(ListedFile {
                file,
                url: url.clone(),
                hosts: Hosts::ModrinthPack,
            }),
            None => {
                log::error!(
                    "{} is offered from no host a Modrinth pack may list ({} addresses)",
                    file.path,
                    downloads.len()
                );
                refused.push(pack::file_name(&file.path));
            }
        }
    }
    if !refused.is_empty() {
        return Err(InstallError::Refused(refused));
    }

    let mut shipped: HashMap<String, (String, String, bool)> = HashMap::new();
    for entry in archive::entries(path).await? {
        let (relative, client) = if let Some(relative) = entry.strip_prefix(CLIENT_OVERRIDES) {
            (relative, true)
        } else if let Some(relative) = entry.strip_prefix(OVERRIDES) {
            (relative, false)
        } else {
            if entry.starts_with(SERVER_OVERRIDES) {
                log::debug!("skipping {entry}, which is for a server");
            }
            continue;
        };
        if relative.is_empty() {
            continue;
        }
        checked(relative)?;
        if pack::is_launcher_file(relative) {
            log::warn!("skipping {relative} of the pack: the launcher keeps its own file there");
            continue;
        }
        match shipped.entry(pack::key(relative)) {
            Entry::Vacant(vacant) => {
                vacant.insert((relative.to_owned(), entry, client));
            }
            Entry::Occupied(mut taken) if client && !taken.get().2 => {
                taken.insert((relative.to_owned(), entry, client));
            }
            Entry::Occupied(_) => {}
        }
    }
    let mut shipped: Vec<(String, String)> = shipped
        .into_values()
        .map(|(relative, entry, _)| (relative, entry))
        .collect();
    shipped.sort();
    let overrides =
        plan::measure_overrides(path, &index.name, shipped, pack::MAX_OVERRIDES_BYTES).await?;
    Ok(Listing {
        record: PackRecord::of_pack_file(&index.version, &index.game),
        archive: path.to_owned(),
        files,
        overrides,
    })
}

/// What the Downloads page calls the pack file of a release.
pub(crate) fn download_name(index: &PackIndex) -> String {
    format!("{}-{}.mrpack", index.name.trim(), index.version)
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::{json, Value};

    use super::*;
    use crate::{
        hash::Sha1,
        loader::{Loader, LoaderKind},
        testing::{archive_of, scratch_dir, Site},
    };

    fn loader(kind: LoaderKind, version: &str) -> Loader {
        Loader {
            kind,
            version: version.into(),
        }
    }

    /// One file of a test pack: the bytes a site serves at `page`, listed at `path` in the game folder.
    #[derive(Clone, Copy)]
    pub(crate) struct Shipped {
        pub path: &'static str,
        pub contents: &'static [u8],
        pub page: &'static str,
    }

    pub(crate) const FILES: [Shipped; 3] = [
        Shipped {
            path: "mods/sodium.jar",
            contents: b"sodium mod",
            page: "/pack/sodium.jar",
        },
        Shipped {
            path: "mods/lithium.jar",
            contents: b"lithium mod",
            page: "/pack/lithium.jar",
        },
        Shipped {
            path: "resourcepacks/faithful.zip",
            contents: b"textures",
            page: "/pack/faithful.zip",
        },
    ];
    pub(crate) const FILES_BYTES: u64 = 10 + 11 + 8;

    pub(crate) fn dependencies(minecraft: &str, loader: Option<(&str, &str)>) -> Value {
        let mut dependencies = json!({ "minecraft": minecraft });
        if let Some((name, version)) = loader {
            dependencies[name] = json!(version);
        }
        dependencies
    }

    /// The index entry of a file served by `site`, with `env` when given.
    pub(crate) fn file_entry(site: &Site, file: &Shipped, env: Option<Value>) -> Value {
        site.page(file.page, file.contents);
        let mut entry = json!({
            "path": file.path,
            "hashes": { "sha1": Sha1::of(file.contents).to_string(), "sha512": "unused" },
            "downloads": [site.url(file.page)],
            "fileSize": file.contents.len(),
        });
        if let Some(env) = env {
            entry["env"] = env;
        }
        entry
    }

    pub(crate) fn index_json(version: &str, dependencies: Value, files: Vec<Value>) -> Value {
        json!({
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": version,
            "name": "Fabulously Optimized",
            "summary": "Fast and pretty",
            "files": files,
            "dependencies": dependencies,
        })
    }

    /// A pack file with this index and these overrides, each as `(entry, contents)` with its full entry name.
    pub(crate) fn pack_file(index: &Value, overrides: &[(&str, &[u8])]) -> Vec<u8> {
        let index = serde_json::to_vec(index).unwrap();
        let mut entries: Vec<(&str, &[u8])> = vec![(INDEX_ENTRY, &index)];
        entries.extend(overrides.iter().copied());
        archive_of(&entries)
    }

    /// A pack file of `FILES` for Minecraft 1.21.1 with NeoForge, written to `folder` as the instance keeps it.
    pub(crate) fn write_pack_file(site: &Site, folder: &Path, version: &str) -> Vec<u8> {
        let files = FILES
            .iter()
            .map(|file| file_entry(site, file, None))
            .collect();
        let dependencies = dependencies("1.21.1", Some(("neoforge", "21.1.249")));
        let pack = pack_file(
            &index_json(version, dependencies, files),
            &[
                ("overrides/config/sodium.toml", b"common settings"),
                ("client-overrides/config/sodium.toml", b"client settings"),
                ("overrides/options.txt", b"pack options"),
                ("server-overrides/server.properties", b"server only"),
            ],
        );
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join(PACK_FILE), &pack).unwrap();
        pack
    }

    fn index_of_json(index: Value) -> Result<PackIndex, InstallError> {
        index_of(serde_json::from_value(index).unwrap())
    }

    fn with_files(files: Vec<Value>) -> Value {
        index_json(
            "1.0.0",
            dependencies("1.21.1", Some(("fabric-loader", "0.16.5"))),
            files,
        )
    }

    fn listed(path: &str, sha1: &str, downloads: Vec<&str>, env: Option<&str>) -> Value {
        let mut entry = json!({
            "path": path,
            "hashes": { "sha1": sha1, "sha512": "unused" },
            "downloads": downloads,
            "fileSize": 7,
        });
        if let Some(client) = env {
            entry["env"] = json!({ "client": client, "server": "required" });
        }
        entry
    }

    const SHA1: &str = "a9993e364706816aba3e25717850c26c9cd0d89d";

    #[test]
    fn index_names_the_game_the_loader_and_the_files_the_game_needs() {
        let index = index_of_json(with_files(vec![
            listed(
                "mods/sodium.jar",
                SHA1,
                vec!["https://cdn.modrinth.com/a.jar"],
                Some("required"),
            ),
            listed(
                "mods/optional.jar",
                SHA1,
                vec!["https://cdn.modrinth.com/b.jar"],
                Some("optional"),
            ),
            listed(
                "mods/server-only.jar",
                SHA1,
                vec!["https://cdn.modrinth.com/c.jar"],
                Some("unsupported"),
            ),
            listed(
                "config/x.toml",
                SHA1,
                vec!["https://cdn.modrinth.com/x.toml"],
                None,
            ),
            listed(
                "pack.json",
                SHA1,
                vec!["https://cdn.modrinth.com/pack.json"],
                None,
            ),
        ]))
        .unwrap();

        assert_eq!(index.version, "1.0.0");
        assert_eq!(index.name, "Fabulously Optimized");
        assert_eq!(index.game.minecraft, "1.21.1");
        assert_eq!(
            index.game.loader,
            Some(loader(LoaderKind::Fabric, "0.16.5"))
        );
        let paths: Vec<_> = index
            .files
            .iter()
            .map(|file| file.file.path.as_str())
            .collect();
        assert_eq!(
            paths,
            ["mods/sodium.jar", "mods/optional.jar", "config/x.toml"]
        );
        assert_eq!(index.files[0].file.size, 7);
        assert_eq!(index.files[0].file.sha1, SHA1.parse().unwrap());
        assert_eq!(download_name(&index), "Fabulously Optimized-1.0.0.mrpack");

        let neoforge = index_of_json(index_json(
            "2",
            dependencies("1.21.1", Some(("neoforge", "21.1.249"))),
            vec![],
        ))
        .unwrap();
        assert_eq!(
            neoforge.game.loader,
            Some(loader(LoaderKind::NeoForge, "21.1.249"))
        );
        let forge = index_of_json(index_json(
            "3",
            dependencies("1.20.1", Some(("forge", "47.4.10"))),
            vec![],
        ))
        .unwrap();
        assert_eq!(
            forge.game.loader,
            Some(loader(LoaderKind::Forge, "47.4.10"))
        );
        let quilt = index_of_json(index_json(
            "4",
            dependencies("1.20.1", Some(("quilt-loader", "0.29.2"))),
            vec![],
        ))
        .unwrap();
        assert_eq!(quilt.game.loader, Some(loader(LoaderKind::Quilt, "0.29.2")));
        let plain = index_of_json(index_json("5", dependencies("1.21.1", None), vec![])).unwrap();
        assert_eq!(plain.game.loader, None);
    }

    #[test]
    fn loader_versions_this_launcher_does_not_install_and_broken_indexes_are_refused() {
        let refused = index_of_json(index_json(
            "1",
            dependencies("1.21.1", Some(("quilt-loader", "../0.29.2"))),
            vec![],
        ));
        assert!(
            matches!(refused, Err(InstallError::UnsupportedLoader(id)) if id == "quilt-../0.29.2")
        );
        let broken = [
            json!({ "formatVersion": 2, "game": "minecraft", "versionId": "1", "name": "x", "files": [], "dependencies": { "minecraft": "1.21.1" } }),
            json!({ "formatVersion": 1, "game": "another", "versionId": "1", "name": "x", "files": [], "dependencies": { "minecraft": "1.21.1" } }),
            json!({ "formatVersion": 1, "game": "minecraft", "versionId": "1", "name": "x", "files": [], "dependencies": {} }),
            with_files(vec![
                json!({ "path": "mods/a.jar", "hashes": { "sha512": "only" }, "downloads": [], "fileSize": 1 }),
            ]),
            with_files(vec![
                json!({ "path": "mods/a.jar", "hashes": { "sha1": "short" }, "downloads": [], "fileSize": 1 }),
            ]),
        ];
        for index in broken {
            assert!(
                matches!(index_of_json(index.clone()), Err(InstallError::Pack)),
                "{index}"
            );
        }
        for path in [
            "../mods/a.jar",
            "/mods/a.jar",
            "mods/../../a.jar",
            "mods\\..\\a.jar",
            "",
        ] {
            let unsafe_path = index_of_json(with_files(vec![listed(path, SHA1, vec![], None)]));
            assert!(
                matches!(unsafe_path, Err(InstallError::UnsafePath)),
                "{path}"
            );
        }
    }

    #[tokio::test]
    async fn files_that_are_not_a_pack_are_told_apart_from_one_in_an_unknown_form() {
        let folder = scratch_dir("mrpack-not-a-pack");
        let text = folder.join("notes.txt");
        std::fs::write(&text, b"not a zip").unwrap();
        let zip = folder.join("other.zip");
        let other: [(&str, &[u8]); 1] = [("manifest.json", b"{}")];
        std::fs::write(&zip, archive_of(&other)).unwrap();
        let unreadable = folder.join("unreadable.mrpack");
        let broken: [(&str, &[u8]); 1] = [(INDEX_ENTRY, b"{")];
        std::fs::write(&unreadable, archive_of(&broken)).unwrap();

        assert!(matches!(
            read_index(&text).await,
            Err(InstallError::NotAPack)
        ));
        assert!(matches!(
            read_index(&zip).await,
            Err(InstallError::NotAPack)
        ));
        assert!(matches!(
            read_index(&folder).await,
            Err(InstallError::NotAPack)
        ));
        assert!(matches!(
            read_index(&unreadable).await,
            Err(InstallError::Pack)
        ));
        assert!(matches!(
            read_index(&folder.join("gone.mrpack")).await,
            Err(InstallError::Disk(error)) if error.kind() == io::ErrorKind::NotFound
        ));
        assert!(matches!(
            read_kept_index(&folder).await,
            Err(InstallError::PackFileGone)
        ));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[tokio::test]
    async fn listing_takes_the_first_allowed_address_and_the_client_overrides_over_the_common_ones()
    {
        let folder = scratch_dir("mrpack-listing");
        let site = Site::open().await;
        write_pack_file(&site, &folder, "1.0.0");
        let downloader = Downloader::for_tests();
        let index = read_kept_index(&folder).await.unwrap();

        let listing = listing(&folder.join(PACK_FILE), index, &downloader)
            .await
            .unwrap();

        assert_eq!(listing.record.version, "1.0.0");
        assert_eq!(listing.record.zip_file_id, None);
        assert_eq!(listing.record.minecraft_version, "1.21.1");
        assert_eq!(listing.record.loader, "neoforge-21.1.249");
        assert!(listing.record.files.is_empty());
        let files: Vec<_> = listing
            .files
            .iter()
            .map(|file| (file.file.path.as_str(), file.url.as_str(), file.hosts))
            .collect();
        assert_eq!(
            files,
            [
                (
                    "mods/sodium.jar",
                    site.url("/pack/sodium.jar").as_str(),
                    Hosts::ModrinthPack
                ),
                (
                    "mods/lithium.jar",
                    site.url("/pack/lithium.jar").as_str(),
                    Hosts::ModrinthPack
                ),
                (
                    "resourcepacks/faithful.zip",
                    site.url("/pack/faithful.zip").as_str(),
                    Hosts::ModrinthPack
                ),
            ]
        );
        assert_eq!(listing.archive, folder.join(PACK_FILE));
        assert_eq!(
            listing.overrides,
            [
                plan::Shipped {
                    path: "config/sodium.toml".into(),
                    entry: "client-overrides/config/sodium.toml".into(),
                    size: 15,
                    sha1: Sha1::of(b"client settings"),
                },
                plan::Shipped {
                    path: "options.txt".into(),
                    entry: "overrides/options.txt".into(),
                    size: 12,
                    sha1: Sha1::of(b"pack options"),
                },
            ]
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[tokio::test]
    async fn file_offered_from_no_allowed_host_is_refused_before_anything_is_asked_for() {
        let folder = scratch_dir("mrpack-refused");
        let site = Site::open().await;
        let served = file_entry(&site, &FILES[0], None);
        let elsewhere = listed(
            "mods/elsewhere.jar",
            SHA1,
            vec![
                "https://example.com/elsewhere.jar",
                "https://cdn.modrinth.com.example.com/elsewhere.jar",
            ],
            None,
        );
        let nowhere = listed("mods/nowhere.jar", SHA1, vec![], None);
        let github = listed(
            "mods/github.jar",
            SHA1,
            vec![
                "https://example.com/github.jar",
                "https://github.com/a/b/releases/download/v1/github.jar",
            ],
            None,
        );
        let index = with_files(vec![served, elsewhere, nowhere, github.clone()]);
        let path = folder.join(PACK_FILE);
        std::fs::write(&path, pack_file(&index, &[])).unwrap();
        let downloader = Downloader::for_tests();

        let refused = listing(&path, read_index(&path).await.unwrap(), &downloader)
            .await
            .map(|listing| listing.files.len());

        assert!(
            matches!(&refused, Err(InstallError::Refused(names)) if names == &["elsewhere.jar", "nowhere.jar"]),
            "{refused:?}"
        );
        assert!(site.requests().is_empty());

        let index = with_files(vec![file_entry(&site, &FILES[0], None), github]);
        std::fs::write(&path, pack_file(&index, &[])).unwrap();
        let listing = listing(&path, read_index(&path).await.unwrap(), &downloader)
            .await
            .unwrap();
        assert_eq!(
            listing.files[1].url,
            "https://github.com/a/b/releases/download/v1/github.jar"
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[tokio::test]
    async fn pack_file_of_the_instance_is_not_the_packs_to_write() {
        let folder = scratch_dir("mrpack-own-file");
        let site = Site::open().await;
        let mut taken = listed(
            PACK_FILE,
            SHA1,
            vec!["https://cdn.modrinth.com/x.mrpack"],
            None,
        );
        taken["fileSize"] = json!(7);
        let index = with_files(vec![file_entry(&site, &FILES[0], None), taken]);
        let path = folder.join(PACK_FILE);
        let pack = pack_file(
            &index,
            &[
                ("overrides/pack.mrpack", b"another pack"),
                ("client-overrides/PACK.MRPACK", b"another pack"),
            ],
        );
        std::fs::write(&path, &pack).unwrap();

        let listing = listing(
            &path,
            read_index(&path).await.unwrap(),
            &Downloader::for_tests(),
        )
        .await
        .unwrap();

        let paths: Vec<_> = listing
            .files
            .iter()
            .map(|file| file.file.path.as_str())
            .collect();
        assert_eq!(paths, ["mods/sodium.jar"]);
        assert!(listing.overrides.is_empty());
        assert_eq!(std::fs::read(&path).unwrap(), pack);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[tokio::test]
    async fn override_outside_the_game_folder_fails_the_listing() {
        let folder = scratch_dir("mrpack-unsafe-override");
        let site = Site::open().await;
        let index = with_files(vec![file_entry(&site, &FILES[0], None)]);
        let path = folder.join(PACK_FILE);
        std::fs::write(
            &path,
            pack_file(&index, &[("overrides/../escaped.txt", b"out")]),
        )
        .unwrap();

        let refused = listing(
            &path,
            read_index(&path).await.unwrap(),
            &Downloader::for_tests(),
        )
        .await;

        assert!(matches!(refused, Err(InstallError::UnsafePath)));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
