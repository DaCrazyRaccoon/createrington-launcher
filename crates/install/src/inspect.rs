use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read},
    path::Path,
};

use launcher_api::PackFolder;
use serde::Deserialize;
use zip::ZipArchive;

use crate::content::EntryKind;

const MAX_METADATA_BYTES: u64 = 1024 * 1024;
/// The largest logo the window is given.
pub const MAX_LOGO_BYTES: u64 = 4 * 1024 * 1024;
const NEOFORGE_TOML: &str = "META-INF/neoforge.mods.toml";
const FORGE_TOML: &str = "META-INF/mods.toml";
const FABRIC_JSON: &str = "fabric.mod.json";
const MANIFEST: &str = "META-INF/MANIFEST.MF";
const IMPLEMENTATION_VERSION: &str = "Implementation-Version:";
const JAR_VERSION: &str = "${file.jarVersion}";
const PACK_META: &str = "pack.mcmeta";
const PACK_ICON: &str = "pack.png";
const FORMATTING_CODE: char = '§';

/// What a file says about itself: a mod's `neoforge.mods.toml`, `mods.toml` or `fabric.mod.json`, a pack's `pack.mcmeta`. Every field is missing when the file does not say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileInfo {
    pub name: Option<String>,
    /// The ID a mod registers itself under, the same whichever site serves it.
    pub mod_id: Option<String>,
    pub version: Option<String>,
    pub author: Option<String>,
    pub summary: Option<String>,
    /// The entry inside the file, or the file inside the folder, that holds its logo.
    pub logo: Option<String>,
    pub homepage: Option<String>,
    /// The IDs of the other mods the same file holds.
    pub other_mod_ids: Vec<String>,
    /// The IDs the file says it cannot run without, as it names them: other mods, and the loader and the game too.
    pub requires: Vec<String>,
}

impl FileInfo {
    /// Whether this file holds a mod that `other` says it cannot run without.
    pub(crate) fn provides_for(&self, other: &FileInfo) -> bool {
        self.mod_id
            .iter()
            .chain(&self.other_mod_ids)
            .any(|id| other.requires.contains(id))
    }
}

#[derive(Deserialize)]
struct ModsToml {
    #[serde(default)]
    mods: Vec<ModEntry>,
    #[serde(rename = "logoFile")]
    logo_file: Option<String>,
    dependencies: Option<toml::Value>,
}

#[derive(Deserialize)]
struct ModEntry {
    #[serde(rename = "modId")]
    mod_id: Option<String>,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    version: Option<String>,
    authors: Option<Authors>,
    description: Option<String>,
    #[serde(rename = "logoFile")]
    logo_file: Option<String>,
    #[serde(rename = "displayURL")]
    display_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Authors {
    One(String),
    Many(Vec<Author>),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Author {
    Name(String),
    Person { name: String },
}

#[derive(Deserialize)]
struct FabricJson {
    id: Option<String>,
    name: Option<String>,
    version: Option<String>,
    #[serde(default)]
    authors: Vec<Author>,
    description: Option<String>,
    icon: Option<FabricIcon>,
    #[serde(default)]
    contact: FabricContact,
    #[serde(default)]
    depends: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum FabricIcon {
    One(String),
    BySize(BTreeMap<String, String>),
}

#[derive(Deserialize, Default)]
struct FabricContact {
    homepage: Option<String>,
}

#[derive(Deserialize)]
struct PackMeta {
    pack: PackSection,
}

#[derive(Deserialize)]
struct PackSection {
    description: Option<Text>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Text {
    Plain(String),
    Component { text: Option<String> },
    Parts(Vec<Text>),
}

impl Text {
    fn plain(&self) -> String {
        match self {
            Self::Plain(text) => text.clone(),
            Self::Component { text } => text.clone().unwrap_or_default(),
            Self::Parts(parts) => parts.iter().map(Text::plain).collect(),
        }
    }
}

/// Which reading of a file this inspector makes. Bump it when `inspect` reads something new or differently: what the cache holds from an older inspector is read again.
pub(crate) const INSPECTOR_VERSION: i64 = 2;

/// Reads what the file at `path` says about itself: an empty answer for a file that says nothing, `None` for a file that could not be opened or read as an archive, so nothing is known yet and the next reading tries again. A folder always answers. Blocking.
pub(crate) fn inspect(path: &Path, folder: PackFolder, kind: EntryKind) -> Option<FileInfo> {
    match kind {
        EntryKind::Folder => Some(inspect_folder(path).unwrap_or_default()),
        EntryKind::File => inspect_archive(path, folder)
            .map(|info| info.unwrap_or_default())
            .ok(),
    }
}

/// The logo a file names, for the window: its bytes and media type when it is a PNG, JPEG, GIF or WebP of at most `MAX_LOGO_BYTES`. `None` when there is no such entry or it is not one of those pictures. Blocking.
pub(crate) fn logo(
    path: &Path,
    kind: EntryKind,
    entry: &str,
) -> io::Result<Option<(Vec<u8>, &'static str)>> {
    let bytes = match kind {
        EntryKind::Folder => {
            let file = match File::open(path.join(entry)) {
                Ok(file) => file,
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(error),
            };
            read_capped(file, MAX_LOGO_BYTES)
        }
        EntryKind::File => {
            let mut archive = ZipArchive::new(File::open(path)?).map_err(io::Error::other)?;
            let found = match archive.by_name(entry) {
                Ok(file) => read_capped(file, MAX_LOGO_BYTES),
                Err(zip::result::ZipError::FileNotFound) => None,
                Err(error) => return Err(io::Error::other(error)),
            };
            found
        }
    };
    Ok(bytes.and_then(|bytes| picture_type(&bytes).map(|media_type| (bytes, media_type))))
}

fn picture_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

fn inspect_folder(path: &Path) -> Option<FileInfo> {
    let meta = std::fs::read(path.join(PACK_META)).ok()?;
    let mut info = pack_info(&meta)?;
    if path.join(PACK_ICON).is_file() {
        info.logo = Some(PACK_ICON.to_owned());
    }
    Some(info)
}

fn inspect_archive(path: &Path, folder: PackFolder) -> io::Result<Option<FileInfo>> {
    let file = File::open(path)?;
    let mut archive = ZipArchive::new(file).map_err(io::Error::other)?;
    Ok(archive_info(&mut archive, folder))
}

fn archive_info(archive: &mut ZipArchive<File>, folder: PackFolder) -> Option<FileInfo> {
    let mut info = match folder {
        PackFolder::Mods => {
            let toml =
                read_entry(archive, NEOFORGE_TOML).or_else(|| read_entry(archive, FORGE_TOML));
            match toml {
                Some(toml) => mod_info(&toml, || read_entry(archive, MANIFEST))?,
                None => fabric_info(&read_entry(archive, FABRIC_JSON)?)?,
            }
        }
        PackFolder::Resourcepacks | PackFolder::Shaderpacks => {
            let mut info = pack_info(&read_entry(archive, PACK_META)?)?;
            if archive.by_name(PACK_ICON).is_ok() {
                info.logo = Some(PACK_ICON.to_owned());
            }
            info
        }
    };
    if let Some(logo) = &info.logo {
        if archive.by_name(logo).is_err() {
            info.logo = None;
        }
    }
    Some(info)
}

fn mod_info(toml: &[u8], manifest: impl FnOnce() -> Option<Vec<u8>>) -> Option<FileInfo> {
    let text = std::str::from_utf8(toml).ok()?;
    let parsed: ModsToml = toml::from_str(text).ok()?;
    let mut mods = parsed.mods.into_iter();
    let first = mods.next()?;
    let version = match first.version.as_deref() {
        Some(JAR_VERSION) => manifest().and_then(|manifest| implementation_version(&manifest)),
        other => other.map(str::to_owned),
    };
    let mod_id = present(first.mod_id);
    let other_mod_ids: Vec<String> = mods.filter_map(|entry| present(entry.mod_id)).collect();
    let mut requires = Vec::new();
    for id in required_ids(parsed.dependencies.as_ref()) {
        if mod_id.as_ref() != Some(&id) && !other_mod_ids.contains(&id) && !requires.contains(&id) {
            requires.push(id);
        }
    }
    Some(FileInfo {
        name: present(first.display_name),
        mod_id,
        version: present(version),
        author: first.authors.and_then(|authors| {
            let names = match authors {
                Authors::One(name) => vec![name],
                Authors::Many(people) => people.into_iter().map(Author::name).collect(),
            };
            joined(names)
        }),
        summary: present(first.description),
        logo: present(first.logo_file.or(parsed.logo_file)),
        homepage: present(first.display_url),
        other_mod_ids,
        requires,
    })
}

fn required_ids(dependencies: Option<&toml::Value>) -> Vec<String> {
    let declared = dependencies
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(|by_mod| by_mod.values())
        .filter_map(toml::Value::as_array)
        .flatten();
    declared
        .filter(|dependency| {
            let kind = dependency.get("type").and_then(toml::Value::as_str);
            let mandatory = dependency.get("mandatory").and_then(toml::Value::as_bool);
            match (kind, mandatory) {
                (Some(kind), _) => kind.eq_ignore_ascii_case("required"),
                (None, Some(mandatory)) => mandatory,
                (None, None) => true,
            }
        })
        .filter_map(|dependency| {
            let id = dependency.get("modId").and_then(toml::Value::as_str)?;
            present(Some(id.to_owned()))
        })
        .collect()
}

fn fabric_info(json: &[u8]) -> Option<FileInfo> {
    let parsed: FabricJson = serde_json::from_slice(json).ok()?;
    let icon = parsed.icon.and_then(|icon| match icon {
        FabricIcon::One(path) => Some(path),
        FabricIcon::BySize(by_size) => by_size
            .into_iter()
            .max_by_key(|(size, _)| size.parse::<u32>().unwrap_or_default())
            .map(|(_, path)| path),
    });
    Some(FileInfo {
        name: present(parsed.name),
        mod_id: present(parsed.id),
        version: present(parsed.version),
        author: joined(parsed.authors.into_iter().map(Author::name).collect()),
        summary: present(parsed.description),
        logo: present(icon),
        homepage: present(parsed.contact.homepage),
        other_mod_ids: Vec::new(),
        requires: parsed.depends.into_keys().collect(),
    })
}

fn pack_info(meta: &[u8]) -> Option<FileInfo> {
    let parsed: PackMeta = serde_json::from_slice(meta).ok()?;
    let summary = parsed
        .pack
        .description
        .map(|description| without_formatting(&description.plain()));
    Some(FileInfo {
        summary: present(summary),
        ..FileInfo::default()
    })
}

impl Author {
    fn name(self) -> String {
        match self {
            Self::Name(name) | Self::Person { name } => name,
        }
    }
}

fn implementation_version(manifest: &[u8]) -> Option<String> {
    let manifest = String::from_utf8_lossy(manifest).replace("\r\n", "\n");
    manifest
        .replace("\n ", "")
        .lines()
        .find_map(|line| line.strip_prefix(IMPLEMENTATION_VERSION))
        .map(|version| version.trim().to_owned())
        .filter(|version| !version.is_empty())
}

fn without_formatting(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut skip = false;
    for character in text.chars() {
        if skip {
            skip = false;
        } else if character == FORMATTING_CODE {
            skip = true;
        } else {
            plain.push(character);
        }
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn present(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn joined(names: Vec<String>) -> Option<String> {
    let names: Vec<String> = names
        .into_iter()
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect();
    present(Some(names.join(", ")))
}

fn read_entry(archive: &mut ZipArchive<File>, name: &str) -> Option<Vec<u8>> {
    let file = archive.by_name(name).ok()?;
    read_capped(file, MAX_METADATA_BYTES)
}

fn read_capped(source: impl Read, max: u64) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    source.take(max + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= max).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{archive_of, scratch_dir};

    const NEOFORGE: &[u8] = br#"
modLoader = "javafml"
loaderVersion = "[4,)"
license = "MIT"
logoFile = "create_logo.png"

[[mods]]
modId = "create"
version = "${file.jarVersion}"
displayName = "Create"
authors = "simibubi, and the Create team"
description = '''
Building Tools
and Aesthetic Technology
'''
displayURL = "https://www.curseforge.com/minecraft/mc-mods/create"

[[dependencies.create]]
modId = "neoforge"
type = "required"
versionRange = "[21.1,)"
"#;
    const MANIFEST_TEXT: &[u8] =
        b"Manifest-Version: 1.0\r\nSpecification-Version: 6.0\r\nImplementation-Version: 6.0.6\r\n";
    const FABRIC: &[u8] = br#"{
  "schemaVersion": 1,
  "id": "iris-extension",
  "version": "1.0.2",
  "name": "iris extension",
  "description": "An extension for Iris.",
  "authors": ["Merlin1809", {"name": "Someone Else", "contact": {}}],
  "contact": {"homepage": "https://github.com/Merlin1809/IrisExtension"},
  "icon": {"16": "assets/small.png", "128": "assets/large.png"}
}"#;
    const PACK_META_TEXT: &str = r#"{"pack": {"description": {"text": "§6Fixed viewmodels§r for Create"}, "pack_format": 34}}"#;
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    fn written(dir: &Path, name: &str, entries: &[(&str, &[u8])]) -> std::path::PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, archive_of(entries)).unwrap();
        path
    }

    #[test]
    fn neoforge_mod_is_read_with_its_version_from_the_manifest_and_its_logo() {
        let dir = scratch_dir("inspect-neoforge");
        let jar = written(
            &dir,
            "create.jar",
            &[
                (NEOFORGE_TOML, NEOFORGE),
                (MANIFEST, MANIFEST_TEXT),
                ("create_logo.png", PNG),
            ],
        );

        let info = inspect(&jar, PackFolder::Mods, EntryKind::File).unwrap();

        assert_eq!(
            info,
            FileInfo {
                name: Some("Create".into()),
                mod_id: Some("create".into()),
                version: Some("6.0.6".into()),
                author: Some("simibubi, and the Create team".into()),
                summary: Some("Building Tools\nand Aesthetic Technology".into()),
                logo: Some("create_logo.png".into()),
                homepage: Some("https://www.curseforge.com/minecraft/mc-mods/create".into()),
                other_mod_ids: Vec::new(),
                requires: vec!["neoforge".into()],
            }
        );
        let (bytes, media_type) = logo(&jar, EntryKind::File, "create_logo.png")
            .unwrap()
            .unwrap();
        assert_eq!(bytes, PNG);
        assert_eq!(media_type, "image/png");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_mod_cannot_run_without_is_read_for_every_mod_of_the_file() {
        let dir = scratch_dir("inspect-requires");
        let toml = br#"
modLoader = "javafml"
loaderVersion = "[4,)"

[[mods]]
modId = "addon"

[[mods]]
modId = "addon_extras"

[[dependencies.addon]]
modId = "create"
type = "required"

[[dependencies.addon]]
modId = "jei"
type = "optional"

[[dependencies.addon]]
modId = "addon_extras"

[[dependencies.addon_extras]]
modId = "create"
mandatory = true

[[dependencies.addon_extras]]
modId = "moonlight"

[[dependencies.addon_extras]]
modId = "sodium"
mandatory = false
"#;
        let jar = written(&dir, "addon.jar", &[(NEOFORGE_TOML, toml)]);
        let fabric = written(
            &dir,
            "fabric.jar",
            &[(
                FABRIC_JSON,
                br#"{"id": "extension", "depends": {"iris": ">=1.8", "minecraft": "*"}}"#,
            )],
        );

        let info = inspect(&jar, PackFolder::Mods, EntryKind::File).unwrap();
        let of_fabric = inspect(&fabric, PackFolder::Mods, EntryKind::File).unwrap();

        assert_eq!(info.mod_id.as_deref(), Some("addon"));
        assert_eq!(info.other_mod_ids, ["addon_extras"]);
        assert_eq!(info.requires, ["create", "moonlight"]);
        assert_eq!(of_fabric.requires, ["iris", "minecraft"]);
        let create = FileInfo {
            mod_id: Some("create".into()),
            ..FileInfo::default()
        };
        assert!(create.provides_for(&info));
        assert!(!info.provides_for(&create));
        assert!(!create.provides_for(&of_fabric));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn logo_the_mod_names_but_does_not_carry_is_not_offered() {
        let dir = scratch_dir("inspect-no-logo");
        let jar = written(
            &dir,
            "create.jar",
            &[
                (FORGE_TOML, NEOFORGE),
                (MANIFEST, b"Manifest-Version: 1.0\r\n"),
            ],
        );

        let info = inspect(&jar, PackFolder::Mods, EntryKind::File).unwrap();

        assert_eq!(info.name.as_deref(), Some("Create"));
        assert_eq!(info.version, None);
        assert_eq!(info.logo, None);
        assert_eq!(
            logo(&jar, EntryKind::File, "create_logo.png").unwrap(),
            None
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fabric_mod_is_read_with_its_largest_icon_and_every_author() {
        let dir = scratch_dir("inspect-fabric");
        let jar = written(
            &dir,
            "iris-extension.jar",
            &[
                (FABRIC_JSON, FABRIC),
                ("assets/large.png", b"not a picture"),
            ],
        );

        let info = inspect(&jar, PackFolder::Mods, EntryKind::File).unwrap();

        assert_eq!(info.name.as_deref(), Some("iris extension"));
        assert_eq!(info.mod_id.as_deref(), Some("iris-extension"));
        assert_eq!(info.version.as_deref(), Some("1.0.2"));
        assert_eq!(info.author.as_deref(), Some("Merlin1809, Someone Else"));
        assert_eq!(info.summary.as_deref(), Some("An extension for Iris."));
        assert_eq!(info.logo.as_deref(), Some("assets/large.png"));
        assert_eq!(
            info.homepage.as_deref(),
            Some("https://github.com/Merlin1809/IrisExtension")
        );
        assert_eq!(
            logo(&jar, EntryKind::File, "assets/large.png").unwrap(),
            None
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn packs_are_read_from_their_mcmeta_as_a_zip_and_as_a_folder() {
        let dir = scratch_dir("inspect-packs");
        let zip = written(
            &dir,
            "viewmodels.zip",
            &[(PACK_META, PACK_META_TEXT.as_bytes()), (PACK_ICON, PNG)],
        );
        let folder = dir.join("unpacked");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join(PACK_META),
            br#"{"pack": {"description": "Plain words", "pack_format": 34}}"#,
        )
        .unwrap();

        let zipped = inspect(&zip, PackFolder::Resourcepacks, EntryKind::File).unwrap();
        let unpacked = inspect(&folder, PackFolder::Resourcepacks, EntryKind::Folder).unwrap();

        assert_eq!(
            zipped,
            FileInfo {
                summary: Some("Fixed viewmodels for Create".into()),
                logo: Some(PACK_ICON.into()),
                ..FileInfo::default()
            }
        );
        assert_eq!(unpacked.summary.as_deref(), Some("Plain words"));
        assert_eq!(unpacked.logo, None);
        assert_eq!(
            logo(&zip, EntryKind::File, PACK_ICON).unwrap().unwrap().1,
            "image/png"
        );
        assert_eq!(logo(&folder, EntryKind::Folder, PACK_ICON).unwrap(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_that_says_nothing_gives_an_empty_answer_and_one_that_cannot_be_read_none() {
        let dir = scratch_dir("inspect-nothing");
        let shader = written(
            &dir,
            "shader.zip",
            &[("shaders/final.fsh", b"void main() {}")],
        );
        let broken = dir.join("broken.jar");
        std::fs::write(&broken, b"not a zip").unwrap();
        let folder = dir.join("plain");
        std::fs::create_dir_all(&folder).unwrap();

        assert_eq!(
            inspect(&shader, PackFolder::Shaderpacks, EntryKind::File),
            Some(FileInfo::default())
        );
        assert_eq!(
            inspect(&folder, PackFolder::Resourcepacks, EntryKind::Folder),
            Some(FileInfo::default()),
            "a folder without a pack.mcmeta says nothing"
        );
        assert_eq!(
            inspect(&broken, PackFolder::Mods, EntryKind::File),
            None,
            "not an archive: nothing is known"
        );
        assert_eq!(
            inspect(&dir.join("missing.jar"), PackFolder::Mods, EntryKind::File),
            None
        );
        assert!(logo(&broken, EntryKind::File, "x.png").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pictures_are_told_by_their_first_bytes() {
        assert_eq!(picture_type(PNG), Some("image/png"));
        assert_eq!(picture_type(b"\xff\xd8\xff\xe0JFIF"), Some("image/jpeg"));
        assert_eq!(picture_type(b"GIF89a..."), Some("image/gif"));
        assert_eq!(picture_type(b"<svg xmlns"), None);
        assert_eq!(picture_type(b"RIFF....WEBPVP8X"), Some("image/webp"));
        assert_eq!(picture_type(b"RIFF....WAVEfmt "), None);
        assert_eq!(picture_type(b"RIFF....WEB"), None);
        assert_eq!(picture_type(b""), None);
    }
}
