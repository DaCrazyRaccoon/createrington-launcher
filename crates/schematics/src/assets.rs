use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs::{self, File},
    io::{BufReader, Cursor, Read},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::SystemTime,
};

use serde_json::Value;
use zip::ZipArchive;

use crate::{obj, structure::AIR};

const NESTED_JARS: &str = "META-INF/jarjar/";
const MAX_ASSET_BYTES: u64 = 4 * 1024 * 1024;
const MAX_NESTED_JAR_BYTES: u64 = 256 * 1024 * 1024;
/// How many parents a model may climb before it is taken as a loop.
const MAX_PARENTS: usize = 32;
/// Textures the viewer draws without a model naming them: fluids, and the chests it builds itself.
const DRAWN_TEXTURES: [&str; 4] = [
    "minecraft:block/water_still",
    "minecraft:block/water_flow",
    "minecraft:block/lava_still",
    "minecraft:block/lava_flow",
];
const ENGLISH: &str = "en_us";
/// The texture names a model's look is best told by, in order.
const ICON_KEYS: [&str; 8] = [
    "all", "side", "texture", "front", "top", "end", "particle", "0",
];
const CHEST_TEXTURES: [(&str, &str); 3] = [
    ("minecraft:chest", "normal"),
    ("minecraft:trapped_chest", "trapped"),
    ("minecraft:ender_chest", "ender"),
];
/// The model loaders that read an OBJ file: NeoForge's, Forge's before it, and Porting Lib's on Fabric.
const OBJ_LOADERS: [&str; 3] = ["neoforge:obj", "forge:obj", "porting_lib:obj"];
/// The keys a model names its loader under: the game's, and Porting Lib's beside it.
const LOADER_KEYS: [&str; 2] = ["loader", "porting_lib:loader"];
/// Where a mod names itself: NeoForge's file, then Forge's.
const MODS_TOMLS: [&str; 2] = ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"];
/// The game's own namespace, which no mods file names.
const MINECRAFT: (&str, &str) = ("minecraft", "Minecraft");

/// A jar, or a jar inside one, that holds assets.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Source {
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
    nested: Vec<Source>,
    nested_namespaces: Mutex<Option<HashMap<String, Vec<Source>>>>,
    blocks: BTreeSet<String>,
    mods: HashMap<String, String>,
}

/// A block the jars describe, as the swap picker lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CatalogBlock {
    pub(crate) id: String,
    /// Its English name, when its mod names it.
    pub(crate) name: Option<String>,
    /// The name of the mod that adds it: its `displayName`, else its namespace.
    pub(crate) mod_name: String,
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
            mods.extend(archive.mod_names());
        }
        Self {
            stamps,
            namespaces,
            nested,
            nested_namespaces: Mutex::new(None),
            blocks,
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
struct Archive {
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

    fn blocks(&self) -> Vec<String> {
        self.names()
            .filter_map(|name| {
                let rest = name.strip_prefix("assets/")?;
                let (namespace, path) = rest.split_once("/blockstates/")?;
                let path = path.strip_suffix(".json")?;
                (!namespace.contains('/') && !path.is_empty())
                    .then(|| format!("{namespace}:{path}"))
            })
            .collect()
    }

    fn mod_names(&mut self) -> Vec<(String, String)> {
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
struct Files {
    open: HashMap<Source, Option<Archive>>,
}

impl Files {
    fn archive(&mut self, source: &Source) -> Option<&mut Archive> {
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

    fn read(&mut self, index: &Index, id: &str, folder: &str, extension: &str) -> Option<Vec<u8>> {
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
}

/// The assets of a set of blocks, as the jars hold them.
#[derive(Debug, Default)]
pub(crate) struct Resolved {
    pub(crate) blockstates: BTreeMap<String, Value>,
    pub(crate) models: BTreeMap<String, Value>,
    /// The PNG of every texture a model or the viewer names, that a jar has.
    pub(crate) textures: BTreeMap<String, Vec<u8>>,
    /// The blocks no jar describes.
    pub(crate) missing: Vec<String>,
    /// The English name of every block whose mod names it.
    pub(crate) names: BTreeMap<String, String>,
    /// The triangles of every part model read from an OBJ file, their textures followed to IDs.
    pub(crate) meshes: BTreeMap<String, Vec<obj::Group>>,
}

/// An ID with its namespace, `minecraft` when it names none, as the game reads it.
pub(crate) fn full_id(id: &str) -> String {
    match id.split_once(':') {
        Some(_) => id.to_owned(),
        None => format!("minecraft:{id}"),
    }
}

/// The property sets each block of a schematic is used with, by block ID.
pub(crate) type UsedStates = BTreeMap<String, BTreeSet<BTreeMap<String, String>>>;

/// Looks up the blockstate of every block, the models its variants name and the `parts` models with their parents, every texture those name, and the `swapped_in` textures a mod draws in place of some of them. A block of `entities` draws its item model in place of a model its blockstate names when the item model has every box of that model and more. Meshes are built for the OBJ models among the parts and among the models the `used` states draw.
pub(crate) fn resolve(
    index: &Index,
    blocks: &BTreeSet<String>,
    entities: &BTreeSet<String>,
    used: &UsedStates,
    parts: &BTreeSet<String>,
    swapped_in: &BTreeSet<String>,
) -> Resolved {
    let mut files = Files {
        open: HashMap::new(),
    };
    let mut resolved = Resolved::default();
    let mut wanted_models = Vec::new();
    for block in blocks {
        let state = files
            .read(index, block, "blockstates", "json")
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        let Some(state) = state else {
            resolved.missing.push(block.clone());
            continue;
        };
        wanted_models.extend(models_of_blockstate(&state));
        resolved.blockstates.insert(block.clone(), state);
    }
    wanted_models.extend(parts.iter().cloned());
    let mut textures = BTreeSet::new();
    read_models(
        index,
        &mut files,
        wanted_models,
        &mut resolved.models,
        &mut textures,
    );
    resolved.models.retain(|_, model| !model.is_null());
    for block in entities {
        draw_item(index, &mut files, block, &mut resolved, &mut textures);
    }
    let drawn: BTreeSet<String> = used
        .iter()
        .filter_map(|(block, sets)| Some((resolved.blockstates.get(block)?, sets)))
        .flat_map(|(state, sets)| {
            sets.iter()
                .flat_map(|properties| models_for(state, properties))
        })
        .map(|model| full_id(&model))
        .collect();
    for id in parts.iter().chain(&drawn) {
        let Some(model) = resolved.models.get(id) else {
            continue;
        };
        if resolved.meshes.contains_key(id) {
            continue;
        }
        if let Some(groups) = obj_mesh(index, &mut files, id, model, &resolved.models) {
            textures.extend(groups.iter().map(|group| group.texture.clone()));
            resolved.meshes.insert(id.clone(), groups);
        }
    }
    textures.extend(DRAWN_TEXTURES.iter().map(|id| (*id).to_owned()));
    textures.extend(swapped_in.iter().cloned());
    for (block, kind) in CHEST_TEXTURES {
        if blocks.contains(block) {
            textures.extend(
                ["", "_left", "_right"]
                    .iter()
                    .map(|side| format!("minecraft:entity/chest/{kind}{side}")),
            );
        }
    }
    for texture in textures {
        if let Some(png) = files.read(index, &texture, "textures", "png") {
            resolved.textures.insert(texture, png);
        }
    }
    resolved.names = names(index, &mut files, blocks);
    resolved
}

fn read_models(
    index: &Index,
    files: &mut Files,
    mut wanted: Vec<String>,
    models: &mut BTreeMap<String, Value>,
    textures: &mut BTreeSet<String>,
) -> Vec<String> {
    let mut added = Vec::new();
    while let Some(model) = wanted.pop() {
        let id = full_id(&model);
        if models.contains_key(&id) || id.starts_with("minecraft:builtin/") {
            continue;
        }
        added.push(id.clone());
        let Some(json) = files
            .read(index, &id, "models", "json")
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        else {
            models.insert(id, Value::Null);
            continue;
        };
        if let Some(parent) = json.get("parent").and_then(Value::as_str) {
            wanted.push(parent.to_owned());
        }
        textures.extend(textures_of_model(&json));
        models.insert(id, json);
    }
    added
}

fn draw_item(
    index: &Index,
    files: &mut Files,
    block: &str,
    resolved: &mut Resolved,
    textures: &mut BTreeSet<String>,
) {
    let Some((namespace, path)) = block.split_once(':') else {
        return;
    };
    let Some(state) = resolved.blockstates.get(block) else {
        return;
    };
    let item = format!("{namespace}:item/{path}");
    let mut item_textures = BTreeSet::new();
    let added = read_models(
        index,
        files,
        vec![item.clone()],
        &mut resolved.models,
        &mut item_textures,
    );
    let boxes = |model: &str| -> BTreeSet<String> {
        let mut at = resolved.models.get(model);
        let mut loader = false;
        for _ in 0..MAX_PARENTS {
            let Some(json) = at else {
                break;
            };
            loader |= json.get("loader").is_some();
            at = json
                .get("parent")
                .and_then(Value::as_str)
                .and_then(|parent| resolved.models.get(&full_id(parent)));
        }
        if loader {
            return BTreeSet::new();
        }
        flattened(model, &resolved.models)
            .and_then(|model| model.elements)
            .unwrap_or_default()
            .iter()
            .map(box_key)
            .collect()
    };
    let of_item = boxes(&item);
    let candidates: Vec<String> = match state.get("variants").and_then(Value::as_object) {
        Some(variants) => variants.values().flat_map(entry_models).collect(),
        None => {
            let parts = state
                .get("multipart")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let named: Vec<String> = parts
                .iter()
                .filter_map(|part| part.get("apply"))
                .flat_map(entry_models)
                .collect();
            parts
                .iter()
                .filter(|part| part.get("when").is_none())
                .filter_map(|part| part.get("apply"))
                .flat_map(entry_models)
                .filter(|model| named.iter().filter(|other| *other == model).count() == 1)
                .collect()
        }
    };
    let replaced: BTreeSet<String> = candidates
        .into_iter()
        .filter(|model| {
            let own = boxes(model);
            !own.is_empty() && own.len() < of_item.len() && own.is_subset(&of_item)
        })
        .collect();
    if replaced.is_empty() {
        for id in added {
            resolved.models.remove(&id);
        }
        return;
    }
    for id in &added {
        if resolved.models.get(id).is_some_and(Value::is_null) {
            resolved.models.remove(id);
        }
    }
    textures.extend(item_textures);
    if let Some(state) = resolved.blockstates.get_mut(block) {
        if let Some(variants) = state.get_mut("variants").and_then(Value::as_object_mut) {
            for variant in variants.values_mut() {
                swap_model(variant, &replaced, &item);
            }
        } else if let Some(parts) = state.get_mut("multipart").and_then(Value::as_array_mut) {
            for part in parts {
                if let Some(apply) = part.get_mut("apply") {
                    swap_model(apply, &replaced, &item);
                }
            }
        }
    }
}

fn box_key(element: &Value) -> String {
    let numbers = |value: Option<&Value>| -> Vec<f64> {
        value
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(Value::as_f64).collect())
            .unwrap_or_default()
    };
    let rotation = element.get("rotation").filter(|rotation| {
        rotation
            .get("angle")
            .and_then(Value::as_f64)
            .is_some_and(|angle| angle != 0.0)
    });
    let turn = rotation.map(|rotation| {
        (
            numbers(rotation.get("origin")),
            rotation.get("angle").and_then(Value::as_f64),
            rotation.get("axis").and_then(Value::as_str),
            rotation
                .get("rescale")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        )
    });
    format!(
        "{:?} {:?} {:?}",
        numbers(element.get("from")),
        numbers(element.get("to")),
        turn
    )
}

fn entry_models(entry: &Value) -> Vec<String> {
    match entry {
        Value::Array(options) => options.iter().flat_map(entry_models).collect(),
        other => other
            .get("model")
            .and_then(Value::as_str)
            .map(full_id)
            .into_iter()
            .collect(),
    }
}

fn swap_model(entry: &mut Value, replaced: &BTreeSet<String>, item: &str) {
    match entry {
        Value::Array(options) => {
            for option in options {
                swap_model(option, replaced, item);
            }
        }
        Value::Object(variant) => {
            let swaps = variant
                .get("model")
                .and_then(Value::as_str)
                .is_some_and(|model| replaced.contains(&full_id(model)));
            if swaps {
                variant.insert("model".to_owned(), Value::String(item.to_owned()));
            }
        }
        _ => {}
    }
}

/// The triangles of a model the game reads from an OBJ file, with the material library its `mtl_override` names or else the one beside it, each texture followed through the model's names to an ID. `None` for a model of boxes.
fn obj_mesh(
    index: &Index,
    files: &mut Files,
    id: &str,
    model: &Value,
    models: &BTreeMap<String, Value>,
) -> Option<Vec<obj::Group>> {
    let is_obj = LOADER_KEYS.iter().any(|key| {
        model
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(|loader| OBJ_LOADERS.contains(&loader))
    });
    if !is_obj {
        return None;
    }
    let file = full_id(model.get("model")?.as_str()?);
    let (namespace, path) = file.split_once(':')?;
    let path = path.strip_prefix("models/")?.strip_suffix(".obj")?;
    let bytes = files.read(index, &format!("{namespace}:{path}"), "models", "obj")?;
    let obj = String::from_utf8_lossy(&bytes);
    let overridden = model
        .get("mtl_override")
        .and_then(Value::as_str)
        .map(full_id)
        .and_then(|library| {
            let (namespace, path) = library.split_once(':')?;
            let path = path.strip_prefix("models/")?.strip_suffix(".mtl")?;
            Some(format!("{namespace}:{path}"))
        });
    let beside = || {
        let name = obj::library(&obj)?.strip_suffix(".mtl")?;
        Some(match path.rsplit_once('/') {
            Some((folder, _)) => format!("{namespace}:{folder}/{name}"),
            None => format!("{namespace}:{name}"),
        })
    };
    let materials = overridden
        .or_else(beside)
        .and_then(|library| files.read(index, &library, "models", "mtl"))
        .map(|bytes| obj::materials(&String::from_utf8_lossy(&bytes)))
        .unwrap_or_default();
    let flip_v = model
        .get("flip_v")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let Flattened { textures, .. } = flattened(id, models)?;
    let mut groups = obj::groups(&obj, &materials, flip_v);
    groups.retain_mut(|group| match follow(&group.texture, &textures) {
        Some(texture) => {
            group.texture = texture;
            true
        }
        None => false,
    });
    Some(groups)
}

/// The texture ID a model's texture reference ends at, following `#` names through `textures`.
fn follow(reference: &str, textures: &BTreeMap<String, String>) -> Option<String> {
    let mut reference = reference.to_owned();
    for _ in 0..MAX_PARENTS {
        match reference.strip_prefix('#') {
            Some(key) => reference = textures.get(key)?.clone(),
            None => return Some(full_id(&reference)),
        }
    }
    None
}

/// The names the mods' English language files give the blocks, under `block.<namespace>.<path>`.
fn names(index: &Index, files: &mut Files, blocks: &BTreeSet<String>) -> BTreeMap<String, String> {
    let mut languages: HashMap<String, Option<Value>> = HashMap::new();
    let mut names = BTreeMap::new();
    for block in blocks {
        let Some((namespace, path)) = block.split_once(':') else {
            continue;
        };
        let language = languages.entry(namespace.to_owned()).or_insert_with(|| {
            files
                .read(index, &format!("{namespace}:{ENGLISH}"), "lang", "json")
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        });
        let key = format!("block.{namespace}.{}", path.replace('/', "."));
        if let Some(name) = language
            .as_ref()
            .and_then(|language| language.get(&key))
            .and_then(Value::as_str)
        {
            names.insert(block.clone(), name.to_owned());
        }
    }
    names
}

/// Every block the jars describe with a blockstate file, the jars inside mods too, and air, which has none; each with its English name and the name of its mod.
pub(crate) fn catalog(index: &Index) -> Vec<CatalogBlock> {
    let mut files = Files {
        open: HashMap::new(),
    };
    let mut ids = index.blocks.clone();
    ids.insert(AIR.to_owned());
    let mut mods = index.mods.clone();
    for source in &index.nested {
        if let Some(archive) = files.archive(source) {
            ids.extend(archive.blocks());
            for (id, name) in archive.mod_names() {
                mods.entry(id).or_insert(name);
            }
        }
    }
    let names = names(index, &mut files, &ids);
    ids.into_iter()
        .map(|id| {
            let namespace = id.split_once(':').map_or("", |(namespace, _)| namespace);
            let mod_name = match namespace {
                namespace if namespace == MINECRAFT.0 => MINECRAFT.1.to_owned(),
                namespace => mods
                    .get(namespace)
                    .cloned()
                    .unwrap_or_else(|| namespace.to_owned()),
            };
            CatalogBlock {
                name: names.get(&id).cloned(),
                mod_name,
                id,
            }
        })
        .collect()
}

/// The blockstate file of each block a jar has one for.
pub(crate) fn blockstates(index: &Index, blocks: &BTreeSet<String>) -> BTreeMap<String, Value> {
    let mut files = Files {
        open: HashMap::new(),
    };
    blocks
        .iter()
        .filter_map(|block| {
            let state = files
                .read(index, block, "blockstates", "json")
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())?;
            Some((block.clone(), state))
        })
        .collect()
}

/// The picture that stands for each block in a list, as the PNG of the texture `icon_texture` picks.
pub(crate) fn icons(index: &Index, blocks: &BTreeSet<String>) -> BTreeMap<String, Vec<u8>> {
    let resolved = resolve(
        index,
        blocks,
        &BTreeSet::new(),
        &UsedStates::new(),
        &BTreeSet::new(),
        &BTreeSet::new(),
    );
    resolved
        .blockstates
        .iter()
        .filter_map(|(block, state)| {
            let texture = icon_texture(state, &resolved.models)?;
            Some((block.clone(), resolved.textures.get(&texture)?.clone()))
        })
        .collect()
}

/// The texture that stands for a block in a list: the one its first model shows on its side, else on any face.
pub(crate) fn icon_texture(state: &Value, models: &BTreeMap<String, Value>) -> Option<String> {
    let model = models_of_blockstate(state).into_iter().next()?;
    let Flattened { textures, .. } = flattened(&model, models)?;
    let resolve = |key: &str| follow(textures.get(key)?, &textures);
    ICON_KEYS
        .iter()
        .find_map(|key| resolve(key))
        .or_else(|| textures.keys().find_map(|key| resolve(key)))
}

/// The models the viewer draws for one set of a blockstate's properties, picked as deepslate's `getModelVariants` picks them, so a mesh is built for exactly the model the window asks for: with `variants`, the first key in the JSON's order whose every `key=value` holds (`""` holds for every state), else each multipart piece whose `when` holds; the first option of a weighted list. Nothing when deepslate would fail on the blockstate.
fn models_for(state: &Value, properties: &BTreeMap<String, String>) -> Vec<String> {
    let entries: Vec<&Value> = if let Some(variants) = state.get("variants") {
        variants
            .as_object()
            .into_iter()
            .flatten()
            .find(|(key, _)| key_holds(key, properties))
            .map(|(_, entry)| entry)
            .into_iter()
            .collect()
    } else {
        let mut applied = Vec::new();
        for piece in state
            .get("multipart")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let holds = match piece.get("when") {
                Some(when) => when_holds(when, properties),
                None => Some(true),
            };
            match holds {
                Some(true) => applied.extend(piece.get("apply")),
                Some(false) => {}
                None => return Vec::new(),
            }
        }
        applied
    };
    entries
        .into_iter()
        .filter_map(|entry| {
            let first = match entry {
                Value::Array(options) => options.first()?,
                other => other,
            };
            first.get("model")?.as_str().map(str::to_owned)
        })
        .collect()
}

/// Whether every `key=value` of a variant key holds, as deepslate reads one: a pair without a value holds when the state lacks that property.
fn key_holds(key: &str, properties: &BTreeMap<String, String>) -> bool {
    key.split(',').all(|pair| {
        let mut sides = pair.split('=');
        let name = sides.next().unwrap_or_default();
        properties.get(name).map(String::as_str) == sides.next()
    })
}

/// Whether a multipart `when` holds, as deepslate reads one, or `None` where deepslate would fail on it (a value that is not a string, read before any condition fails).
fn when_holds(when: &Value, properties: &BTreeMap<String, String>) -> Option<bool> {
    let conditions = when.as_object()?;
    if let Some(any) = conditions.get("OR").and_then(Value::as_array) {
        for when in any {
            if when_holds(when, properties)? {
                return Some(true);
            }
        }
        return Some(false);
    }
    if let Some(all) = conditions.get("AND").and_then(Value::as_array) {
        for when in all {
            if !when_holds(when, properties)? {
                return Some(false);
            }
        }
        return Some(true);
    }
    for (name, wanted) in conditions {
        let found = properties.get(name);
        if !wanted
            .as_str()?
            .split('|')
            .any(|option| Some(option) == found.map(String::as_str))
        {
            return Some(false);
        }
    }
    Some(true)
}

fn models_of_blockstate(state: &Value) -> Vec<String> {
    let variants = state
        .get("variants")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|variants| variants.values());
    let parts = state
        .get("multipart")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|part| part.get("apply"));
    variants
        .chain(parts)
        .flat_map(|entry| match entry {
            Value::Array(options) => options.iter().collect(),
            other => vec![other],
        })
        .filter_map(|variant| variant.get("model")?.as_str().map(str::to_owned))
        .collect()
}

fn textures_of_model(model: &Value) -> Vec<String> {
    model
        .get("textures")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|textures| textures.values())
        .filter_map(|value| match value {
            Value::String(id) => Some(id.as_str()),
            Value::Object(sprite) => sprite.get("sprite")?.as_str(),
            _ => None,
        })
        .filter(|id| !id.starts_with('#'))
        .map(full_id)
        .collect()
}

/// A model with what it takes from its parents: the texture names, the child's winning, and the first elements up the chain.
struct Flattened {
    textures: BTreeMap<String, String>,
    elements: Option<Vec<Value>>,
}

fn flattened(model: &str, models: &BTreeMap<String, Value>) -> Option<Flattened> {
    let mut textures: BTreeMap<String, String> = BTreeMap::new();
    let mut elements = None;
    models.get(&full_id(model))?;
    let mut at = Some(full_id(model));
    for _ in 0..MAX_PARENTS {
        let Some(json) = at.take().and_then(|id| models.get(&id)) else {
            break;
        };
        if let Some(own) = json.get("textures").and_then(Value::as_object) {
            for (key, value) in own {
                let text = match value {
                    Value::String(text) => Some(text.as_str()),
                    Value::Object(sprite) => sprite.get("sprite").and_then(Value::as_str),
                    _ => None,
                };
                if let Some(text) = text {
                    textures
                        .entry(key.clone())
                        .or_insert_with(|| text.to_owned());
                }
            }
        }
        if elements.is_none() {
            elements = json.get("elements").and_then(Value::as_array).cloned();
        }
        at = json.get("parent").and_then(Value::as_str).map(full_id);
    }
    Some(Flattened { textures, elements })
}

/// Every texture the model and its parents name, `#` references left out.
pub(crate) fn model_textures(model: &str, models: &BTreeMap<String, Value>) -> Vec<String> {
    flattened(model, models)
        .map(|model| {
            model
                .textures
                .into_values()
                .filter(|id| !id.starts_with('#'))
                .map(|id| full_id(&id))
                .collect()
        })
        .unwrap_or_default()
}

/// The textures of the faces of a whole cube the model draws, its own or a parent's, once every `#` reference is followed. `None` when it draws no whole cube.
pub(crate) fn cube_textures(model: &str, models: &BTreeMap<String, Value>) -> Option<Vec<String>> {
    let Flattened { textures, elements } = flattened(model, models)?;
    let cube = elements?.into_iter().find(|element| {
        let corner = |key: &str, value: f64| {
            element
                .get(key)
                .and_then(Value::as_array)
                .is_some_and(|point| {
                    point.len() == 3 && point.iter().all(|v| v.as_f64() == Some(value))
                })
        };
        corner("from", 0.0) && corner("to", 16.0) && element.get("rotation").is_none()
    })?;
    let faces = cube.get("faces").and_then(Value::as_object)?;
    if faces.len() < 6 {
        return None;
    }
    faces
        .values()
        .map(|face| follow(face.get("texture")?.as_str()?, &textures))
        .collect()
}

/// Every model a block's blockstate names, in all its variants and parts.
pub(crate) fn block_models(state: &Value) -> Vec<String> {
    models_of_blockstate(state)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;

    use zip::{write::SimpleFileOptions, ZipWriter};

    use super::*;

    pub(crate) fn jar(path: &Path, files: &[(&str, &[u8])]) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    pub(crate) fn jar_bytes(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "launcher-schematics-assets-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("mods")).unwrap();
        dir
    }

    #[test]
    fn a_block_is_resolved_through_its_models_into_textures_also_from_a_nested_jar() {
        let dir = scratch("resolve");
        let client = dir.join("client.jar");
        jar(
            &client,
            &[
                (
                    "assets/minecraft/blockstates/stone.json",
                    br#"{"variants":{"":{"model":"block/stone"}}}"#,
                ),
                (
                    "assets/minecraft/models/block/stone.json",
                    br#"{"parent":"block/cube_all","textures":{"all":"block/stone"}}"#,
                ),
                (
                    "assets/minecraft/models/block/cube_all.json",
                    br##"{"parent":"block/cube","textures":{"particle":"#all","down":"#all","up":"#all","north":"#all","east":"#all","south":"#all","west":"#all"}}"##,
                ),
                (
                    "assets/minecraft/models/block/cube.json",
                    br##"{"parent":"builtin/generated","elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{"down":{"texture":"#down"},"up":{"texture":"#up"},"north":{"texture":"#north"},"south":{"texture":"#south"},"west":{"texture":"#west"},"east":{"texture":"#east"}}}]}"##,
                ),
                ("assets/minecraft/textures/block/stone.png", b"stone png"),
                ("assets/minecraft/textures/block/water_still.png", b"water png"),
            ],
        );
        let inner = jar_bytes(&[
            (
                "assets/simulated/blockstates/sail.json",
                br#"{"multipart":[{"apply":[{"model":"simulated:block/sail"}]},{"when":{"up":"true"},"apply":{"model":"simulated:block/sail_up"}}]}"#,
            ),
            (
                "assets/simulated/models/block/sail.json",
                br#"{"textures":{"0":{"sprite":"simulated:block/canvas"}}}"#,
            ),
            ("assets/simulated/textures/block/canvas.png", b"canvas png"),
        ]);
        jar(
            &dir.join("mods").join("aeronautics.jar"),
            &[
                ("META-INF/jarjar/simulated.jar", &inner),
                ("assets/aeronautics/lang/en_us.json", b"{}"),
            ],
        );
        fs::write(dir.join("mods").join("off.jar.disabled"), b"x").unwrap();
        jar(&dir.join("mods").join("broken.jar"), &[]);
        fs::write(dir.join("mods").join("not-a-zip.jar"), b"not a zip").unwrap();

        let index = Index::of(stamps(&client, &dir.join("mods")));
        assert!(index.has_namespace("minecraft"));
        assert!(!index.has_namespace("aeronautics"));
        assert!(!index.has_namespace("simulated"));
        let blocks: BTreeSet<String> = ["minecraft:stone", "simulated:sail", "create:shaft"]
            .iter()
            .map(|id| (*id).to_owned())
            .collect();
        let resolved = resolve(
            &index,
            &blocks,
            &BTreeSet::new(),
            &UsedStates::new(),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        assert_eq!(resolved.missing, ["create:shaft"]);
        assert_eq!(
            resolved.blockstates.keys().collect::<Vec<_>>(),
            ["minecraft:stone", "simulated:sail"]
        );
        assert_eq!(
            resolved.models.keys().collect::<Vec<_>>(),
            [
                "minecraft:block/cube",
                "minecraft:block/cube_all",
                "minecraft:block/stone",
                "simulated:block/sail"
            ]
        );
        assert_eq!(resolved.textures["minecraft:block/stone"], b"stone png");
        assert_eq!(resolved.textures["simulated:block/canvas"], b"canvas png");
        assert_eq!(
            resolved.textures["minecraft:block/water_still"],
            b"water png"
        );
        assert!(!resolved.textures.contains_key("minecraft:block/lava_still"));
        assert_eq!(
            cube_textures("block/stone", &resolved.models),
            Some(vec!["minecraft:block/stone".to_owned(); 6])
        );
        assert_eq!(
            cube_textures("simulated:block/sail", &resolved.models),
            None
        );
        assert!(index.is_of(&stamps(&client, &dir.join("mods"))));
        jar(&dir.join("mods").join("new.jar"), &[]);
        assert!(!index.is_of(&stamps(&client, &dir.join("mods"))));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn obj_models_of_parts_and_of_used_blockstates_become_meshes() {
        let dir = scratch("bogey");
        let client = dir.join("client.jar");
        jar(
            &client,
            &[("assets/minecraft/models/block/block.json", b"{}")],
        );
        jar(
            &dir.join("mods").join("create.jar"),
            &[
                (
                    "assets/create/blockstates/small_bogey.json",
                    br#"{"variants":{"axis=z":{"model":"create:block/track/bogey/top"}}}"#,
                ),
                (
                    "assets/create/blockstates/track.json",
                    br#"{"variants":{"shape=xo":{"model":"create:block/track/diag"},"shape=zo":{"model":"create:block/track/unused"}}}"#,
                ),
                (
                    "assets/create/models/block/track/unused.json",
                    br#"{"parent":"create:block/track/bogey/textures","loader":"neoforge:obj","model":"create:models/block/track/bogey/bogey_frame.obj"}"#,
                ),
                (
                    "assets/create/models/block/track/diag.json",
                    br#"{"parent":"create:block/track/bogey/textures","loader":"neoforge:obj","model":"create:models/block/track/bogey/bogey_frame.obj"}"#,
                ),
                (
                    "assets/create/models/block/track/bogey/top.json",
                    br#"{"parent":"block/block","textures":{"4":"create:block/bogey/top"}}"#,
                ),
                (
                    "assets/create/models/block/track/bogey/textures.json",
                    br#"{"parent":"block/block","textures":{"bogey":"create:block/bogey/frame","wheel":"create:block/bogey/wheel"}}"#,
                ),
                (
                    "assets/create/models/block/track/bogey/bogey_frame.json",
                    br#"{"parent":"create:block/track/bogey/textures","porting_lib:loader":"porting_lib:obj","flip_v":true,"model":"create:models/block/track/bogey/bogey_frame.obj"}"#,
                ),
                (
                    "assets/create/models/block/track/bogey/bogey_frame.obj",
                    b"mtllib bogey_frame.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nusemtl Body\nf 1/1 2/2 3/3\nusemtl Gone\nf 1/1 2/2 3/3\n",
                ),
                (
                    "assets/create/models/block/track/bogey/bogey_frame.mtl",
                    b"newmtl Body\nmap_Kd #bogey\nnewmtl Gone\nmap_Kd #nothing\n",
                ),
                (
                    "assets/create/models/block/track/bogey/bogey_wheel.json",
                    br#"{"parent":"create:block/track/bogey/textures","loader":"neoforge:obj","model":"create:models/block/track/bogey/missing.obj"}"#,
                ),
                (
                    "assets/create/models/block/shaft.json",
                    br#"{"textures":{"0":"create:block/axis"},"elements":[]}"#,
                ),
                ("assets/create/textures/block/bogey/frame.png", b"frame png"),
                ("assets/create/textures/block/bogey/wheel.png", b"wheel png"),
                ("assets/create/textures/block/axis.png", b"axis png"),
                (
                    "assets/create/textures/block/belt/red_scroll.png",
                    b"red png",
                ),
            ],
        );
        let index = Index::of(stamps(&client, &dir.join("mods")));
        let blocks: BTreeSet<String> = ["create:small_bogey", "create:track"]
            .iter()
            .map(|id| (*id).to_owned())
            .collect();
        let parts: BTreeSet<String> = [
            "create:block/track/bogey/bogey_frame",
            "create:block/track/bogey/bogey_wheel",
            "create:block/shaft",
        ]
        .iter()
        .map(|id| (*id).to_owned())
        .collect();
        let swapped_in: BTreeSet<String> = ["create:block/belt/red_scroll".to_owned()].into();
        let properties = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
            pairs
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect()
        };
        let used: UsedStates = [
            (
                "create:small_bogey".to_owned(),
                [properties(&[("axis", "z")])].into(),
            ),
            (
                "create:track".to_owned(),
                [properties(&[("shape", "xo")])].into(),
            ),
        ]
        .into();
        let resolved = resolve(
            &index,
            &blocks,
            &BTreeSet::new(),
            &used,
            &parts,
            &swapped_in,
        );
        assert!(resolved.missing.is_empty());
        assert!(resolved
            .models
            .contains_key("create:block/track/bogey/bogey_frame"));
        assert!(resolved.models.contains_key("create:block/shaft"));
        assert!(resolved.models.contains_key("create:block/track/diag"));
        assert_eq!(
            resolved.meshes.keys().collect::<Vec<_>>(),
            [
                "create:block/track/bogey/bogey_frame",
                "create:block/track/diag"
            ]
        );
        let frame = &resolved.meshes["create:block/track/bogey/bogey_frame"];
        assert_eq!(frame.len(), 1);
        assert_eq!(frame[0].texture, "create:block/bogey/frame");
        assert_eq!(
            frame[0].corners,
            [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 1.0, 0.0]
        );
        assert_eq!(resolved.textures["create:block/bogey/frame"], b"frame png");
        assert_eq!(resolved.textures["create:block/axis"], b"axis png");
        assert_eq!(
            resolved.textures["create:block/belt/red_scroll"],
            b"red png"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_obj_model_reads_the_material_library_its_mtl_override_names() {
        let dir = scratch("mtl-override");
        let client = dir.join("client.jar");
        jar(
            &client,
            &[("assets/minecraft/models/block/block.json", b"{}")],
        );
        jar(
            &dir.join("mods").join("create_bb.jar"),
            &[
                (
                    "assets/create_bb/models/block/bogie/wheels.obj",
                    b"mtllib wheels.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nusemtl wheels\nf 1/1 2/2 3/3\n",
                ),
                (
                    "assets/create_bb/models/block/bogie/textures.mtl",
                    b"newmtl wheels\nmap_Kd #wheel\n",
                ),
            ],
        );
        let index = Index::of(stamps(&client, &dir.join("mods")));
        let mut files = Files {
            open: HashMap::new(),
        };
        let model: Value = serde_json::from_str(
            r#"{"loader":"neoforge:obj","model":"create_bb:models/block/bogie/wheels.obj","mtl_override":"create_bb:models/block/bogie/textures.mtl","textures":{"wheel":"create_bb:block/bogie/wheel"}}"#,
        )
        .unwrap();
        let models: BTreeMap<String, Value> =
            [("create_bb:block/bogie/wheels".to_owned(), model.clone())].into();
        let groups = obj_mesh(
            &index,
            &mut files,
            "create_bb:block/bogie/wheels",
            &model,
            &models,
        )
        .unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].texture, "create_bb:block/bogie/wheel");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_block_entity_draws_its_item_model_when_that_has_every_box_of_its_own_and_more() {
        let dir = scratch("item-models");
        let client = dir.join("client.jar");
        jar(
            &client,
            &[("assets/minecraft/models/block/block.json", b"{}")],
        );
        let body = r##"{"from":[0,0,0],"to":[16,4,16],"faces":{"up":{"texture":"#case"}}}"##;
        let head = r##"{"from":[4,4,4],"to":[12,8,12],"faces":{"up":{"texture":"#head"}}}"##;
        let block_model = format!(
            r#"{{"parent":"block/block","textures":{{"case":"create:block/case"}},"elements":[{body}]}}"#
        );
        let item_model = format!(
            r#"{{"parent":"block/block","textures":{{"case":"create:block/case","head":"create:block/head"}},"elements":[{body},{head}]}}"#
        );
        let moved = r##"{"from":[0,4,0],"to":[16,8,16],"faces":{"up":{"texture":"#case"}}}"##;
        let moved_item = format!(r#"{{"elements":[{moved},{head}]}}"#);
        let loaded_item = format!(
            r#"{{"loader":"neoforge:composite","textures":{{"case":"create:block/case","head":"create:block/head"}},"elements":[{body},{head}]}}"#
        );
        let loaded_block = format!(
            r#"{{"loader":"neoforge:composite","textures":{{"case":"create:block/case"}},"elements":[{body}]}}"#
        );
        let drum_model = r##"{"textures":{"case":"create:block/case"},"elements":[{"from":[0.0,0,0],"to":[16,4.0,16],"rotation":{"angle":0,"axis":"y","origin":[8,8,8]},"faces":{"up":{"texture":"#case"}}}]}"##;
        jar(
            &dir.join("mods").join("create.jar"),
            &[
                (
                    "assets/create/blockstates/press.json",
                    br#"{"variants":{"facing=east":{"model":"create:block/press/block","y":90},"facing=north":[{"model":"create:block/press/block"}]}}"#,
                ),
                (
                    "assets/create/models/block/press/block.json",
                    block_model.as_bytes(),
                ),
                (
                    "assets/create/models/item/press.json",
                    br#"{"parent":"create:block/press/item"}"#,
                ),
                (
                    "assets/create/models/block/press/item.json",
                    item_model.as_bytes(),
                ),
                (
                    "assets/create/blockstates/fan.json",
                    br#"{"variants":{"":{"model":"create:block/press/block"}}}"#,
                ),
                ("assets/create/models/item/fan.json", moved_item.as_bytes()),
                (
                    "assets/create/blockstates/stand.json",
                    br#"{"multipart":[{"apply":{"model":"create:block/press/block"}}]}"#,
                ),
                (
                    "assets/create/models/item/stand.json",
                    br#"{"parent":"create:block/press/item"}"#,
                ),
                (
                    "assets/create/blockstates/pole.json",
                    br#"{"multipart":[{"apply":{"model":"create:block/press/block"}},{"when":{"up":"true"},"apply":{"model":"create:block/pole_cap"}}]}"#,
                ),
                (
                    "assets/create/models/item/pole.json",
                    br#"{"parent":"create:block/press/item"}"#,
                ),
                (
                    "assets/create/blockstates/sides.json",
                    br#"{"multipart":[{"when":{"north":"true"},"apply":{"model":"create:block/press/block"}},{"when":{"east":"true"},"apply":{"model":"create:block/press/block","y":90}}]}"#,
                ),
                (
                    "assets/create/models/item/sides.json",
                    br#"{"parent":"create:block/press/item"}"#,
                ),
                (
                    "assets/create/blockstates/pair.json",
                    br#"{"multipart":[{"apply":{"model":"create:block/press/block"}},{"apply":{"model":"create:block/press/block","y":180}}]}"#,
                ),
                (
                    "assets/create/models/item/pair.json",
                    br#"{"parent":"create:block/press/item"}"#,
                ),
                (
                    "assets/create/blockstates/drum.json",
                    br#"{"variants":{"":{"model":"create:block/drum"}}}"#,
                ),
                ("assets/create/models/block/drum.json", drum_model.as_bytes()),
                (
                    "assets/create/models/item/drum.json",
                    br#"{"parent":"create:block/press/item"}"#,
                ),
                (
                    "assets/create/blockstates/gauge.json",
                    br#"{"variants":{"":{"model":"create:block/press/block"}}}"#,
                ),
                (
                    "assets/create/models/item/gauge.json",
                    br#"{"parent":"create:block/gauge/item"}"#,
                ),
                ("assets/create/models/block/gauge/item.json", loaded_item.as_bytes()),
                (
                    "assets/create/blockstates/valve.json",
                    br#"{"variants":{"":{"model":"create:block/valve"}}}"#,
                ),
                ("assets/create/models/block/valve.json", loaded_block.as_bytes()),
                (
                    "assets/create/models/item/valve.json",
                    br#"{"parent":"create:block/press/item"}"#,
                ),
                ("assets/create/textures/block/case.png", b"case png"),
                ("assets/create/textures/block/head.png", b"head png"),
            ],
        );
        let index = Index::of(stamps(&client, &dir.join("mods")));
        let ids =
            |ids: &[&str]| -> BTreeSet<String> { ids.iter().map(|id| (*id).to_owned()).collect() };
        let resolved = resolve(
            &index,
            &ids(&[
                "create:press",
                "create:fan",
                "create:stand",
                "create:pole",
                "create:sides",
                "create:pair",
                "create:drum",
                "create:gauge",
                "create:valve",
            ]),
            &ids(&[
                "create:press",
                "create:fan",
                "create:pole",
                "create:sides",
                "create:pair",
                "create:drum",
                "create:gauge",
                "create:valve",
            ]),
            &UsedStates::new(),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        let press = &resolved.blockstates["create:press"]["variants"];
        assert_eq!(press["facing=east"]["model"], "create:item/press");
        assert_eq!(press["facing=east"]["y"], 90);
        assert_eq!(press["facing=north"][0]["model"], "create:item/press");
        assert!(resolved.models.contains_key("create:item/press"));
        assert!(resolved.models.contains_key("create:block/press/item"));
        assert_eq!(resolved.textures["create:block/head"], b"head png");
        assert_eq!(
            resolved.blockstates["create:fan"]["variants"][""]["model"],
            "create:block/press/block"
        );
        assert!(!resolved.models.contains_key("create:item/fan"));
        assert_eq!(
            resolved.blockstates["create:stand"]["multipart"][0]["apply"]["model"],
            "create:block/press/block"
        );
        assert_eq!(
            resolved.blockstates["create:drum"]["variants"][""]["model"],
            "create:item/drum"
        );
        assert_eq!(
            resolved.blockstates["create:gauge"]["variants"][""]["model"],
            "create:block/press/block"
        );
        assert!(!resolved.models.contains_key("create:block/gauge/item"));
        assert_eq!(
            resolved.blockstates["create:valve"]["variants"][""]["model"],
            "create:block/valve"
        );
        let pole = &resolved.blockstates["create:pole"]["multipart"];
        assert_eq!(pole[0]["apply"]["model"], "create:item/pole");
        assert_eq!(pole[1]["apply"]["model"], "create:block/pole_cap");
        for block in ["create:sides", "create:pair"] {
            for part in resolved.blockstates[block]["multipart"].as_array().unwrap() {
                assert_eq!(
                    part["apply"]["model"], "create:block/press/block",
                    "{block}"
                );
            }
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_blockstate_draws_the_models_deepslate_picks_for_a_state() {
        let properties = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
            pairs
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect()
        };
        let json = |text: &str| -> Value { serde_json::from_str(text).unwrap() };
        let variants = json(
            r#"{"variants":{"axis=x,raised=false":{"model":"a:x"},"axis=z,raised=true":[{"model":"a:z1"},{"model":"a:z2"}]}}"#,
        );
        assert_eq!(
            models_for(&variants, &properties(&[("axis", "z"), ("raised", "true")])),
            ["a:z1"]
        );
        assert!(models_for(
            &variants,
            &properties(&[("axis", "y"), ("raised", "false")])
        )
        .is_empty());
        let empty_key_first =
            json(r#"{"variants":{"axis=x":{"model":"a:x"},"":{"model":"a:any"}}}"#);
        assert_eq!(
            models_for(&empty_key_first, &properties(&[("axis", "x")])),
            ["a:any"]
        );
        let both = json(
            r#"{"variants":{"":{"model":"a:variant"}},"multipart":[{"apply":{"model":"a:piece"}}]}"#,
        );
        assert_eq!(models_for(&both, &properties(&[])), ["a:variant"]);
        let multipart = json(
            r#"{"multipart":[{"apply":{"model":"a:base"}},{"when":{"north":"true|side"},"apply":{"model":"a:north"}},{"when":{"OR":[{"east":"true"},{"west":"true"}]},"apply":{"model":"a:sides"}},{"when":{"AND":[{"east":"true"},{"up":"true"}]},"apply":{"model":"a:corner"}},{"when":{"a":"x","b":true},"apply":{"model":"a:never"}}]}"#,
        );
        assert_eq!(
            models_for(
                &multipart,
                &properties(&[("north", "side"), ("west", "true")])
            ),
            ["a:base", "a:north", "a:sides"]
        );
        assert_eq!(
            models_for(&multipart, &properties(&[("east", "true"), ("up", "true")])),
            ["a:base", "a:sides", "a:corner"]
        );
        assert!(models_for(&multipart, &properties(&[("a", "x")])).is_empty());
    }

    #[test]
    fn an_id_that_climbs_out_of_its_folder_is_never_read() {
        let dir = scratch("climb");
        let client = dir.join("client.jar");
        jar(
            &client,
            &[
                ("assets/minecraft/blockstates/x.json", b"{}"),
                ("assets/minecraft/secret.json", b"{}"),
            ],
        );
        let index = Index::of(stamps(&client, &dir.join("mods")));
        let mut files = Files {
            open: HashMap::new(),
        };
        assert!(files
            .read(&index, "minecraft:x", "blockstates", "json")
            .is_some());
        assert!(files
            .read(&index, "minecraft:../secret", "blockstates", "json")
            .is_none());
        assert!(files
            .read(&index, "minecraft:a//x", "blockstates", "json")
            .is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
