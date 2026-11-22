use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Serialize;
use serde_json::Value;

use crate::{obj, structure::AIR};

mod jars;
mod models;

pub(crate) use jars::{stamps, Index};
pub(crate) use models::{
    block_models, cube_textures, flattened, model_textures, variants_for, Flattened, Variant,
};

use jars::Files;
use models::{models_for, models_of_blockstate, textures_of_model};

const MAX_PARENTS: usize = 32;
const DRAWN_TEXTURES: [&str; 4] = [
    "minecraft:block/water_still",
    "minecraft:block/water_flow",
    "minecraft:block/lava_still",
    "minecraft:block/lava_flow",
];
const ENGLISH: &str = "en_us";
const ICON_KEYS: [&str; 8] = [
    "all", "side", "texture", "front", "top", "end", "particle", "0",
];
const CHEST_TEXTURES: [(&str, &str); 3] = [
    ("minecraft:chest", "normal"),
    ("minecraft:trapped_chest", "trapped"),
    ("minecraft:ender_chest", "ender"),
];
const OBJ_LOADERS: [&str; 3] = ["neoforge:obj", "forge:obj", "porting_lib:obj"];
const LOADER_KEYS: [&str; 2] = ["loader", "porting_lib:loader"];
const MINECRAFT: (&str, &str) = ("minecraft", "Minecraft");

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
    /// The texture of every listed item that is not a block, as its item model names it.
    pub(crate) item_icons: BTreeMap<String, String>,
}

/// The jars as they are opened for one view, each once, and what is asked of them before the blocks are looked up: which IDs an item goes by, as their item models tell, which blocks fill their whole space, and what a blockstate draws for a state.
pub(crate) struct Items<'a> {
    index: &'a Index,
    files: Files,
    known: HashMap<String, bool>,
    whole: HashMap<String, bool>,
    blockstates: HashMap<String, Option<Value>>,
}

impl<'a> Items<'a> {
    pub(crate) fn of(index: &'a Index) -> Self {
        Self {
            index,
            files: Files {
                open: HashMap::new(),
            },
            known: HashMap::new(),
            whole: HashMap::new(),
            blockstates: HashMap::new(),
        }
    }

    fn blockstate(&mut self, block: &str) -> Option<&Value> {
        let Self {
            index,
            files,
            blockstates,
            ..
        } = self;
        blockstates
            .entry(block.to_owned())
            .or_insert_with(|| {
                files
                    .read(index, block, "blockstates", "json")
                    .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            })
            .as_ref()
    }

    /// Whether a block fills its whole space: every model its blockstate names draws a whole cube. A block no jar describes does not.
    pub(crate) fn is_whole_cube(&mut self, block: &str) -> bool {
        if let Some(whole) = self.whole.get(block) {
            return *whole;
        }
        let wanted = self.blockstate(block).map(block_models).unwrap_or_default();
        let mut models = BTreeMap::new();
        read_models(
            self.index,
            &mut self.files,
            wanted.clone(),
            &mut models,
            &mut BTreeSet::new(),
        );
        let whole = !wanted.is_empty()
            && wanted
                .iter()
                .all(|model| cube_textures(model, &models).is_some());
        self.whole.insert(block.to_owned(), whole);
        whole
    }

    /// The models the blockstate of a block draws for a set of properties, each with its turns. Nothing for a block no jar describes.
    pub(crate) fn variants(
        &mut self,
        block: &str,
        properties: &BTreeMap<String, String>,
    ) -> Vec<Variant> {
        self.blockstate(block)
            .map(|state| variants_for(state, properties))
            .unwrap_or_default()
    }

    /// Whether an item goes by the ID. One of a namespace no jar has assets for is taken to have one.
    pub(crate) fn has(&mut self, id: &str) -> bool {
        if let Some(known) = self.known.get(id) {
            return *known;
        }
        let found = self.files.has_item(self.index, id);
        self.known.insert(id.to_owned(), found);
        found
    }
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

/// Looks up the blockstate of every block, the models its variants name and the `parts` models with their parents, every texture those name, and the `swapped_in` textures a mod draws in code, in place of some of them or on a mesh the launcher builds. A block of `entities` draws its item model in place of a model its blockstate names when the item model has every box of that model and more. Meshes are built for the OBJ models among the parts and among the models the `used` states draw. An item of `listed` that is none of the blocks is looked up for its name and its picture only: as a block when it is one, else by its item model.
pub(crate) fn resolve(
    jars: Items<'_>,
    blocks: &BTreeSet<String>,
    entities: &BTreeSet<String>,
    used: &UsedStates,
    parts: &BTreeSet<String>,
    swapped_in: &BTreeSet<String>,
    listed: &BTreeSet<String>,
) -> Resolved {
    let Items {
        index, mut files, ..
    } = jars;
    let mut resolved = Resolved::default();
    let mut wanted_models = Vec::new();
    let mut textures = BTreeSet::new();
    for block in blocks.iter().chain(listed.difference(blocks)) {
        let state = files
            .read(index, block, "blockstates", "json")
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        let Some(state) = state else {
            if blocks.contains(block) {
                resolved.missing.push(block.clone());
            } else if let Some(texture) = item_texture(index, &mut files, block) {
                textures.insert(texture.clone());
                resolved.item_icons.insert(block.clone(), texture);
            }
            continue;
        };
        wanted_models.extend(models_of_blockstate(&state));
        resolved.blockstates.insert(block.clone(), state);
    }
    wanted_models.extend(parts.iter().cloned());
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
    resolved.names = names(index, &mut files, &(blocks | listed));
    resolved
}

fn item_texture(index: &Index, files: &mut Files, item: &str) -> Option<String> {
    let (namespace, path) = item.split_once(':')?;
    let model: Value = files
        .read(index, &format!("{namespace}:item/{path}"), "models", "json")
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())?;
    let texture = model.get("textures")?.get("layer0")?.as_str()?;
    Some(full_id(texture))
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

/// The texture ID behind a face's texture, with every `#` reference followed through the model's texture names.
pub(crate) fn follow(reference: &str, textures: &BTreeMap<String, String>) -> Option<String> {
    let mut reference = reference.to_owned();
    for _ in 0..MAX_PARENTS {
        match reference.strip_prefix('#') {
            Some(key) => reference = textures.get(key)?.clone(),
            None => return Some(full_id(&reference)),
        }
    }
    None
}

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
        let path = path.replace('/', ".");
        let named = ["block", "item"].iter().find_map(|kind| {
            language
                .as_ref()?
                .get(format!("{kind}.{namespace}.{path}"))?
                .as_str()
        });
        if let Some(name) = named {
            names.insert(block.clone(), name.to_owned());
        }
    }
    names
}

/// Every block the jars describe with a blockstate file, the jars inside mods too, and air, which has none; each with its English name and the name of its mod.
pub(crate) fn catalog(index: &Index) -> Vec<SchematicBlock> {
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
            SchematicBlock {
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
        Items::of(index),
        blocks,
        &BTreeSet::new(),
        &UsedStates::new(),
        &BTreeSet::new(),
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

#[cfg(test)]
pub(crate) mod tests;
