use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs::{self, File},
    io::{BufReader, Cursor, Read},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::SystemTime,
};

use serde_json::Value;
use zip::ZipArchive;

const NESTED_JARS: &str = "META-INF/jarjar/";
const MAX_ASSET_BYTES: u64 = 4 * 1024 * 1024;
const MAX_NESTED_JAR_BYTES: u64 = 256 * 1024 * 1024;
const MODS_TOMLS: [&str; 2] = ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"];

/// A jar, or a jar inside one, that holds assets.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Source {
    jar: PathBuf,
    inner: Option<String>,
}

/// One jar of the game as it was when the index was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stamp {
    path: PathBuf,
    bytes: u64,
    modified: Option<SystemTime>,
}

/// Which jars hold the assets of which namespace: the game's client jar first, then the mods. Jars inside a mod are opened only once a namespace is found nowhere else.
#[derive(Debug)]
pub(crate) struct Index {
    stamps: Vec<Stamp>,
    namespaces: HashMap<String, Vec<Source>>,
    pub(super) nested: Vec<Source>,
    nested_namespaces: Mutex<Option<HashMap<String, Vec<Source>>>>,
    pub(super) blocks: BTreeSet<String>,
    top_level_items: HashSet<String>,
    pub(super) mods: HashMap<String, String>,
}

/// The jars the game would load, client jar first, as they are now.
pub(crate) fn stamps(client: &Path, mods: &Path) -> Vec<Stamp> {
    let mut paths = vec![client.to_path_buf()];
    if let Ok(entries) = fs::read_dir(mods) {
        let mut jars: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
                    && path.is_file()
            })
            .collect();
        jars.sort();
        paths.extend(jars);
    }
    paths
        .into_iter()
        .map(|path| {
            let metadata = fs::metadata(&path).ok();
            Stamp {
                bytes: metadata.as_ref().map_or(0, fs::Metadata::len),
                modified: metadata.and_then(|metadata| metadata.modified().ok()),
                path,
            }
        })
        .collect()
}

impl Index {
    /// Reads the table of contents of every jar. A jar that cannot be read is left out.
    pub(crate) fn of(stamps: Vec<Stamp>) -> Self {
        let mut namespaces: HashMap<String, Vec<Source>> = HashMap::new();
        let mut nested = Vec::new();
        let mut blocks = BTreeSet::new();
        let mut items = HashSet::new();
        let mut mods = HashMap::new();
        for stamp in &stamps {
            let mut archive = match Archive::on_disk(&stamp.path) {
                Ok(archive) => archive,
                Err(error) => {
                    log::debug!(
                        "{} is left out of the assets: {error}",
                        stamp.path.display()
                    );
                    continue;
                }
            };
            let source = Source {
                jar: stamp.path.clone(),
                inner: None,
            };
            for namespace in archive.namespaces() {
                namespaces
                    .entry(namespace)
                    .or_default()
                    .push(source.clone());
            }
            nested.extend(
                archive
                    .names()
                    .filter(|name| name.starts_with(NESTED_JARS) && name.ends_with(".jar"))
                    .map(|name| Source {
                        jar: stamp.path.clone(),
                        inner: Some(name.to_owned()),
                    }),
            );
            blocks.extend(archive.blocks());
            items.extend(archive.items());
            mods.extend(archive.mod_names());
        }
        Self {
            stamps,
            namespaces,
            nested,
            nested_namespaces: Mutex::new(None),
            blocks,
            top_level_items: items,
            mods,
        }
    }

    /// Whether the jars are still the ones the index was made of.
    pub(crate) fn is_of(&self, stamps: &[Stamp]) -> bool {
        self.stamps == stamps
    }

    /// Whether a jar, not one inside another, holds the namespace's assets.
    pub(crate) fn has_namespace(&self, namespace: &str) -> bool {
        self.namespaces.contains_key(namespace)
    }

    fn sources(&self, namespace: &str, files: &mut Files) -> Vec<Source> {
        if let Some(found) = self.namespaces.get(namespace) {
            return found.clone();
        }
        let mut nested = self
            .nested_namespaces
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let nested = nested.get_or_insert_with(|| {
            let mut found: HashMap<String, Vec<Source>> = HashMap::new();
            for source in &self.nested {
                let Some(archive) = files.archive(source) else {
                    continue;
                };
                for namespace in archive.namespaces() {
                    found.entry(namespace).or_default().push(source.clone());
                }
            }
            found
        });
        nested.get(namespace).cloned().unwrap_or_default()
    }
}

enum Zip {
    Disk(ZipArchive<BufReader<File>>),
    Memory(ZipArchive<Cursor<Vec<u8>>>),
}

/// An open jar with the names of its entries, so a name it lacks is known without a search through it.
pub(super) struct Archive {
    zip: Zip,
    names: HashSet<String>,
}

impl Archive {
    fn on_disk(path: &Path) -> zip::result::ZipResult<Self> {
        let file = File::open(path)?;
        Ok(Self::of(Zip::Disk(ZipArchive::new(BufReader::new(file))?)))
    }

    fn in_memory(bytes: Vec<u8>) -> zip::result::ZipResult<Self> {
        Ok(Self::of(Zip::Memory(ZipArchive::new(Cursor::new(bytes))?)))
    }

    fn of(zip: Zip) -> Self {
        let raw: Vec<&[u8]> = match &zip {
            Zip::Disk(archive) => archive.file_names_raw().collect(),
            Zip::Memory(archive) => archive.file_names_raw().collect(),
        };
        let names = raw
            .into_iter()
            .filter_map(|name| std::str::from_utf8(name).ok().map(str::to_owned))
            .collect();
        Self { zip, names }
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(String::as_str)
    }

    fn namespaces(&self) -> BTreeSet<String> {
        self.names()
            .filter_map(|name| {
                let rest = name.strip_prefix("assets/")?;
                let (namespace, path) = rest.split_once('/')?;
                let wanted = ["blockstates/", "models/", "textures/"]
                    .iter()
                    .any(|folder| path.starts_with(folder));
                wanted.then(|| namespace.to_owned())
            })
            .collect()
    }

    pub(super) fn blocks(&self) -> Vec<String> {
        self.ids_under("/blockstates/")
    }

    fn items(&self) -> Vec<String> {
        self.ids_under("/models/item/")
    }

    fn ids_under(&self, folder: &str) -> Vec<String> {
        self.names()
            .filter_map(|name| {
                let rest = name.strip_prefix("assets/")?;
                let (namespace, path) = rest.split_once(folder)?;
                let path = path.strip_suffix(".json")?;
                (!namespace.contains('/') && !path.is_empty())
                    .then(|| format!("{namespace}:{path}"))
            })
            .collect()
    }

    pub(super) fn mod_names(&mut self) -> Vec<(String, String)> {
        let Some(bytes) = MODS_TOMLS
            .iter()
            .find_map(|name| self.read(name, MAX_ASSET_BYTES))
        else {
            return Vec::new();
        };
        let Some(parsed) = std::str::from_utf8(&bytes)
            .ok()
            .and_then(|text| toml::from_str::<toml::Table>(text).ok())
        else {
            return Vec::new();
        };
        parsed
            .get("mods")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                let id = entry.get("modId")?.as_str()?;
                let name = entry.get("displayName")?.as_str()?.trim();
                (!name.is_empty() && !name.contains("${")).then(|| (id.to_owned(), name.to_owned()))
            })
            .collect()
    }

    fn read(&mut self, name: &str, limit: u64) -> Option<Vec<u8>> {
        fn read_from(file: zip::result::ZipResult<impl Read>, limit: u64) -> Option<Vec<u8>> {
            let mut bytes = Vec::new();
            file.ok()?.take(limit + 1).read_to_end(&mut bytes).ok()?;
            (bytes.len() as u64 <= limit).then_some(bytes)
        }
        if !self.names.contains(name) {
            return None;
        }
        match &mut self.zip {
            Zip::Disk(archive) => read_from(archive.by_name(name), limit),
            Zip::Memory(archive) => read_from(archive.by_name(name), limit),
        }
    }
}

/// The jars opened while assets are looked up, each opened once.
#[derive(Default)]
pub(super) struct Files {
    open: HashMap<Source, Option<Archive>>,
}

impl Files {
    pub(super) fn archive(&mut self, source: &Source) -> Option<&mut Archive> {
        if !self.open.contains_key(source) {
            let opened = self.opened(source);
            self.open.insert(source.clone(), opened);
        }
        self.open.get_mut(source)?.as_mut()
    }

    fn opened(&mut self, source: &Source) -> Option<Archive> {
        match &source.inner {
            None => Archive::on_disk(&source.jar).ok(),
            Some(inner) => {
                let outer = Source {
                    jar: source.jar.clone(),
                    inner: None,
                };
                let bytes = self.archive(&outer)?.read(inner, MAX_NESTED_JAR_BYTES)?;
                Archive::in_memory(bytes).ok()
            }
        }
    }

    pub(super) fn read(
        &mut self,
        index: &Index,
        id: &str,
        folder: &str,
        extension: &str,
    ) -> Option<Vec<u8>> {
        let (namespace, path) = id.split_once(':')?;
        if path.split('/').any(|part| part.is_empty() || part == "..") {
            return None;
        }
        let name = format!("assets/{namespace}/{folder}/{path}.{extension}");
        index
            .sources(namespace, self)
            .iter()
            .find_map(|source| self.archive(source)?.read(&name, MAX_ASSET_BYTES))
    }

    /// The JSON file an ID names in a folder of assets, or `None` when no jar has it or what it has is not JSON.
    pub(super) fn json(&mut self, index: &Index, id: &str, folder: &str) -> Option<Value> {
        let bytes = self.read(index, id, folder, "json")?;
        serde_json::from_slice(&bytes).ok()
    }

    /// Whether an item goes by the ID: a jar holds its model. An ID of a namespace no jar has assets for is taken to have one, as nothing says otherwise. The jars inside others are opened only for a namespace no other jar has.
    pub(super) fn has_item(&mut self, index: &Index, id: &str) -> bool {
        if index.top_level_items.contains(id) {
            return true;
        }
        let Some((namespace, path)) = id.split_once(':') else {
            return false;
        };
        if index.namespaces.contains_key(namespace) {
            return false;
        }
        let name = format!("assets/{namespace}/models/item/{path}.json");
        let sources = index.sources(namespace, self);
        sources.is_empty()
            || sources.iter().any(|source| {
                self.archive(source)
                    .is_some_and(|archive| archive.names.contains(&name))
            })
    }
}
