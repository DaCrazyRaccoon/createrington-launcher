use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use launcher_core::files::{Kept, Key};
use serde::Serialize;
use serde_json::Value;

use crate::{
    assets::{self, Index, Items},
    atlas, belts, bogeys, checklist, flaps, frogports, girders, mimic, obj,
    pose::Pose,
    read_structure_bytes, structure, struts, swap, SchematicsError, Swaps,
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

/// A block a copycat copies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Material {
    pub name: String,
    pub properties: BTreeMap<String, String>,
}

/// An item a schematic takes to build, and how many of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ItemCount {
    pub id: String,
    pub count: u32,
}

/// A part of a schematic that moves on its own in the game: a box of blocks with its own place and turn. Either what Sable calls a sub-level, such as a turret on a swivel bearing, or the blocks a contraption carries, such as a cannon's barrel or what a bearing turns.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct SubLevel {
    /// Width, height and length of its box in blocks.
    pub size: [i32; 3],
    /// Four numbers a block that is not air: x, y, z in its own box and its index in the view's palette.
    pub blocks: Vec<u32>,
    /// Where the low corner of its box lies, in blocks from the low corner of the main structure.
    pub position: [f64; 3],
    /// The quaternion its box is turned by about its low corner: x, y, z and w, of length one.
    pub orientation: [f64; 4],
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

pub(super) fn drawn_as_items(
    structure: &structure::Structure,
    parts: &[Vec<Part>],
) -> BTreeSet<String> {
    let drawn_in_code: BTreeSet<&str> = structure
        .palette
        .iter()
        .zip(parts)
        .filter(|(_, parts)| !parts.is_empty())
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
    let mut structure = structure::read(&read_structure_bytes(path)?)?;
    if !swaps.is_empty() {
        swap::apply(&mut structure, swaps, &targets(index, swaps));
    }
    let mut item_ids = Items::of(index);
    girders::settle(&mut structure, &mut |name| item_ids.is_whole_cube(name));
    let moving = structure.moving_blocks();
    let used: BTreeSet<usize> = std::iter::once(structure.blocks.as_slice())
        .chain(moving.iter().copied())
        .flat_map(|blocks| blocks.as_chunks::<4>().0)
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
    let mut parts: Vec<Vec<Part>> = structure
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
    let mut part_models: BTreeSet<String> = used
        .iter()
        .flat_map(|index| parts[*index].iter().map(|part| part.model.clone()))
        .collect();
    let mut swapped_in: BTreeSet<String> = used
        .iter()
        .flat_map(|index| swapped[*index].values().cloned())
        .collect();
    let shifts: Vec<Option<[f32; 3]>> = structure
        .palette
        .iter()
        .map(|state| struts::shift_of(&state.name, &state.properties, state.strut.as_ref()?))
        .collect();
    let with_beams: Vec<usize> = used
        .iter()
        .copied()
        .filter(|index| {
            let state = &structure.palette[*index];
            let drawn = state
                .strut
                .as_ref()
                .is_some_and(|strut| strut.beams.iter().any(|beam| beam.peer.is_some()));
            drawn && struts::look_of(&state.name).is_some()
        })
        .collect();
    for index in &with_beams {
        if let Some(look) = struts::look_of(&structure.palette[*index].name) {
            part_models.insert(look.segment);
            swapped_in.insert(look.cap);
        }
        let [x, y, z] = shifts[*index].unwrap_or_default();
        parts[*index].push(Part {
            model: beams_id(*index),
            transform: Pose::IDENTITY.translate(-x, -y, -z).columns().to_vec(),
        });
    }
    let as_items = drawn_as_items(&structure, &parts);
    let mut holders: Vec<Vec<assets::Variant>> = Vec::with_capacity(structure.palette.len());
    for (index, state) in structure.palette.iter().enumerate() {
        let holder: Vec<assets::Variant> = state
            .bracket
            .iter()
            .flat_map(|bracket| item_ids.variants(&bracket.name, &bracket.properties))
            .map(|variant| assets::Variant {
                model: assets::full_id(&variant.model),
                ..variant
            })
            .collect();
        let held_by = holder.iter().map(|variant| {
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
                .map(|(model, pose)| Part {
                    model,
                    transform: pose.columns().to_vec(),
                })
                .collect();
        if used.contains(&index) {
            part_models.extend(added.iter().map(|part| part.model.clone()));
        }
        parts[index].extend(added);
        holders.push(holder);
    }
    let mut checklist = checklist::of(&structure.palette, &[&structure.blocks], &mut |id| {
        item_ids.has(id)
    });
    let mut moving_checklist =
        checklist::of(&structure.palette, &moving, &mut |id| item_ids.has(id));
    checklist::add_entities(&mut checklist.items, &structure.entities);
    checklist::add_entities(&mut moving_checklist.items, &structure.moving_entities);
    let listed: BTreeSet<String> = checklist
        .items
        .keys()
        .chain(moving_checklist.items.keys())
        .cloned()
        .collect();
    let rows: Vec<Option<String>> = checklist
        .rows
        .into_iter()
        .zip(moving_checklist.rows)
        .map(|(main, moving)| main.or(moving))
        .collect();
    let counts = |items: BTreeMap<String, u32>| -> Vec<ItemCount> {
        items
            .into_iter()
            .map(|(id, count)| ItemCount { id, count })
            .collect()
    };
    let items = counts(checklist.items);
    let sub_level_items = counts(moving_checklist.items);
    let sub_levels: Vec<SubLevel> = std::mem::take(&mut structure.sub_levels)
        .into_iter()
        .map(|part| SubLevel {
            size: part.size,
            blocks: part.blocks,
            position: part.position,
            orientation: part.orientation,
        })
        .collect();
    let mut resolved = assets::resolve(
        item_ids,
        &names,
        &as_items,
        &used_states,
        &part_models,
        &swapped_in,
        &listed,
    );
    let mut parts_only: Vec<bool> = structure
        .palette
        .iter()
        .map(|state| girders::replaces_own_models(state.girder.as_ref()))
        .collect();
    for index in used.iter().copied() {
        let state = &structure.palette[index];
        let faces_of = |part: &str, turn: u8| {
            let copied = state.materials.get(part)?;
            mimic::faces_of(copied, turn, &resolved.blockstates, &resolved.models)
        };
        let own = faces_of(structure::MATERIAL, state.turns[0])
            .filter(|_| mimic::is_copycat(&state.name));
        if let Some(strut) = state.strut.as_ref().filter(|_| with_beams.contains(&index)) {
            let beams = struts::mesh(
                &state.name,
                &state.properties,
                strut,
                &resolved.models,
                own.as_ref(),
            );
            resolved.meshes.insert(beams_id(index), beams);
        }
        let painted_part = |id: String| Part {
            model: id,
            transform: Pose::IDENTITY.columns().to_vec(),
        };
        if let Some(faces) = &own {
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
            if !painted.is_empty() {
                parts[index].retain(|part| !brackets.contains(&part.model));
                parts[index].push(painted_part(painted_id(index)));
                resolved.meshes.insert(painted_id(index), painted);
                parts_only[index] = true;
            }
        }
        if let Some(faces) = faces_of(structure::BRACKET_MATERIAL, state.turns[1]) {
            let pieces: Vec<mimic::Piece> = holders[index]
                .iter()
                .map(|variant| mimic::Piece {
                    model: variant.model.clone(),
                    x: variant.x,
                    y: variant.y,
                    every_face: true,
                })
                .collect();
            let painted = mimic::painted(&pieces, &faces, &resolved.models);
            if !painted.is_empty() {
                parts[index].retain(|part| pieces.iter().all(|piece| piece.model != part.model));
                parts[index].push(painted_part(painted_bracket_id(index)));
                resolved.meshes.insert(painted_bracket_id(index), painted);
            }
        }
    }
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
            Some((block.clone(), texture))
        })
        .chain(resolved.item_icons)
        .filter(|(_, texture)| atlas.uv.contains_key(texture))
        .collect();
    let (meshes, mesh_data) = pack_meshes(resolved.meshes, kept_meshes)?;
    Ok(SchematicView {
        size: structure.size,
        palette: structure
            .palette
            .into_iter()
            .zip(parts)
            .zip(swapped)
            .zip(rows)
            .zip(shifts)
            .zip(parts_only)
            .map(
                |(((((state, parts), swapped_textures), listed_as), shift), parts_only)| {
                    PaletteBlock {
                        parts,
                        parts_only,
                        shift,
                        listed_as,
                        swapped_textures: swapped_textures
                            .into_iter()
                            .filter(|(from, to)| {
                                atlas.uv.contains_key(from) && atlas.uv.contains_key(to)
                            })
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
                    }
                },
            )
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
        sub_levels,
        items,
        sub_level_items,
        names: resolved.names,
        icons,
        meshes,
        mesh_data,
    })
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

/// Lays every mesh's numbers end to end as little-endian floats, keeps them in the cache once, and answers each group's stretch with the key.
pub(super) fn pack_meshes(
    meshes: BTreeMap<String, Vec<obj::Group>>,
    kept: &Kept,
) -> Result<PackedMeshes, SchematicsError> {
    pack_meshes_within(meshes, kept, MAX_MESH_NUMBERS)
}

/// As `pack_meshes`, holding at most `limit` numbers: a group that would pass it is left out, with a warning, rather than given a stretch the window cannot read.
pub(super) fn pack_meshes_within(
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
