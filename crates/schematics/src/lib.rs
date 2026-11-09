mod assets;
mod atlas;
mod belts;
mod blocks_bogies;
mod bogeys;
mod error;
mod flaps;
mod frogports;
mod kept;
mod nbt;
mod obj;
mod pose;
mod structure;
mod swap;
mod view;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{engine::general_purpose::STANDARD, Engine};
use flate2::{write::GzEncoder, Compression};
use launcher_install::{Instance, InstanceId};
use serde::Serialize;

pub use error::{SchematicsError, SchematicsFailure, SchematicsFailureKind};
pub use structure::NbtError;
pub use swap::Swaps;
pub use view::{Material, MeshGroup, PaletteBlock, Part, SchematicView};

use assets::Index;
use kept::{Kept, Key};
use view::view;

/// The folder of an instance Create saves its schematics to and reads them from.
pub const SCHEMATICS_DIR: &str = "schematics";
const EXTENSION: &str = "nbt";
const THUMBNAILS_DIR: &str = "schematic-thumbnails";
const ATLASES_DIR: &str = "schematic-atlases";
const MESHES_DIR: &str = "schematic-meshes";
const MOST_SAME_NAMES: u32 = 1000;
const MODS_DIR: &str = "mods";
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// The namespace of Create's blocks: an instance whose mods hold them shows its schematics.
const CREATE: &str = "create";
const DEVICE_NAMES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// One schematic of an instance, as the page lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Schematic {
    /// The file name in the schematics folder, which tells the schematics of one instance apart.
    pub file: String,
    /// The file name without its ending, as Create lists it.
    pub name: String,
    pub bytes: u64,
    /// When the file was last written, in seconds since 1970.
    pub modified_at: u64,
    /// Width, height and length in blocks. `None` when the file could not be read.
    pub size: Option<[i32; 3]>,
    /// The blocks that are not air. `None` when the file could not be read.
    pub blocks: Option<u64>,
    /// Whether the file is not a schematic the launcher can read.
    pub damaged: bool,
    /// Whether the launcher kept a thumbnail the window drew of this file as it is now. The shell turns it into the thumbnail's URL; the window never sees the flag.
    #[serde(skip)]
    pub thumbnail: bool,
}

/// A block of the instance's jars a schematic's block can be swapped for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct SchematicBlock {
    pub id: String,
    /// Its English name, when its mod names it.
    pub name: Option<String>,
    /// The mod that adds it, by the name the mod gives itself, else by its namespace.
    pub mod_name: String,
}

/// Where a schematic with swapped blocks is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveAs {
    /// Over the schematic's own file.
    Overwrite,
    /// As a new schematic of this name, without `.nbt`, next to it.
    New(String),
}

/// The most blocks the picker asks pictures for at once.
const MOST_ICONS: usize = 400;

/// A schematic as it was read, kept while its file keeps the same time and length.
#[derive(Debug, Clone)]
struct Known {
    modified: Option<SystemTime>,
    bytes: u64,
    schematic: Schematic,
}

/// The schematics of every instance, an index of each instance's jars for how blocks look, and the pictures kept for them.
#[derive(Debug)]
pub struct Schematics {
    shared: PathBuf,
    indexes: Mutex<HashMap<InstanceId, Arc<Index>>>,
    known: Arc<Mutex<HashMap<PathBuf, Known>>>,
    thumbnails: Kept,
    atlases: Kept,
    meshes: Kept,
}

impl Schematics {
    /// `shared` is the folder the game's own files are installed in, client jars among them; `cache` is the launcher's cache folder, where the thumbnails the window drew and the atlases and mesh data the viewer reads are kept.
    pub fn new(shared: impl Into<PathBuf>, cache: impl Into<PathBuf>) -> Self {
        let cache = cache.into();
        Self {
            shared: shared.into(),
            indexes: Mutex::new(HashMap::new()),
            known: Arc::new(Mutex::new(HashMap::new())),
            thumbnails: Kept::pictures(cache.join(THUMBNAILS_DIR)),
            atlases: Kept::pictures(cache.join(ATLASES_DIR)),
            meshes: Kept::data(cache.join(MESHES_DIR)),
        }
    }

    /// Keeps the thumbnail the window drew of a schematic. `bytes` and `modified_at` are the file's as the window listed it when it drew, so a picture of an older version is kept under that version's key and a file written since is drawn again. `png` is the picture's bytes in base64.
    pub async fn keep_thumbnail(
        &self,
        instance: &Instance,
        file: &str,
        bytes: u64,
        modified_at: u64,
        png: String,
    ) -> Result<(), SchematicsError> {
        let path = self.file(instance, file).await?;
        let thumbnails = self.thumbnails.clone();
        blocking(move || {
            let picture = STANDARD.decode(png).map_err(|_| SchematicsError::Picture)?;
            thumbnails.keep(Key::of_file(&path, bytes, modified_at), &picture)
        })
        .await
    }

    /// The kept thumbnail of a schematic as it is now, or `None` when the window has not drawn one yet.
    pub async fn thumbnail(
        &self,
        instance: &Instance,
        file: &str,
    ) -> Result<Option<Vec<u8>>, SchematicsError> {
        let path = self.file(instance, file).await?;
        let thumbnails = self.thumbnails.clone();
        blocking(move || Ok(thumbnails.read(thumbnail_key(&path)?))).await
    }

    /// The atlas a view named by key, or `None` when it is gone from the cache.
    pub async fn atlas(&self, key: &str) -> Result<Option<Vec<u8>>, SchematicsError> {
        let Some(key) = Key::parse(key) else {
            return Ok(None);
        };
        let atlases = self.atlases.clone();
        blocking(move || Ok(atlases.read(key))).await
    }

    /// The mesh data a view named by key, or `None` when it is gone from the cache.
    pub async fn mesh_data(&self, key: &str) -> Result<Option<Vec<u8>>, SchematicsError> {
        let Some(key) = Key::parse(key) else {
            return Ok(None);
        };
        let meshes = self.meshes.clone();
        blocking(move || Ok(meshes.read(key))).await
    }

    /// The schematics folder of an instance, whether it exists or not.
    pub fn folder(instance: &Instance) -> PathBuf {
        instance.folder().join(SCHEMATICS_DIR)
    }

    /// The schematics folder, made when it is missing, so it can be opened.
    pub async fn folder_made(instance: &Instance) -> Result<PathBuf, SchematicsError> {
        let folder = Self::folder(instance);
        tokio::fs::create_dir_all(&folder)
            .await
            .map_err(SchematicsError::Folder)?;
        Ok(folder)
    }

    /// The schematics of the instance by name. A file is read again only once its time or length changed.
    pub async fn list(&self, instance: &Instance) -> Result<Vec<Schematic>, SchematicsError> {
        let folder = Self::folder(instance);
        let known = Arc::clone(&self.known);
        let thumbnails = self.thumbnails.clone();
        blocking(move || list(&folder, &known, &thumbnails)).await
    }

    /// Whether the instance has schematics to show: Create's blocks are among its mods, or its folder holds a schematic. `minecraft_version` is the version installed, `None` when nothing is.
    pub async fn shown(&self, instance: &Instance, minecraft_version: Option<&str>) -> bool {
        if has_schematics(&Self::folder(instance)) {
            return true;
        }
        let Some(version) = minecraft_version else {
            return false;
        };
        match self.index(instance, version).await {
            Ok(index) => index.has_namespace(CREATE),
            Err(error) => {
                log::warn!("the mods of {} could not be read: {error}", instance.id);
                false
            }
        }
    }

    /// A schematic of the instance, once the name is a plain `.nbt` file name and the file is there.
    pub async fn file(&self, instance: &Instance, file: &str) -> Result<PathBuf, SchematicsError> {
        if !is_schematic_name(file) {
            return Err(SchematicsError::UnknownSchematic);
        }
        let path = Self::folder(instance).join(file);
        match tokio::fs::metadata(&path).await {
            Ok(metadata) if metadata.is_file() => Ok(path),
            _ => Err(SchematicsError::UnknownSchematic),
        }
    }

    /// Reads the schematic, with its blocks swapped as `swaps` says, and looks up how its blocks look in the instance's jars: the client jar of `minecraft_version` and the mods.
    pub async fn view(
        &self,
        instance: &Instance,
        file: &str,
        minecraft_version: &str,
        swaps: Swaps,
    ) -> Result<SchematicView, SchematicsError> {
        let path = self.file(instance, file).await?;
        let index = self.index(instance, minecraft_version).await?;
        let atlases = self.atlases.clone();
        let meshes = self.meshes.clone();
        blocking(move || view(&path, &index, &atlases, &meshes, &swaps)).await
    }

    /// Every block the instance's jars describe, by ID, for the swap picker.
    pub async fn blocks(
        &self,
        instance: &Instance,
        minecraft_version: &str,
    ) -> Result<Vec<SchematicBlock>, SchematicsError> {
        let index = self.index(instance, minecraft_version).await?;
        blocking(move || {
            Ok(assets::catalog(&index)
                .into_iter()
                .map(|block| SchematicBlock {
                    id: block.id,
                    name: block.name,
                    mod_name: block.mod_name,
                })
                .collect())
        })
        .await
    }

    /// The picture that stands for each of the blocks, as a `data:` URL of its PNG; a block with none is left out. At most `MOST_ICONS` blocks are looked at.
    pub async fn block_icons(
        &self,
        instance: &Instance,
        minecraft_version: &str,
        blocks: Vec<String>,
    ) -> Result<BTreeMap<String, String>, SchematicsError> {
        let index = self.index(instance, minecraft_version).await?;
        let wanted: BTreeSet<String> = blocks.into_iter().take(MOST_ICONS).collect();
        blocking(move || {
            Ok(assets::icons(&index, &wanted)
                .into_iter()
                .map(|(block, png)| {
                    (
                        block,
                        format!("data:image/png;base64,{}", STANDARD.encode(png)),
                    )
                })
                .collect())
        })
        .await
    }

    /// Writes the schematic with its blocks swapped as `swaps` says, over its file or as a new one, and answers the file name written. Everything else in the file stays as it was.
    pub async fn save(
        &self,
        instance: &Instance,
        file: &str,
        swaps: Swaps,
        save_as: SaveAs,
    ) -> Result<String, SchematicsError> {
        let path = self.file(instance, file).await?;
        let folder = Self::folder(instance);
        blocking(move || save(&path, &folder, &swaps, save_as)).await
    }

    /// Copies `.nbt` files into the schematics folder, each under a name nothing has yet, and answers those names. A file that is not a schematic is refused before anything is copied.
    pub async fn import(
        &self,
        instance: &Instance,
        paths: Vec<PathBuf>,
    ) -> Result<Vec<String>, SchematicsError> {
        let folder = Self::folder(instance);
        blocking(move || import(&folder, &paths)).await
    }

    /// Moves the schematic to the recycle bin.
    pub async fn delete(&self, instance: &Instance, file: &str) -> Result<(), SchematicsError> {
        let path = self.file(instance, file).await?;
        blocking(move || discard(&path)).await
    }

    /// The index of the instance's jars, made again once a jar was added, removed or changed.
    async fn index(
        &self,
        instance: &Instance,
        minecraft_version: &str,
    ) -> Result<Arc<Index>, SchematicsError> {
        let client = launcher_install::client_jar_path(&self.shared, minecraft_version)
            .ok_or(SchematicsError::NotInstalled)?;
        if !tokio::fs::metadata(&client)
            .await
            .is_ok_and(|metadata| metadata.is_file())
        {
            return Err(SchematicsError::NotInstalled);
        }
        let mods = instance.folder().join(MODS_DIR);
        let cached = self.held().get(&instance.id).cloned();
        let index = blocking(move || {
            let stamps = assets::stamps(&client, &mods);
            Ok(match cached {
                Some(index) if index.is_of(&stamps) => index,
                _ => Arc::new(Index::of(stamps)),
            })
        })
        .await?;
        self.held().insert(instance.id.clone(), Arc::clone(&index));
        Ok(index)
    }

    fn held(&self) -> std::sync::MutexGuard<'_, HashMap<InstanceId, Arc<Index>>> {
        self.indexes.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn list(
    folder: &Path,
    known: &Mutex<HashMap<PathBuf, Known>>,
    thumbnails: &Kept,
) -> Result<Vec<Schematic>, SchematicsError> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(SchematicsError::Folder(error)),
    };
    let mut known = known.lock().unwrap_or_else(PoisonError::into_inner);
    let mut seen = HashMap::new();
    let mut found: Vec<Schematic> = entries
        .flatten()
        .filter_map(|entry| {
            let file = entry.file_name().into_string().ok()?;
            if !is_schematic_name(&file) || !entry.file_type().ok()?.is_file() {
                return None;
            }
            let path = entry.path();
            let metadata = entry.metadata().ok()?;
            let modified = metadata.modified().ok();
            let mut schematic = match known.get(&path) {
                Some(read) if read.modified == modified && read.bytes == metadata.len() => {
                    read.schematic.clone()
                }
                _ => schematic_of(&path, file, &metadata),
            };
            schematic.thumbnail =
                thumbnails.has(Key::of_file(&path, metadata.len(), modified_at(&metadata)));
            seen.insert(
                path,
                Known {
                    modified,
                    bytes: metadata.len(),
                    schematic: schematic.clone(),
                },
            );
            Some(schematic)
        })
        .collect();
    known.retain(|path, _| path.parent() != Some(folder));
    known.extend(seen);
    found.sort_by(|one, other| {
        one.name
            .to_lowercase()
            .cmp(&other.name.to_lowercase())
            .then_with(|| one.file.cmp(&other.file))
    });
    Ok(found)
}

fn schematic_of(path: &Path, file: String, metadata: &fs::Metadata) -> Schematic {
    let measured = read_structure_bytes(path).and_then(|bytes| Ok(structure::measure(&bytes)?));
    if let Err(error) = &measured {
        log::debug!("the schematic {file} is listed by its name: {error}");
    }
    let measured = measured.ok();
    Schematic {
        name: file[..file.len() - EXTENSION.len() - 1].to_owned(),
        bytes: metadata.len(),
        modified_at: modified_at(metadata),
        size: measured.map(|(size, _)| size),
        blocks: measured.map(|(_, blocks)| blocks),
        damaged: measured.is_none(),
        thumbnail: false,
        file,
    }
}

fn has_schematics(folder: &Path) -> bool {
    fs::read_dir(folder).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            entry.file_name().to_str().is_some_and(is_schematic_name)
                && entry.file_type().is_ok_and(|kind| kind.is_file())
        })
    })
}

fn read_structure_bytes(path: &Path) -> Result<Vec<u8>, SchematicsError> {
    let mut packed = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_end(&mut packed))
        .map_err(SchematicsError::Read)?;
    if packed.len() as u64 > MAX_FILE_BYTES {
        return Err(SchematicsError::TooLarge);
    }
    structure::unpack(&packed).map_err(SchematicsError::Read)
}

fn save(
    path: &Path,
    folder: &Path,
    swaps: &Swaps,
    save_as: SaveAs,
) -> Result<String, SchematicsError> {
    let written = swap::rewrite(&read_structure_bytes(path)?, swaps)?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&written).map_err(SchematicsError::Save)?;
    let packed = encoder.finish().map_err(SchematicsError::Save)?;
    let name = match save_as {
        SaveAs::Overwrite => {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or(SchematicsError::UnknownSchematic)?
                .to_owned();
            let saving = folder.join(format!(".{name}.saving"));
            let replaced = fs::File::create(&saving)
                .and_then(|mut file| file.write_all(&packed).and_then(|()| file.sync_all()))
                .and_then(|()| fs::rename(&saving, path));
            if let Err(error) = replaced {
                let _ = fs::remove_file(&saving);
                return Err(SchematicsError::Save(error));
            }
            name
        }
        SaveAs::New(stem) => {
            let stem = stem.trim();
            let name = format!("{stem}.{EXTENSION}");
            if plain(stem) != stem || is_device_name(stem) || !is_schematic_name(&name) {
                return Err(SchematicsError::Name);
            }
            let target = folder.join(&name);
            let mut file = match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)
            {
                Ok(file) => file,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    return Err(SchematicsError::NameTaken)
                }
                Err(error) => return Err(SchematicsError::Save(error)),
            };
            if let Err(error) = file.write_all(&packed) {
                drop(file);
                let _ = fs::remove_file(&target);
                return Err(SchematicsError::Save(error));
            }
            name
        }
    };
    log::info!(
        "saved the schematic {name} with {} blocks swapped",
        swaps.len()
    );
    Ok(name)
}

fn import(folder: &Path, paths: &[PathBuf]) -> Result<Vec<String>, SchematicsError> {
    let mut sources = Vec::with_capacity(paths.len());
    for path in paths {
        let stem = path
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| has_extension(name))
            .map(|name| name[..name.len() - EXTENSION.len() - 1].to_owned())
            .ok_or(SchematicsError::Damaged(NbtError::NotAStructure))?;
        structure::measure(&read_structure_bytes(path)?)?;
        sources.push((path, stem));
    }
    fs::create_dir_all(folder).map_err(SchematicsError::Import)?;
    let mut names = Vec::with_capacity(sources.len());
    for (path, stem) in sources {
        let name = copy_new(folder, &plain(&stem), path)?;
        log::info!("added the schematic {name}");
        names.push(name);
    }
    Ok(names)
}

/// Copies `source` into `folder` under a name no schematic has yet: `stem`, else `stem (1)`, `stem (2)` and on. The file is created, never replaced, so a schematic that lands between the look and the copy keeps its name.
fn copy_new(folder: &Path, stem: &str, source: &Path) -> Result<String, SchematicsError> {
    for attempt in 0..MOST_SAME_NAMES {
        let name = match attempt {
            0 => format!("{stem}.{EXTENSION}"),
            count => format!("{stem} ({count}).{EXTENSION}"),
        };
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(folder.join(&name))
        {
            Ok(mut file) => {
                let mut from = fs::File::open(source).map_err(SchematicsError::Import)?;
                std::io::copy(&mut from, &mut file).map_err(SchematicsError::Import)?;
                return Ok(name);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(SchematicsError::Import(error)),
        }
    }
    Err(SchematicsError::Import(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "every name for the schematic is taken",
    )))
}

/// A name that is safe as a file name, made from what another computer called the file.
fn plain(stem: &str) -> String {
    let cleaned: String = stem
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_start_matches('.').trim_end_matches('.');
    match trimmed.is_empty() {
        true => "schematic".to_owned(),
        false => trimmed.to_owned(),
    }
}

fn is_device_name(stem: &str) -> bool {
    let base = stem.split('.').next().unwrap_or(stem).trim_end();
    DEVICE_NAMES
        .iter()
        .any(|device| base.eq_ignore_ascii_case(device))
}

fn has_extension(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(EXTENSION))
        && name.len() > EXTENSION.len() + 1
}

/// Whether a name from the window is one plain `.nbt` file name, never a path that leaves its folder.
fn is_schematic_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('.')
        && has_extension(name)
        && !name.chars().any(|c| matches!(c, '/' | '\\' | ':' | '\0'))
        && matches!(
            Path::new(name).components().collect::<Vec<_>>().as_slice(),
            [Component::Normal(_)]
        )
}

#[cfg(not(test))]
fn discard(path: &Path) -> Result<(), SchematicsError> {
    trash::delete(path).map_err(SchematicsError::Delete)
}

#[cfg(test)]
fn discard(path: &Path) -> Result<(), SchematicsError> {
    fs::remove_file(path).map_err(SchematicsError::Read)
}

fn modified_at(metadata: &fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|since| since.as_secs())
        .unwrap_or(0)
}

fn thumbnail_key(path: &Path) -> Result<Key, SchematicsError> {
    let metadata = fs::metadata(path).map_err(|_| SchematicsError::UnknownSchematic)?;
    Ok(Key::of_file(path, metadata.len(), modified_at(&metadata)))
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, SchematicsError> + Send + 'static,
) -> Result<T, SchematicsError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| SchematicsError::Read(io::Error::other(error)))?
}

#[cfg(test)]
mod tests;
