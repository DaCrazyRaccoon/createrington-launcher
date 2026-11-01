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
use serde_json::Value;

pub use error::{SchematicsError, SchematicsFailure, SchematicsFailureKind};
pub use structure::NbtError;
pub use swap::Swaps;

use assets::Index;
use kept::{Kept, Key};

/// The folder of an instance Create saves its schematics to and reads them from.
pub const SCHEMATICS_DIR: &str = "schematics";
const EXTENSION: &str = "nbt";
const THUMBNAILS_DIR: &str = "schematic-thumbnails";
const ATLASES_DIR: &str = "schematic-atlases";
const MESHES_DIR: &str = "schematic-meshes";
/// The most numbers the mesh data of one view holds, 256 MB of floats, well inside the window's 32-bit offsets.
const MAX_MESH_NUMBERS: usize = 64 * 1024 * 1024;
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

/// A block state of a schematic's palette: a block ID and its properties.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PaletteBlock {
    pub name: String,
    pub properties: BTreeMap<String, String>,
    /// For a copycat, the block it copies by part: under `material` when it has one part, else under each part's property.
    pub materials: BTreeMap<String, Material>,
    /// The models its mod draws for the block in code, such as a train bogey's frame and wheels.
    pub parts: Vec<Part>,
    /// The textures its mod draws in place of others on the block and its parts, by the texture a model names, such as a dyed belt's colour.
    pub swapped_textures: BTreeMap<String, String>,
}

/// A model a mod draws for a block in code, and where.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Part {
    /// The model's full ID, one of `models`.
    pub model: String,
    /// Sixteen numbers, a 4 x 4 matrix by columns from the model's space into the block's, both in blocks.
    pub transform: Vec<f32>,
}

/// A block a copycat copies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Material {
    pub name: String,
    pub properties: BTreeMap<String, String>,
}

/// Everything the viewer draws a schematic from: its blocks and, from the instance's jars, how each looks.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct SchematicView {
    /// Width, height and length in blocks.
    pub size: [i32; 3],
    pub palette: Vec<PaletteBlock>,
    /// Four numbers a block that is not air: x, y, z and its index in the palette.
    pub blocks: Vec<u32>,
    /// The blockstate file of each block ID, as its jar holds it.
    #[cfg_attr(feature = "bindings", ts(type = "Record<string, unknown>"))]
    pub blockstates: BTreeMap<String, Value>,
    /// Every model the blockstates name, with their parents, by full ID.
    #[cfg_attr(feature = "bindings", ts(type = "Record<string, unknown>"))]
    pub models: BTreeMap<String, Value>,
    /// The key of the PNG every texture is packed into, kept in the cache; the shell turns it into the URL the window loads.
    pub atlas: String,
    /// Where each texture is in the atlas, as fractions of it: left, top, right, bottom.
    pub textures: BTreeMap<String, [f32; 4]>,
    /// The block IDs that fill their whole space without a see-through pixel, so they hide the faces next to them.
    pub opaque: Vec<String>,
    /// The block IDs with partly see-through textures, drawn after the rest.
    pub translucent: Vec<String>,
    /// The block IDs no jar of the instance describes.
    pub missing: Vec<String>,
    /// The English name of each block ID whose mod names it.
    pub names: BTreeMap<String, String>,
    /// The texture that stands for each block ID in a list, one of `textures`.
    pub icons: BTreeMap<String, String>,
    /// The triangles of every part model the game reads from an OBJ file, by full ID, as stretches of `mesh_data`. An OBJ model only a blockstate names is not drawn, so it is left out.
    pub meshes: BTreeMap<String, Vec<MeshGroup>>,
    /// The key of the numbers of every mesh, kept in the cache as 32-bit little-endian floats, or `None` when the view has no mesh. The window reads them as they are.
    pub mesh_data: Option<String>,
}

/// The triangles of an OBJ model that show one texture: a stretch of the view's mesh data, five numbers a corner and three corners a triangle, x, y and z in blocks, then u and v across the texture from its top left, 0 to 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct MeshGroup {
    /// A texture ID, one of `textures`.
    pub texture: String,
    /// Where its numbers start, counted in numbers.
    pub start: u32,
    /// How many numbers it has.
    pub count: u32,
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

fn drawn_as_items(structure: &structure::Structure, parts: &[Vec<Part>]) -> BTreeSet<String> {
    let drawn_in_code: BTreeSet<&str> = structure
        .palette
        .iter()
        .zip(parts)
        .filter(|(_, parts)| !parts.is_empty())
        .map(|(state, _)| state.name.as_str())
        .chain(flaps::TUNNELS)
        .collect();
    structure
        .entities
        .iter()
        .filter(|name| !drawn_in_code.contains(name.as_str()))
        .cloned()
        .collect()
}

fn targets(index: &Index, swaps: &Swaps) -> swap::Targets {
    let blocks: BTreeSet<String> = swaps.values().cloned().collect();
    assets::blockstates(index, &blocks)
        .iter()
        .map(|(block, state)| (block.clone(), swap::properties_of(state)))
        .collect()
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

fn view(
    path: &Path,
    index: &Index,
    atlases: &Kept,
    kept_meshes: &Kept,
    swaps: &Swaps,
) -> Result<SchematicView, SchematicsError> {
    let mut structure = structure::read(&read_structure_bytes(path)?)?;
    if !swaps.is_empty() {
        swap::apply(&mut structure, swaps, &targets(index, swaps));
    }
    let used: BTreeSet<usize> = structure
        .blocks
        .as_chunks::<4>()
        .0
        .iter()
        .map(|[.., state]| *state as usize)
        .collect();
    let mut used_states = assets::UsedStates::new();
    let mut names = BTreeSet::new();
    for index in &used {
        let state = &structure.palette[*index];
        used_states
            .entry(state.name.clone())
            .or_default()
            .insert(state.properties.clone());
        names.insert(state.name.clone());
        names.extend(
            state
                .materials
                .values()
                .map(|material| material.name.clone()),
        );
    }
    let parts: Vec<Vec<Part>> = structure
        .palette
        .iter()
        .map(|state| {
            bogeys::parts(&state.name, &state.properties, state.bogey.as_ref())
                .into_iter()
                .chain(flaps::parts(&state.name, &state.properties, state.flaps))
                .map(|(model, pose)| (model.to_owned(), pose))
                .chain(belts::parts(
                    &state.name,
                    &state.properties,
                    state.belt.as_ref(),
                ))
                .chain(frogports::parts(&state.name, state.frogport.as_ref()))
                .map(|(model, pose)| Part {
                    model,
                    transform: pose.columns().to_vec(),
                })
                .collect()
        })
        .collect();
    let swapped: Vec<BTreeMap<String, String>> = structure
        .palette
        .iter()
        .map(|state| belts::swapped_textures(&state.name, state.belt.as_ref()))
        .collect();
    let part_models: BTreeSet<String> = used
        .iter()
        .flat_map(|index| parts[*index].iter().map(|part| part.model.clone()))
        .collect();
    let swapped_in: BTreeSet<String> = used
        .iter()
        .flat_map(|index| swapped[*index].values().cloned())
        .collect();
    let resolved = assets::resolve(
        index,
        &names,
        &drawn_as_items(&structure, &parts),
        &used_states,
        &part_models,
        &swapped_in,
    );
    let atlas = atlas::build(&resolved.textures);
    let mut opaque = Vec::new();
    let mut translucent = Vec::new();
    for (block, state) in &resolved.blockstates {
        let models = assets::block_models(state);
        let hides = !models.is_empty()
            && models.iter().all(|model| {
                assets::cube_textures(model, &resolved.models).is_some_and(|textures| {
                    textures
                        .iter()
                        .all(|texture| atlas.opaque.contains(texture))
                })
            });
        if hides {
            opaque.push(block.clone());
        }
        let see_through = models.iter().any(|model| {
            assets::model_textures(model, &resolved.models)
                .iter()
                .any(|texture| atlas.translucent.contains(texture))
        });
        if see_through {
            translucent.push(block.clone());
        }
    }
    let icons = resolved
        .blockstates
        .iter()
        .filter_map(|(block, state)| {
            let texture = assets::icon_texture(state, &resolved.models)?;
            atlas
                .uv
                .contains_key(&texture)
                .then(|| (block.clone(), texture))
        })
        .collect();
    let (meshes, mesh_data) = pack_meshes(resolved.meshes, kept_meshes)?;
    Ok(SchematicView {
        size: structure.size,
        palette: structure
            .palette
            .into_iter()
            .zip(parts)
            .zip(swapped)
            .map(|((state, parts), swapped_textures)| PaletteBlock {
                parts,
                swapped_textures: swapped_textures
                    .into_iter()
                    .filter(|(from, to)| atlas.uv.contains_key(from) && atlas.uv.contains_key(to))
                    .collect(),
                name: state.name,
                properties: state.properties,
                materials: state
                    .materials
                    .into_iter()
                    .map(|(part, material)| {
                        (
                            part,
                            Material {
                                name: material.name,
                                properties: material.properties,
                            },
                        )
                    })
                    .collect(),
            })
            .collect(),
        blocks: structure.blocks,
        blockstates: resolved.blockstates,
        models: resolved.models,
        atlas: {
            let key = Key::of_bytes(&atlas.png);
            atlases.keep_once(key, &atlas.png)?;
            key.hex()
        },
        textures: atlas.uv,
        opaque,
        translucent,
        missing: resolved.missing,
        names: resolved.names,
        icons,
        meshes,
        mesh_data,
    })
}

type PackedMeshes = (BTreeMap<String, Vec<MeshGroup>>, Option<String>);

/// Lays every mesh's numbers end to end as little-endian floats, keeps them in the cache once, and answers each group's stretch with the key.
fn pack_meshes(
    meshes: BTreeMap<String, Vec<obj::Group>>,
    kept: &Kept,
) -> Result<PackedMeshes, SchematicsError> {
    pack_meshes_within(meshes, kept, MAX_MESH_NUMBERS)
}

/// As `pack_meshes`, holding at most `limit` numbers: a group that would pass it is left out, with a warning, rather than given a stretch the window cannot read.
fn pack_meshes_within(
    meshes: BTreeMap<String, Vec<obj::Group>>,
    kept: &Kept,
    limit: usize,
) -> Result<PackedMeshes, SchematicsError> {
    let mut data = Vec::new();
    let mut placed = BTreeMap::new();
    for (model, groups) in meshes {
        let groups = groups
            .into_iter()
            .filter_map(|group| {
                let start = data.len() / 4;
                let fits = start + group.corners.len() <= limit;
                let (true, Ok(first), Ok(count)) = (
                    fits,
                    u32::try_from(start),
                    u32::try_from(group.corners.len()),
                ) else {
                    log::warn!(
                        "a mesh of {model} is left out: the mesh data would pass {limit} numbers"
                    );
                    return None;
                };
                data.extend(group.corners.iter().flat_map(|n| n.to_le_bytes()));
                Some(MeshGroup {
                    texture: group.texture,
                    start: first,
                    count,
                })
            })
            .collect();
        placed.insert(model, groups);
    }
    if data.is_empty() {
        return Ok((placed, None));
    }
    let key = Key::of_bytes(&data);
    kept.keep_once(key, &data)?;
    Ok((placed, Some(key.hex())))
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
mod tests {
    use launcher_core::config::Channel;
    use launcher_install::Instances;

    use super::*;
    use crate::{assets::tests::jar, atlas::tests::png, structure::tests::structure_nbt};

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("launcher-schematics-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    async fn instance_in(dir: &Path) -> Instance {
        Instances::new(dir, Channel::Dev)
            .list()
            .await
            .unwrap()
            .remove(0)
    }

    fn shared(dir: &Path) -> PathBuf {
        let shared = dir.join("shared");
        let client = launcher_install::client_jar_path(&shared, "1.21.1").unwrap();
        fs::create_dir_all(client.parent().unwrap()).unwrap();
        let stone = png(16, 16, [120, 120, 120, 255]);
        jar(
            &client,
            &[
                (
                    "assets/minecraft/blockstates/stone.json",
                    br#"{"variants":{"":{"model":"block/stone"}}}"#,
                ),
                (
                    "assets/minecraft/models/block/stone.json",
                    br##"{"textures":{"all":"block/stone"},"elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{"down":{"texture":"#all"},"up":{"texture":"#all"},"north":{"texture":"#all"},"south":{"texture":"#all"},"west":{"texture":"#all"},"east":{"texture":"#all"}}}]}"##,
                ),
                ("assets/minecraft/textures/block/stone.png", &stone),
                (
                    "assets/minecraft/lang/en_us.json",
                    br#"{"block.minecraft.stone":"Stone","item.minecraft.stone":"x"}"#,
                ),
            ],
        );
        shared
    }

    fn add_create(instance: &Instance) {
        let mods = instance.folder().join(MODS_DIR);
        fs::create_dir_all(&mods).unwrap();
        let shaft = png(16, 16, [90, 90, 90, 0]);
        jar(
            &mods.join("create-1.21.1-6.0.10.jar"),
            &[
                (
                    "assets/create/blockstates/shaft.json",
                    br#"{"variants":{"axis=y":{"model":"create:block/shaft"},"axis=x":{"model":"create:block/shaft","x":90}}}"#,
                ),
                (
                    "assets/create/models/block/shaft.json",
                    br#"{"textures":{"0":"create:block/axis"},"elements":[{"from":[6,0,6],"to":[10,16,10],"faces":{}}]}"#,
                ),
                ("assets/create/textures/block/axis.png", &shaft),
                (
                    "META-INF/neoforge.mods.toml",
                    b"modLoader=\"javafml\"\n[[mods]]\nmodId=\"create\"\ndisplayName=\"Create\"\n",
                ),
            ],
        );
    }

    #[tokio::test]
    async fn lists_the_schematics_with_their_size_and_reads_a_file_again_once_it_changed() {
        let dir = scratch("list");
        let instance = instance_in(&dir).await;
        let schematics = Schematics::new(shared(&dir), dir.join("cache"));
        assert_eq!(schematics.list(&instance).await.unwrap(), Vec::new());
        let folder = Schematics::folder(&instance);
        fs::create_dir_all(folder.join("uploaded")).unwrap();
        fs::write(folder.join("ship.nbt"), structure_nbt()).unwrap();
        fs::write(folder.join("Broken.NBT"), b"not a schematic").unwrap();
        fs::write(folder.join("notes.txt"), b"x").unwrap();
        fs::write(folder.join(".hidden.nbt"), structure_nbt()).unwrap();

        let listed = schematics.list(&instance).await.unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].file, "Broken.NBT");
        assert_eq!(listed[0].name, "Broken");
        assert!(listed[0].damaged);
        assert_eq!(listed[0].size, None);
        let ship = &listed[1];
        assert_eq!(ship.name, "ship");
        assert_eq!(ship.size, Some([2, 2, 1]));
        assert_eq!(ship.blocks, Some(2));
        assert!(!ship.damaged);
        assert!(ship.modified_at > 0);

        fs::write(folder.join("Broken.NBT"), structure_nbt()).unwrap();
        let again = schematics.list(&instance).await.unwrap();
        assert!(!again[0].damaged);
        assert_eq!(
            serde_json::to_value(&again[1]).unwrap(),
            serde_json::json!({
                "file": "ship.nbt",
                "name": "ship",
                "bytes": ship.bytes,
                "modifiedAt": ship.modified_at,
                "size": [2, 2, 1],
                "blocks": 2,
                "damaged": false
            })
        );
        assert!(!again[1].thumbnail);

        let drawn = png(4, 2, [1, 2, 3, 255]);
        schematics
            .keep_thumbnail(
                &instance,
                "ship.nbt",
                ship.bytes,
                ship.modified_at,
                STANDARD.encode(&drawn),
            )
            .await
            .unwrap();
        assert!(schematics.list(&instance).await.unwrap()[1].thumbnail);
        assert_eq!(
            schematics.thumbnail(&instance, "ship.nbt").await.unwrap(),
            Some(drawn.clone())
        );
        assert_eq!(
            schematics.thumbnail(&instance, "Broken.NBT").await.unwrap(),
            None
        );
        let refused = schematics
            .keep_thumbnail(
                &instance,
                "ship.nbt",
                ship.bytes,
                ship.modified_at,
                STANDARD.encode(b"not a png"),
            )
            .await
            .unwrap_err();
        assert_eq!(refused.kind(), SchematicsFailureKind::Picture);
        let unknown = schematics
            .keep_thumbnail(&instance, "../ship.nbt", 1, 1, STANDARD.encode(b"x"))
            .await
            .unwrap_err();
        assert_eq!(unknown.kind(), SchematicsFailureKind::UnknownSchematic);

        let mut longer = structure_nbt();
        longer.extend_from_slice(&[0; 16]);
        fs::write(folder.join("ship.nbt"), &longer).unwrap();
        let rewritten = &schematics.list(&instance).await.unwrap()[1];
        assert!(!rewritten.thumbnail);
        assert_eq!(
            schematics.thumbnail(&instance, "ship.nbt").await.unwrap(),
            None
        );
        schematics
            .keep_thumbnail(
                &instance,
                "ship.nbt",
                ship.bytes,
                ship.modified_at,
                STANDARD.encode(&drawn),
            )
            .await
            .unwrap();
        assert!(!schematics.list(&instance).await.unwrap()[1].thumbnail);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn meshes_are_laid_end_to_end_as_little_endian_floats_and_kept_once() {
        let dir = scratch("meshes");
        let kept = Kept::data(dir.join("cache"));
        let group = |texture: &str, corners: &[f32]| obj::Group {
            texture: texture.to_owned(),
            corners: corners.to_vec(),
        };
        let meshes: BTreeMap<String, Vec<obj::Group>> = [
            (
                "a:frame".to_owned(),
                vec![group("a:body", &[1.0; 15]), group("a:trim", &[2.0; 15])],
            ),
            ("b:wheel".to_owned(), vec![group("b:wheel", &[-0.5; 15])]),
        ]
        .into();
        let (placed, key) = pack_meshes(meshes, &kept).unwrap();
        let wanted = |texture: &str, start: u32| MeshGroup {
            texture: texture.to_owned(),
            start,
            count: 15,
        };
        assert_eq!(
            placed["a:frame"],
            [wanted("a:body", 0), wanted("a:trim", 15)]
        );
        assert_eq!(placed["b:wheel"], [wanted("b:wheel", 30)]);
        let bytes = kept.read(Key::parse(&key.unwrap()).unwrap()).unwrap();
        assert_eq!(bytes.len(), 45 * 4);
        assert_eq!(bytes[..4], 1.0f32.to_le_bytes());
        assert_eq!(bytes[30 * 4..31 * 4], (-0.5f32).to_le_bytes());
        assert_eq!(
            pack_meshes(BTreeMap::new(), &kept).unwrap(),
            (BTreeMap::new(), None)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_mesh_past_the_limit_is_left_out_and_the_rest_keep_their_places() {
        let dir = scratch("meshes-limit");
        let kept = Kept::data(dir.join("cache"));
        let group = |texture: &str| obj::Group {
            texture: texture.to_owned(),
            corners: vec![1.0; 15],
        };
        let meshes: BTreeMap<String, Vec<obj::Group>> = [
            ("a:frame".to_owned(), vec![group("a:body"), group("a:trim")]),
            ("b:wheel".to_owned(), vec![group("b:wheel")]),
        ]
        .into();
        let (placed, key) = pack_meshes_within(meshes, &kept, 20).unwrap();
        assert_eq!(placed["a:frame"].len(), 1);
        assert_eq!(placed["a:frame"][0].start, 0);
        assert!(placed["b:wheel"].is_empty());
        let bytes = kept.read(Key::parse(&key.unwrap()).unwrap()).unwrap();
        assert_eq!(bytes.len(), 15 * 4);
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn the_view_carries_the_blocks_and_how_they_look_from_the_jars() {
        let dir = scratch("view");
        let instance = instance_in(&dir).await;
        add_create(&instance);
        let schematics = Schematics::new(shared(&dir), dir.join("cache"));
        let folder = Schematics::folder(&instance);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("ship.nbt"), structure_nbt()).unwrap();

        let view = schematics
            .view(&instance, "ship.nbt", "1.21.1", Swaps::new())
            .await
            .unwrap();
        assert_eq!(view.size, [2, 2, 1]);
        assert_eq!(view.blocks, vec![0, 0, 0, 1, 1, 0, 0, 2]);
        assert_eq!(view.palette[1].name, "create:shaft");
        assert_eq!(view.palette[1].properties["axis"], "y");
        assert_eq!(
            view.blockstates.keys().collect::<Vec<_>>(),
            ["create:shaft", "minecraft:stone"]
        );
        assert!(view.models.contains_key("create:block/shaft"));
        assert!(view.models.contains_key("minecraft:block/stone"));
        assert_eq!(view.atlas.len(), 16);
        let atlas = schematics.atlas(&view.atlas).await.unwrap().unwrap();
        assert!(atlas.starts_with(b"\x89PNG"));
        assert_eq!(schematics.atlas("nope").await.unwrap(), None);
        assert!(view.textures.contains_key("minecraft:block/stone"));
        assert!(view.textures.contains_key("create:block/axis"));
        assert_eq!(view.opaque, ["minecraft:stone"]);
        assert!(view.translucent.is_empty());
        assert!(view.missing.is_empty());
        assert!(view.meshes.is_empty());
        assert_eq!(view.mesh_data, None);
        assert_eq!(
            view.names.into_iter().collect::<Vec<_>>(),
            [("minecraft:stone".to_owned(), "Stone".to_owned())]
        );
        assert_eq!(view.icons["minecraft:stone"], "minecraft:block/stone");
        assert_eq!(view.icons["create:shaft"], "create:block/axis");
        assert!(schematics.shown(&instance, Some("1.21.1")).await);

        let refused = schematics
            .view(&instance, "ship.nbt", "1.20.1", Swaps::new())
            .await
            .unwrap_err();
        assert_eq!(refused.kind(), SchematicsFailureKind::NotInstalled);
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn swapped_blocks_are_drawn_and_saved_over_the_file_or_as_a_new_one() {
        let dir = scratch("swap");
        let instance = instance_in(&dir).await;
        add_create(&instance);
        let schematics = Schematics::new(shared(&dir), dir.join("cache"));
        let folder = Schematics::folder(&instance);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("ship.nbt"), structure_nbt()).unwrap();

        let blocks = schematics.blocks(&instance, "1.21.1").await.unwrap();
        assert_eq!(
            blocks,
            [
                SchematicBlock {
                    id: "create:shaft".to_owned(),
                    name: None,
                    mod_name: "Create".to_owned(),
                },
                SchematicBlock {
                    id: "minecraft:air".to_owned(),
                    name: None,
                    mod_name: "Minecraft".to_owned(),
                },
                SchematicBlock {
                    id: "minecraft:stone".to_owned(),
                    name: Some("Stone".to_owned()),
                    mod_name: "Minecraft".to_owned(),
                },
            ]
        );
        let icons = schematics
            .block_icons(
                &instance,
                "1.21.1",
                vec!["minecraft:stone".to_owned(), "create:nothing".to_owned()],
            )
            .await
            .unwrap();
        assert_eq!(icons.keys().collect::<Vec<_>>(), ["minecraft:stone"]);
        assert!(icons["minecraft:stone"].starts_with("data:image/png;base64,iVBOR"));

        let swaps: Swaps = [("create:shaft".to_owned(), "minecraft:stone".to_owned())].into();
        let view = schematics
            .view(&instance, "ship.nbt", "1.21.1", swaps.clone())
            .await
            .unwrap();
        assert_eq!(view.palette[1].name, "minecraft:stone");
        assert_eq!(view.palette[1].properties["axis"], "y");
        assert_eq!(
            view.blockstates.keys().collect::<Vec<_>>(),
            ["minecraft:stone"]
        );

        let saved = schematics
            .save(
                &instance,
                "ship.nbt",
                swaps.clone(),
                SaveAs::New(" ship (stone) ".to_owned()),
            )
            .await
            .unwrap();
        assert_eq!(saved, "ship (stone).nbt");
        let read_back = |name: &str| {
            structure::read(&read_structure_bytes(&folder.join(name)).unwrap()).unwrap()
        };
        let saved = read_back("ship (stone).nbt");
        assert_eq!(saved.palette[1].name, "minecraft:stone");
        assert_eq!(saved.palette[1].properties["axis"], "y");
        assert_eq!(read_back("ship.nbt").palette[1].name, "create:shaft");
        for (name, kind) in [
            ("ship (stone)", SchematicsFailureKind::NameTaken),
            ("a/b", SchematicsFailureKind::Name),
            ("..", SchematicsFailureKind::Name),
            ("", SchematicsFailureKind::Name),
            ("NUL", SchematicsFailureKind::Name),
            ("com1.backup", SchematicsFailureKind::Name),
        ] {
            let refused = schematics
                .save(
                    &instance,
                    "ship.nbt",
                    swaps.clone(),
                    SaveAs::New(name.to_owned()),
                )
                .await
                .unwrap_err();
            assert_eq!(refused.kind(), kind, "{name}");
        }

        let overwritten = schematics
            .save(&instance, "ship.nbt", swaps, SaveAs::Overwrite)
            .await
            .unwrap();
        assert_eq!(overwritten, "ship.nbt");
        assert_eq!(read_back("ship.nbt").palette[1].name, "minecraft:stone");
        assert_eq!(
            schematics
                .list(&instance)
                .await
                .unwrap()
                .iter()
                .map(|schematic| schematic.file.as_str())
                .collect::<Vec<_>>(),
            ["ship.nbt", "ship (stone).nbt"]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_block_whose_parts_are_drawn_in_code_never_draws_its_item_model() {
        let state = |name: &str| structure::State {
            name: name.to_owned(),
            ..Default::default()
        };
        let structure = structure::Structure {
            palette: vec![
                state("create:millstone"),
                state("create:brass_tunnel"),
                state("create:package_frogport"),
                state("create:package_frogport"),
                state("create:display_board"),
            ],
            entities: [
                "create:millstone",
                "create:brass_tunnel",
                "create:package_frogport",
            ]
            .iter()
            .map(|name| (*name).to_owned())
            .collect(),
            ..Default::default()
        };
        let head = Part {
            model: "create:block/package_frogport/head".to_owned(),
            transform: Vec::new(),
        };
        let parts = vec![Vec::new(), Vec::new(), Vec::new(), vec![head], Vec::new()];
        assert_eq!(
            drawn_as_items(&structure, &parts)
                .iter()
                .collect::<Vec<_>>(),
            ["create:millstone"]
        );
    }

    #[tokio::test]
    async fn the_section_shows_with_create_or_with_a_schematic_in_the_folder() {
        let dir = scratch("shown");
        let instance = instance_in(&dir).await;
        let schematics = Schematics::new(shared(&dir), dir.join("cache"));
        assert!(!schematics.shown(&instance, Some("1.21.1")).await);
        assert!(!schematics.shown(&instance, None).await);
        let folder = Schematics::folder(&instance);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("ship.nbt"), structure_nbt()).unwrap();
        assert!(schematics.shown(&instance, None).await);
        fs::remove_file(folder.join("ship.nbt")).unwrap();
        add_create(&instance);
        assert!(!schematics.shown(&instance, None).await);
        assert!(schematics.shown(&instance, Some("1.21.1")).await);
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn an_import_copies_schematics_under_free_names_and_refuses_other_files() {
        let dir = scratch("import");
        let instance = instance_in(&dir).await;
        let schematics = Schematics::new(shared(&dir), dir.join("cache"));
        let downloads = dir.join("downloads");
        fs::create_dir_all(&downloads).unwrap();
        fs::write(downloads.join("ship.nbt"), structure_nbt()).unwrap();
        fs::write(downloads.join("fake.nbt"), b"not a schematic").unwrap();
        fs::write(downloads.join("ship.txt"), structure_nbt()).unwrap();

        let first = schematics
            .import(&instance, vec![downloads.join("ship.nbt")])
            .await
            .unwrap();
        assert_eq!(first, ["ship.nbt"]);
        let second = schematics
            .import(&instance, vec![downloads.join("ship.nbt")])
            .await
            .unwrap();
        assert_eq!(second, ["ship (1).nbt"]);
        for bad in ["fake.nbt", "ship.txt", "missing.nbt"] {
            let refused = schematics
                .import(
                    &instance,
                    vec![downloads.join("ship.nbt"), downloads.join(bad)],
                )
                .await;
            assert!(refused.is_err(), "{bad}");
        }
        assert_eq!(schematics.list(&instance).await.unwrap().len(), 2);
        assert_eq!(plain(" ..a:b?c. "), "a_b_c");
        assert_eq!(plain("..."), "schematic");
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn names_from_the_window_never_leave_the_folder_and_a_delete_removes_the_file() {
        let dir = scratch("names");
        let instance = instance_in(&dir).await;
        let schematics = Schematics::new(shared(&dir), dir.join("cache"));
        let folder = Schematics::folder(&instance);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("ship.nbt"), structure_nbt()).unwrap();
        fs::write(instance.folder().join("outside.nbt"), structure_nbt()).unwrap();
        for bad in [
            "../outside.nbt",
            "..\\outside.nbt",
            "C:\\x.nbt",
            ".nbt",
            "ship",
            "missing.nbt",
            "",
        ] {
            assert_eq!(
                schematics.file(&instance, bad).await.unwrap_err().kind(),
                SchematicsFailureKind::UnknownSchematic,
                "{bad}"
            );
        }
        schematics.delete(&instance, "ship.nbt").await.unwrap();
        assert!(!folder.join("ship.nbt").exists());
        assert!(instance.folder().join("outside.nbt").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    #[ignore = "reads a real instance: set LAUNCHER_LIVE_INSTANCE, LAUNCHER_LIVE_SHARED and LAUNCHER_LIVE_VERSION"]
    async fn live_view_of_every_schematic_of_a_real_instance() {
        let instance_folder = PathBuf::from(std::env::var("LAUNCHER_LIVE_INSTANCE").unwrap());
        let shared = PathBuf::from(std::env::var("LAUNCHER_LIVE_SHARED").unwrap());
        let version = std::env::var("LAUNCHER_LIVE_VERSION").unwrap();
        let root = instance_folder.parent().unwrap().parent().unwrap();
        let instance = Instances::new(root, Channel::Dev)
            .list()
            .await
            .unwrap()
            .into_iter()
            .find(|instance| instance.folder() == instance_folder)
            .unwrap();
        let schematics = Schematics::new(shared, std::env::temp_dir().join("launcher-live-cache"));
        let started = std::time::Instant::now();
        assert!(schematics.shown(&instance, Some(&version)).await);
        println!("index and shown in {:?}", started.elapsed());
        for schematic in schematics.list(&instance).await.unwrap() {
            let started = std::time::Instant::now();
            let view = schematics
                .view(&instance, &schematic.file, &version, Swaps::new())
                .await
                .unwrap();
            println!(
                "{}: {} blocks, {} blockstates, {} models, {:?} meshes, {} textures, atlas {} KB, opaque {}, translucent {}, missing {:?} in {:?}",
                schematic.file,
                view.blocks.len() / 4,
                view.blockstates.len(),
                view.models.len(),
                view.meshes
                    .iter()
                    .map(|(id, groups)| (id, groups.iter().map(|group| group.count / 15).sum::<u32>()))
                    .collect::<Vec<_>>(),
                view.textures.len(),
                view.atlas.len() * 3 / 4 / 1024,
                view.opaque.len(),
                view.translucent.len(),
                view.missing,
                started.elapsed()
            );
        }
    }
}
