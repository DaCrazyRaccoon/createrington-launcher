use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use launcher_core::files::{Kept, Key};
use serde::Serialize;
use serde_json::Value;

use crate::{
    assets::{self, Index, Items, Resolved, Wanted},
    atlas::{self, Atlas},
    belts, bogeys, checklist, flaps, frogports, girders, mimic, obj,
    pose::Pose,
    read_structure_bytes,
    structure::{self, Material, State, Structure, SubLevel},
    struts, swap, SchematicsError, Swaps,
};

const MAX_MESH_NUMBERS: usize = 64 * 1024 * 1024;

/// A block state of a schematic's palette: a block ID and its properties.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PaletteBlock {
    pub name: String,
    pub properties: BTreeMap<String, String>,
    /// For a copycat, the block it copies by part: under `material` when it has one part, else under each part's property. A block held by a copycat bracket names under `bracket` what that bracket copies.
    pub materials: BTreeMap<String, Material>,
    /// The models its mod draws for the block in code, such as a train bogey's frame and wheels, the beams a strut holds, or the bracket under a shaft.
    pub parts: Vec<Part>,
    /// Whether its parts draw all of it, so the models its blockstate names are left out: a pole in a stack of beam girders wears a model of its own, and a More Girder copycat is painted with the faces of the block it copies.
    pub parts_only: bool,
    /// How far the block and its parts are drawn from its place, in blocks along x, y and z, or `None` when they are drawn in it: a strut on the long side of a lying girder sits a sixteenth deeper in that girder.
    pub shift: Option<[f32; 3]>,
    /// The textures its mod draws in place of others on the block and its parts, by the texture a model names, such as a dyed belt's colour.
    pub swapped_textures: BTreeMap<String, String>,
    /// The item of the view's `items` its blocks are listed under. `None` for a block the schematicannon cannot place, which takes no item, and for an entry no block uses.
    pub listed_as: Option<String>,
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

/// An item a schematic takes to build, and how many of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ItemCount {
    pub id: String,
    pub count: u32,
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
    /// The parts of the build that move on their own, each drawn where the file places it: the sub-levels, then the blocks of the contraptions, those of a contraption inside a sub-level placed and turned with it. A contraption is drawn when it hangs on a bearing, a piston, a pulley, a gantry or a cannon mount, or is a loose one of Create; one of another kind, and one that rides a cart, is left out.
    pub sub_levels: Vec<SubLevel>,
    /// What the schematic takes to build, counted as the schematicannon's material checklist counts it: a copycat with what it copies, a shaft or a pipe with the bracket that holds it, a strut by the length of its beams, a double slab as two, a door or a bed once, a block no item places not at all, and for the entities of the main structure an item frame with its item, an armor stand with what it wears, a blueprint, a diagram, and glue by its durability. None of the sub-levels and none of what a contraption carries: the cannon prints neither.
    pub items: Vec<ItemCount>,
    /// What the sub-levels and the contraptions take to build together, their blocks and the entities of the sub-levels, counted by the same rules as `items`.
    pub sub_level_items: Vec<ItemCount>,
    /// The English name of each block ID and item ID whose mod names it.
    pub names: BTreeMap<String, String>,
    /// The texture that stands for each block ID and item ID in a list, one of `textures`.
    pub icons: BTreeMap<String, String>,
    /// The triangles of every part model the window is not handed as boxes, by full ID, as stretches of `mesh_data`: one the game reads from an OBJ file, and what the launcher builds as a mod does in code, the beams of a strut and a More Girder copycat painted with what it copies. An OBJ model only a blockstate names is not drawn, so it is left out.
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

/// What the view works out for one state of the palette, a step at a time.
#[derive(Debug, Default)]
pub(super) struct Entry {
    used: bool,
    pub(super) parts: Vec<Part>,
    swapped_textures: BTreeMap<String, String>,
    shift: Option<[f32; 3]>,
    has_beams: bool,
    bracket_models: Vec<assets::Variant>,
    parts_only: bool,
    listed_as: Option<String>,
}

fn part(model: String, pose: Pose) -> Part {
    Part {
        model,
        transform: pose.columns().to_vec(),
    }
}

fn targets(index: &Index, swaps: &Swaps) -> swap::Targets {
    let blocks: BTreeSet<String> = swaps.values().cloned().collect();
    assets::blockstates(index, &blocks)
        .iter()
        .map(|(block, state)| (block.clone(), swap::properties_of(state)))
        .collect()
}

pub(super) fn view(
    path: &Path,
    index: &Index,
    atlases: &Kept,
    kept_meshes: &Kept,
    swaps: &Swaps,
) -> Result<SchematicView, SchematicsError> {
    view_within(path, index, atlases, kept_meshes, swaps, MAX_MESH_NUMBERS)
}

/// The view of a schematic whose meshes hold at most `limit` numbers: the launcher stops building its own, the beams of a strut and a painted copycat, once they have taken that many, and a mesh that would pass it is not packed.
pub(super) fn view_within(
    path: &Path,
    index: &Index,
    atlases: &Kept,
    kept_meshes: &Kept,
    swaps: &Swaps,
    limit: usize,
) -> Result<SchematicView, SchematicsError> {
    let mut structure = structure::read(&read_structure_bytes(path)?)?;
    if !swaps.is_empty() {
        swap::apply(&mut structure, swaps, &targets(index, swaps));
    }
    let mut jars = Items::of(index);
    girders::settle(&mut structure, &mut |name| jars.is_whole_cube(name));

    let mut wanted = Wanted::default();
    let mut entries = drawn_from_data(&structure, &mut wanted);
    add_beams(&structure.palette, &mut entries, &mut wanted);
    wanted.entities = drawn_as_items(&structure, &entries);
    add_girders_and_brackets(&structure.palette, &mut jars, &mut entries, &mut wanted);
    let (items, sub_level_items) = list(&structure, &mut jars, &mut entries, &mut wanted);

    let mut resolved = assets::resolve(jars, &wanted);
    paint(&structure.palette, &mut entries, &mut resolved, limit);
    let atlas = atlas::build(&resolved.textures);
    let (opaque, translucent) = hiding_and_see_through(&resolved, &atlas);
    let item_icons = std::mem::take(&mut resolved.item_icons);
    let icons = icons_of(&resolved, item_icons, &atlas);
    let (meshes, mesh_data) = pack_meshes(resolved.meshes, kept_meshes, limit)?;
    let atlas_key = Key::of_bytes(&atlas.png);
    atlases.keep_once(atlas_key, &atlas.png)?;
    Ok(SchematicView {
        size: structure.size,
        palette: palette_of(structure.palette, entries, &atlas),
        blocks: structure.blocks,
        blockstates: resolved.blockstates,
        models: resolved.models,
        atlas: atlas_key.hex(),
        textures: atlas.uv,
        opaque,
        translucent,
        missing: resolved.missing,
        sub_levels: structure.sub_levels,
        items,
        sub_level_items,
        names: resolved.names,
        icons,
        meshes,
        mesh_data,
    })
}

fn drawn_from_data(structure: &Structure, wanted: &mut Wanted) -> Vec<Entry> {
    let mut entries: Vec<Entry> = structure
        .palette
        .iter()
        .map(|state| {
            let data = &state.data;
            let parts = bogeys::parts(&state.name, &state.properties, data.bogey.as_ref())
                .into_iter()
                .chain(flaps::parts(&state.name, &state.properties, data.flaps))
                .map(|(model, pose)| (model.to_owned(), pose))
                .chain(belts::parts(
                    &state.name,
                    &state.properties,
                    data.belt.as_ref(),
                ))
                .chain(frogports::parts(&state.name, data.frogport.as_ref()))
                .map(|(model, pose)| part(model, pose))
                .collect();
            let shift = data
                .strut
                .as_ref()
                .and_then(|strut| struts::shift_of(&state.name, &state.properties, strut));
            Entry {
                parts,
                swapped_textures: belts::swapped_textures(&state.name, data.belt.as_ref()),
                shift,
                parts_only: girders::replaces_own_models(state.girder.as_ref()),
                ..Entry::default()
            }
        })
        .collect();
    let grids = std::iter::once(structure.blocks.as_slice()).chain(structure.moving_blocks());
    for [.., state] in grids.flat_map(|blocks| blocks.as_chunks::<4>().0) {
        entries[*state as usize].used = true;
    }
    for (state, entry) in structure.palette.iter().zip(&entries) {
        if !entry.used {
            continue;
        }
        wanted
            .used
            .entry(state.name.clone())
            .or_default()
            .insert(state.properties.clone());
        wanted.blocks.insert(state.name.clone());
        let copied = state.data.materials.values();
        wanted
            .blocks
            .extend(copied.map(|material| material.name.clone()));
        let models = entry.parts.iter().map(|part| part.model.clone());
        wanted.parts.extend(models);
        wanted
            .swapped_in
            .extend(entry.swapped_textures.values().cloned());
    }
    entries
}

fn add_beams(palette: &[State], entries: &mut [Entry], wanted: &mut Wanted) {
    for (index, (state, entry)) in palette.iter().zip(entries).enumerate() {
        let drawn = state
            .data
            .strut
            .as_ref()
            .is_some_and(|strut| strut.beams.iter().any(|beam| beam.peer.is_some()));
        let Some(look) = struts::look_of(&state.name).filter(|_| entry.used && drawn) else {
            continue;
        };
        wanted.parts.insert(look.segment);
        wanted.swapped_in.insert(look.cap);
        let [x, y, z] = entry.shift.unwrap_or_default();
        let back = Pose::IDENTITY.translate(-x, -y, -z);
        entry.parts.push(part(beams_id(index), back));
        entry.has_beams = true;
    }
}

pub(super) fn drawn_as_items(structure: &Structure, entries: &[Entry]) -> BTreeSet<String> {
    let drawn_in_code: BTreeSet<&str> = structure
        .palette
        .iter()
        .zip(entries)
        .filter(|(_, entry)| !entry.parts.is_empty())
        .map(|(state, _)| state.name.as_str())
        .chain(flaps::TUNNELS)
        .collect();
    structure
        .block_entities
        .iter()
        .filter(|name| !drawn_in_code.contains(name.as_str()))
        .cloned()
        .collect()
}

fn add_girders_and_brackets(
    palette: &[State],
    jars: &mut Items<'_>,
    entries: &mut [Entry],
    wanted: &mut Wanted,
) {
    for (state, entry) in palette.iter().zip(entries) {
        entry.bracket_models = state
            .data
            .bracket
            .iter()
            .flat_map(|bracket| jars.variants(&bracket.name, &bracket.properties))
            .map(|variant| assets::Variant {
                model: assets::full_id(&variant.model),
                ..variant
            })
            .collect();
        let held_by = entry.bracket_models.iter().map(|variant| {
            let pose = Pose::IDENTITY
                .center()
                .rotate_y(-variant.y)
                .rotate_x(-variant.x)
                .uncenter();
            (variant.model.clone(), pose)
        });
        let added: Vec<Part> =
            girders::parts(&state.name, &state.properties, state.girder.as_ref())
                .into_iter()
                .chain(held_by)
                .map(|(model, pose)| part(model, pose))
                .collect();
        if entry.used {
            wanted
                .parts
                .extend(added.iter().map(|part| part.model.clone()));
        }
        entry.parts.extend(added);
    }
}

fn list(
    structure: &Structure,
    jars: &mut Items<'_>,
    entries: &mut [Entry],
    wanted: &mut Wanted,
) -> (Vec<ItemCount>, Vec<ItemCount>) {
    let palette = &structure.palette;
    let mut main = checklist::of(palette, &[&structure.blocks], &mut |id| jars.has(id));
    let mut moving = checklist::of(palette, &structure.moving_blocks(), &mut |id| jars.has(id));
    checklist::add_entities(&mut main.items, &structure.entities);
    checklist::add_entities(&mut moving.items, &structure.moving_entities);
    wanted.listed = main
        .items
        .keys()
        .chain(moving.items.keys())
        .cloned()
        .collect();
    let rows = main.rows.into_iter().zip(moving.rows);
    for (entry, (main, moving)) in entries.iter_mut().zip(rows) {
        entry.listed_as = main.or(moving);
    }
    let counts = |items: BTreeMap<String, u32>| -> Vec<ItemCount> {
        items
            .into_iter()
            .map(|(id, count)| ItemCount { id, count })
            .collect()
    };
    (counts(main.items), counts(moving.items))
}

fn numbers_of(mesh: &[obj::Group]) -> usize {
    mesh.iter().map(|group| group.corners.len()).sum()
}

fn paint(palette: &[State], entries: &mut [Entry], resolved: &mut Resolved, limit: usize) {
    let mut room = limit;
    for (index, (state, entry)) in palette.iter().zip(entries).enumerate() {
        if !entry.used {
            continue;
        }
        let faces_of = |part: &str, turn: u8| {
            let copied = state.data.materials.get(part)?;
            mimic::faces_of(copied, turn, &resolved.blockstates, &resolved.models)
        };
        let own = faces_of(structure::MATERIAL, state.data.turns[0])
            .filter(|_| mimic::is_copycat(&state.name));
        let of_the_bracket = faces_of(structure::BRACKET_MATERIAL, state.data.turns[1]);
        if let Some(strut) = state.data.strut.as_ref().filter(|_| entry.has_beams) {
            let beams = struts::mesh(
                &state.name,
                &state.properties,
                strut,
                &resolved.models,
                own.as_ref(),
                &mut room,
            );
            resolved.meshes.insert(beams_id(index), beams);
        }
        if let Some(faces) = own.as_ref().filter(|_| room > 0) {
            let brackets = girders::brackets(&state.name, state.girder.as_ref());
            let pieces: Vec<mimic::Piece> = resolved
                .blockstates
                .get(&state.name)
                .map(|own| assets::variants_for(own, &state.properties))
                .unwrap_or_default()
                .into_iter()
                .map(|variant| mimic::Piece {
                    model: variant.model,
                    x: variant.x,
                    y: variant.y,
                    every_face: true,
                })
                .chain(brackets.iter().map(|model| mimic::Piece {
                    model: model.clone(),
                    x: 0.0,
                    y: 0.0,
                    every_face: false,
                }))
                .collect();
            let painted = mimic::painted(&pieces, faces, &resolved.models);
            room = room.saturating_sub(numbers_of(&painted));
            if !painted.is_empty() {
                entry.parts.retain(|part| !brackets.contains(&part.model));
                entry.parts.push(part(painted_id(index), Pose::IDENTITY));
                resolved.meshes.insert(painted_id(index), painted);
                entry.parts_only = true;
            }
        }
        if let Some(faces) = of_the_bracket.as_ref().filter(|_| room > 0) {
            let pieces: Vec<mimic::Piece> = entry
                .bracket_models
                .iter()
                .map(|variant| mimic::Piece {
                    model: variant.model.clone(),
                    x: variant.x,
                    y: variant.y,
                    every_face: true,
                })
                .collect();
            let painted = mimic::painted(&pieces, faces, &resolved.models);
            room = room.saturating_sub(numbers_of(&painted));
            if !painted.is_empty() {
                entry
                    .parts
                    .retain(|part| pieces.iter().all(|piece| piece.model != part.model));
                entry
                    .parts
                    .push(part(painted_bracket_id(index), Pose::IDENTITY));
                resolved.meshes.insert(painted_bracket_id(index), painted);
            }
        }
    }
    if room == 0 {
        log::warn!("the meshes built for the view stop short: they would pass {limit} numbers");
    }
}

fn hiding_and_see_through(resolved: &Resolved, atlas: &Atlas) -> (Vec<String>, Vec<String>) {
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
    (opaque, translucent)
}

fn icons_of(
    resolved: &Resolved,
    item_icons: BTreeMap<String, String>,
    atlas: &Atlas,
) -> BTreeMap<String, String> {
    resolved
        .blockstates
        .iter()
        .filter_map(|(block, state)| {
            let texture = assets::icon_texture(state, &resolved.models)?;
            Some((block.clone(), texture))
        })
        .chain(item_icons)
        .filter(|(_, texture)| atlas.uv.contains_key(texture))
        .collect()
}

fn palette_of(palette: Vec<State>, entries: Vec<Entry>, atlas: &Atlas) -> Vec<PaletteBlock> {
    palette
        .into_iter()
        .zip(entries)
        .map(|(state, entry)| PaletteBlock {
            name: state.name,
            properties: state.properties,
            materials: state.data.materials,
            parts: entry.parts,
            parts_only: entry.parts_only,
            shift: entry.shift,
            swapped_textures: entry
                .swapped_textures
                .into_iter()
                .filter(|(from, to)| atlas.uv.contains_key(from) && atlas.uv.contains_key(to))
                .collect(),
            listed_as: entry.listed_as,
        })
        .collect()
}

fn beams_id(palette_index: usize) -> String {
    format!("launcher:strut_beams/{palette_index}")
}

fn painted_id(palette_index: usize) -> String {
    format!("launcher:painted/{palette_index}")
}

fn painted_bracket_id(palette_index: usize) -> String {
    format!("launcher:painted_bracket/{palette_index}")
}

type PackedMeshes = (BTreeMap<String, Vec<MeshGroup>>, Option<String>);

/// Lays every mesh's numbers end to end as little-endian floats, keeps them in the cache once, and answers each group's stretch with the key. It holds at most `limit` numbers: a group that would pass it is left out, with a warning, rather than given a stretch the window cannot read.
pub(super) fn pack_meshes(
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
