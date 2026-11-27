use launcher_core::config::Channel;
use launcher_install::Instances;
use launcher_testing::{instance_in, remove, remove_nothing, Scratch};

use super::*;
use crate::{
    assets::tests::jar,
    atlas::tests::png,
    structure::tests::{
        code_drawn_structure_nbt, moving_structure_nbt, structure_nbt, strut_structure_nbt,
    },
    view::{drawn_as_items, pack_meshes, view_within, Entry},
};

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
            ("assets/minecraft/models/item/stone.json", b"{}"),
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
            ("assets/create/models/item/shaft.json", b"{}"),
            (
                "META-INF/neoforge.mods.toml",
                b"modLoader=\"javafml\"\n[[mods]]\nmodId=\"create\"\ndisplayName=\"Create\"\n",
            ),
        ],
    );
}

fn add_code_drawn_mods(instance: &Instance) {
    let mods = instance.folder().join(MODS_DIR);
    fs::create_dir_all(&mods).unwrap();
    let grey = png(16, 16, [90, 90, 90, 255]);
    let red = png(16, 16, [200, 40, 40, 255]);
    jar(
        &mods.join("create-1.21.1-6.0.10.jar"),
        &[
            (
                "assets/create/models/block/belt/start.json",
                br#"{"textures":{"0":"create:block/belt"},"elements":[{"from":[1,3,0],"to":[15,13,16],"faces":{}}]}"#,
            ),
            (
                "assets/create/blockstates/metal_bracket.json",
                br#"{"variants":{"type=shaft":{"model":"create:block/bracket/shaft/metal","x":90,"y":90},"type=pipe":{"model":"create:block/bracket/pipe/metal"}}}"#,
            ),
            ("assets/create/models/item/shaft.json", b"{}"),
            ("assets/create/textures/block/belt.png", &grey),
            ("assets/create/textures/block/belt/red_scroll.png", &red),
        ],
    );
    let box_with_every_face = |from: &str, to: &str, texture: &str| {
        let faces = ["down", "up", "north", "south", "west", "east"]
            .map(|side| format!(r##""{side}":{{"uv":[0,0,8,4],"texture":"#0"}}"##))
            .join(",");
        format!(
            r#"{{"textures":{{"0":"{texture}"}},"elements":[{{"from":{from},"to":{to},"faces":{{{faces}}}}}]}}"#
        )
    };
    let segment = box_with_every_face(
        "[6,4,0]",
        "[10,12,16]",
        "createmoregirder:block/andesite_truss",
    );
    let beam = box_with_every_face(
        "[0,4,6]",
        "[16,12,10]",
        "createmoregirder:block/copycat_beam/block",
    );
    jar(
        &mods.join("createmoregirder-1.0.0.jar"),
        &[
            (
                "assets/createmoregirder/blockstates/copycat_beam.json",
                br#"{"multipart":[{"apply":{"model":"createmoregirder:block/copycat_beam/block_x","y":90},"when":{"z":"true"}}]}"#,
            ),
            (
                "assets/createmoregirder/models/block/copycat_beam/block_x.json",
                beam.as_bytes(),
            ),
            (
                "assets/createmoregirder/models/block/andesite_truss_strut/strut.json",
                segment.as_bytes(),
            ),
            (
                "assets/createmoregirder/textures/block/andesite_truss.png",
                &grey,
            ),
            (
                "assets/createmoregirder/models/item/andesite_truss.json",
                b"{}",
            ),
        ],
    );
}

#[tokio::test]
async fn lists_the_schematics_with_their_size_and_reads_a_file_again_once_it_changed() {
    let dir = Scratch::new("list");
    let instance = instance_in(&dir).await;
    let schematics = Schematics::new(shared(&dir), dir.join("cache"), remove);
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
}

#[test]
fn meshes_are_laid_end_to_end_as_little_endian_floats_and_kept_once() {
    let dir = Scratch::new("meshes");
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
    let (placed, key) = pack_meshes(meshes, &kept, 45).unwrap();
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
        pack_meshes(BTreeMap::new(), &kept, 45).unwrap(),
        (BTreeMap::new(), None)
    );
}

#[test]
fn a_mesh_past_the_limit_is_left_out_and_the_rest_keep_their_places() {
    let dir = Scratch::new("meshes-limit");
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
    let (placed, key) = pack_meshes(meshes, &kept, 20).unwrap();
    assert_eq!(placed["a:frame"].len(), 1);
    assert_eq!(placed["a:frame"][0].start, 0);
    assert!(placed["b:wheel"].is_empty());
    let bytes = kept.read(Key::parse(&key.unwrap()).unwrap()).unwrap();
    assert_eq!(bytes.len(), 15 * 4);
}

#[tokio::test]
async fn the_view_carries_the_blocks_and_how_they_look_from_the_jars() {
    let dir = Scratch::new("view");
    let instance = instance_in(&dir).await;
    add_create(&instance);
    let schematics = Schematics::new(shared(&dir), dir.join("cache"), remove);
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
    let items: Vec<(&str, u32)> = view
        .items
        .iter()
        .map(|item| (item.id.as_str(), item.count))
        .collect();
    assert_eq!(items, [("create:shaft", 1), ("minecraft:stone", 1)]);
    let rows: Vec<Option<&str>> = view
        .palette
        .iter()
        .map(|block| block.listed_as.as_deref())
        .collect();
    assert_eq!(rows, [None, Some("create:shaft"), Some("minecraft:stone")]);
    assert!(schematics.is_shown(&instance, Some("1.21.1")).await);

    let refused = schematics
        .view(&instance, "ship.nbt", "1.20.1", Swaps::new())
        .await
        .unwrap_err();
    assert_eq!(refused.kind(), SchematicsFailureKind::NotInstalled);
}

#[tokio::test]
async fn the_view_gives_every_block_drawn_from_its_data_its_own_parts_meshes_and_textures() {
    let dir = Scratch::new("code-drawn");
    let instance = instance_in(&dir).await;
    add_code_drawn_mods(&instance);
    let schematics = Schematics::new(shared(&dir), dir.join("cache"), remove);
    let folder = Schematics::folder(&instance);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("works.nbt"), code_drawn_structure_nbt()).unwrap();

    let view = schematics
        .view(&instance, "works.nbt", "1.21.1", Swaps::new())
        .await
        .unwrap();
    assert_eq!(
        view.blocks.as_chunks::<4>().0,
        [
            [0, 0, 0, 4],
            [1, 0, 0, 13],
            [1, 1, 0, 7],
            [4, 1, 0, 8],
            [0, 0, 2, 9],
            [2, 0, 2, 10],
            [4, 0, 2, 11],
            [0, 1, 2, 12]
        ]
    );
    let models = |entry: usize| -> Vec<&str> {
        view.palette[entry]
            .parts
            .iter()
            .map(|part| part.model.as_str())
            .collect()
    };
    let moved_by = |entry: usize, part: usize| &view.palette[entry].parts[part].transform[12..15];
    let drawn_only_by_parts: Vec<usize> = (0..view.palette.len())
        .filter(|entry| view.palette[*entry].parts_only)
        .collect();
    let shifted: Vec<usize> = (0..view.palette.len())
        .filter(|entry| view.palette[*entry].shift.is_some())
        .collect();
    let with_swapped_textures: Vec<usize> = (0..view.palette.len())
        .filter(|entry| !view.palette[*entry].swapped_textures.is_empty())
        .collect();

    assert_eq!(models(7), ["launcher:strut_beams/7"]);
    assert_eq!(view.palette[7].shift, Some([-0.0, -0.0625, -0.0]));
    assert_eq!(moved_by(7, 0), [0.0, 0.0625, 0.0]);
    assert_eq!(models(8), ["launcher:strut_beams/8"]);
    assert_eq!(moved_by(8, 0), [0.0, 0.0, 0.0]);
    assert_eq!(shifted, [7]);

    let bogey = [
        "create:block/shaft",
        "create:block/shaft",
        "create:block/track/bogey/bogey_frame",
        "create:block/track/bogey/bogey_wheel",
        "create:block/track/bogey/bogey_wheel",
    ];
    assert_eq!(models(9), bogey);
    assert_eq!(moved_by(9, 3), [0.5, -0.2578125, 1.5]);

    assert_eq!(
        models(10),
        [
            "create:block/belt/start_bottom",
            "create:block/belt/start",
            "create:block/belt_pulley",
            "create:block/belt_cover/andesite_belt_cover_z"
        ]
    );
    assert_eq!(
        view.palette[10].swapped_textures.iter().collect::<Vec<_>>(),
        [(
            &"create:block/belt".to_owned(),
            &"create:block/belt/red_scroll".to_owned()
        )],
        "only the pairs whose two textures the jars have"
    );
    assert_eq!(with_swapped_textures, [10]);

    assert_eq!(models(11), ["launcher:painted/11"]);
    assert_eq!(drawn_only_by_parts, [11]);
    assert_eq!(
        view.palette[11].materials["material"].name,
        "minecraft:stone"
    );

    assert_eq!(models(12), ["create:block/bracket/shaft/metal"]);
    assert_eq!(
        models(13),
        ["createmoregirder:block/andesite_truss/bracket_west"]
    );
    assert_eq!(models(0), bogey, "the bogey block's own style");
    for entry in 2..=6 {
        assert!(models(entry).is_empty(), "{entry}");
    }

    let meshes: Vec<(&str, Vec<&str>)> = view
        .meshes
        .iter()
        .map(|(id, groups)| {
            let textures = groups.iter().map(|group| group.texture.as_str()).collect();
            (id.as_str(), textures)
        })
        .collect();
    assert_eq!(
        meshes,
        [
            ("launcher:painted/11", vec!["minecraft:block/stone"]),
            (
                "launcher:strut_beams/7",
                vec!["createmoregirder:block/andesite_truss"]
            ),
            (
                "launcher:strut_beams/8",
                vec!["createmoregirder:block/andesite_truss"]
            ),
        ]
    );
    let numbers: u32 = view
        .meshes
        .values()
        .flatten()
        .map(|group| group.count)
        .sum();
    let data = schematics
        .mesh_data(view.mesh_data.as_deref().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(data.len(), numbers as usize * 4);
    assert!(view
        .models
        .contains_key("createmoregirder:block/andesite_truss_strut/strut"));
    assert_eq!(
        view.textures.keys().collect::<Vec<_>>(),
        [
            "create:block/belt",
            "create:block/belt/red_scroll",
            "createmoregirder:block/andesite_truss",
            "minecraft:block/stone"
        ]
    );

    let rows: Vec<Option<&str>> = view
        .palette
        .iter()
        .map(|block| block.listed_as.as_deref())
        .collect();
    assert_eq!(
        rows[7..],
        [
            Some("createmoregirder:andesite_truss_strut"),
            Some("createmoregirder:andesite_truss_strut"),
            Some("create:railway_casing"),
            Some("create:belt_connector"),
            Some("createmoregirder:copycat_beam"),
            Some("create:shaft"),
            Some("createmoregirder:andesite_truss")
        ]
    );
    let items: Vec<(&str, u32)> = view
        .items
        .iter()
        .map(|item| (item.id.as_str(), item.count))
        .collect();
    assert_eq!(
        items,
        [
            ("create:belt_connector", 1),
            ("create:metal_bracket", 1),
            ("create:railway_casing", 1),
            ("create:shaft", 2),
            ("createmoregirder:andesite_truss", 1),
            ("createmoregirder:andesite_truss_strut", 3),
            ("createmoregirder:copycat_beam", 1),
            ("minecraft:stone", 2)
        ]
    );
}

fn add_bits_n_bobs(instance: &Instance) {
    let mods = instance.folder().join(MODS_DIR);
    fs::create_dir_all(&mods).unwrap();
    let grey = png(16, 16, [90, 90, 90, 255]);
    jar(
        &mods.join("bits_n_bobs-2.3.5.jar"),
        &[
            (
                "assets/bits_n_bobs/models/block/girder_strut/girder.json",
                br##"{"textures":{"0":"bits_n_bobs:block/girder"},"elements":[{"from":[6,4,0],"to":[10,12,16],"faces":{"down":{"texture":"#0"},"up":{"texture":"#0"},"north":{"texture":"#0"},"south":{"texture":"#0"},"west":{"texture":"#0"},"east":{"texture":"#0"}}}]}"##,
            ),
            ("assets/bits_n_bobs/textures/block/girder.png", &grey),
            (
                "assets/bits_n_bobs/textures/block/industrial_iron_block.png",
                &grey,
            ),
        ],
    );
}

#[tokio::test]
async fn a_strut_draws_no_beam_toward_a_place_farther_than_a_strut_reaches() {
    let dir = Scratch::new("far-strut");
    let instance = instance_in(&dir).await;
    add_bits_n_bobs(&instance);
    let schematics = Schematics::new(shared(&dir), dir.join("cache"), remove);
    let folder = Schematics::folder(&instance);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("far.nbt"),
        strut_structure_nbt(&[[i32::MAX, 0, 0], [0, i32::MIN, 0], [0, 0, 31]]),
    )
    .unwrap();
    fs::write(
        folder.join("near.nbt"),
        strut_structure_nbt(&[[i32::MAX, 0, 0], [0, 4, 0]]),
    )
    .unwrap();

    let far = schematics
        .view(&instance, "far.nbt", "1.21.1", Swaps::new())
        .await
        .unwrap();
    assert_eq!(far.blocks, [0, 0, 0, 1]);
    assert!(far.palette[1].parts.is_empty());
    assert!(far.meshes.is_empty());
    assert_eq!(far.mesh_data, None);

    let near = schematics
        .view(&instance, "near.nbt", "1.21.1", Swaps::new())
        .await
        .unwrap();
    assert_eq!(near.palette[1].parts[0].model, "launcher:strut_beams/1");
    let numbers: u32 = near.meshes["launcher:strut_beams/1"]
        .iter()
        .map(|group| group.count)
        .sum();
    assert!(numbers > 0);
    let data = schematics
        .mesh_data(near.mesh_data.as_deref().unwrap())
        .await
        .unwrap()
        .unwrap();
    let highest = data
        .as_chunks::<4>()
        .0
        .as_chunks::<5>()
        .0
        .iter()
        .map(|corner| f32::from_le_bytes(corner[1]))
        .fold(f32::NEG_INFINITY, f32::max);
    assert!((highest - 2.5).abs() < 1e-3, "{highest}");
}

#[tokio::test]
async fn the_view_builds_no_further_mesh_once_its_meshes_have_taken_their_room() {
    let dir = Scratch::new("mesh-room");
    let instance = instance_in(&dir).await;
    add_code_drawn_mods(&instance);
    let schematics = Schematics::new(shared(&dir), dir.join("cache"), remove);
    let folder = Schematics::folder(&instance);
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("works.nbt");
    fs::write(&path, code_drawn_structure_nbt()).unwrap();
    let index = schematics.index(&instance, "1.21.1").await.unwrap();

    let view = view_within(
        &path,
        &index,
        &schematics.atlases,
        &schematics.meshes,
        &Swaps::new(),
        100,
    )
    .unwrap();
    assert_eq!(
        view.meshes.keys().collect::<Vec<_>>(),
        ["launcher:strut_beams/7", "launcher:strut_beams/8"],
        "the first strut's beam takes the room, so the copycat after it is not painted"
    );
    assert!(view.meshes["launcher:strut_beams/8"].is_empty());
    assert!(!view.palette[11].parts_only);
    assert!(view.palette[11]
        .parts
        .iter()
        .all(|part| part.model != "launcher:painted/11"));
    assert_eq!(view.blocks.len(), 8 * 4);
}

#[tokio::test]
async fn the_view_carries_the_sub_levels_and_counts_them_apart() {
    let dir = Scratch::new("moving");
    let instance = instance_in(&dir).await;
    add_create(&instance);
    let schematics = Schematics::new(shared(&dir), dir.join("cache"), remove);
    let folder = Schematics::folder(&instance);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("ship.nbt"), moving_structure_nbt()).unwrap();

    let listed = schematics.list(&instance).await.unwrap();
    assert_eq!(listed[0].size, Some([2, 2, 1]));
    assert_eq!(listed[0].blocks, Some(4));

    let counts = |items: &[ItemCount]| -> Vec<(String, u32)> {
        items
            .iter()
            .map(|item| (item.id.clone(), item.count))
            .collect()
    };
    let shaft = |count| ("create:shaft".to_owned(), count);
    let stone = |count| ("minecraft:stone".to_owned(), count);
    let view = schematics
        .view(&instance, "ship.nbt", "1.21.1", Swaps::new())
        .await
        .unwrap();
    assert_eq!(view.blocks, vec![0, 0, 0, 1, 1, 0, 0, 2]);
    assert_eq!(view.sub_levels.len(), 1);
    assert_eq!(view.sub_levels[0].size, [1, 3, 1]);
    assert_eq!(view.sub_levels[0].blocks, vec![0, 0, 0, 3, 0, 1, 0, 5]);
    assert_eq!(view.sub_levels[0].position, [0.5, 2.0, 0.25]);
    assert_eq!(view.palette[5].name, "create:shaft");
    assert_eq!(view.palette[5].properties["axis"], "x");
    assert_eq!(counts(&view.items), [shaft(1), stone(1)]);
    assert_eq!(counts(&view.sub_level_items), [shaft(1), stone(1)]);
    let rows: Vec<Option<&str>> = view
        .palette
        .iter()
        .map(|block| block.listed_as.as_deref())
        .collect();
    assert_eq!(
        rows,
        [
            None,
            Some("create:shaft"),
            Some("minecraft:stone"),
            Some("minecraft:stone"),
            None,
            Some("create:shaft")
        ]
    );
    let json = serde_json::to_value(&view).unwrap();
    assert_eq!(json["subLevels"][0]["position"][1], 2.0);
    assert_eq!(json["subLevelItems"][0]["id"], "create:shaft");

    let swaps: Swaps = [("create:shaft".to_owned(), "minecraft:stone".to_owned())].into();
    let swapped = schematics
        .view(&instance, "ship.nbt", "1.21.1", swaps.clone())
        .await
        .unwrap();
    assert_eq!(counts(&swapped.items), [stone(2)]);
    assert_eq!(counts(&swapped.sub_level_items), [stone(2)]);
    assert_eq!(swapped.palette[5].name, "minecraft:stone");

    schematics
        .save(&instance, "ship.nbt", swaps, SaveAs::Overwrite)
        .await
        .unwrap();
    let saved = structure::read(&read_structure_bytes(&folder.join("ship.nbt")).unwrap()).unwrap();
    assert_eq!(saved.palette[5].name, "minecraft:stone");
    assert_eq!(saved.sub_levels.len(), 1);
    assert_eq!(saved.sub_levels[0].position, [0.5, 2.0, 0.25]);
}

#[tokio::test]
async fn swapped_blocks_are_drawn_and_saved_over_the_file_or_as_a_new_one() {
    let dir = Scratch::new("swap");
    let instance = instance_in(&dir).await;
    add_create(&instance);
    let schematics = Schematics::new(shared(&dir), dir.join("cache"), remove);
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
    assert_eq!(view.items.len(), 1);
    assert_eq!(view.items[0].id, "minecraft:stone");
    assert_eq!(view.items[0].count, 2);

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
    let read_back =
        |name: &str| structure::read(&read_structure_bytes(&folder.join(name)).unwrap()).unwrap();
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
        ("COM0", SchematicsFailureKind::Name),
        ("lpt0", SchematicsFailureKind::Name),
        ("com¹", SchematicsFailureKind::Name),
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
        block_entities: [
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
    let entry = |parts: Vec<Part>| {
        let mut entry = Entry::default();
        entry.parts = parts;
        entry
    };
    let entries = [
        entry(Vec::new()),
        entry(Vec::new()),
        entry(Vec::new()),
        entry(vec![head]),
        entry(Vec::new()),
    ];
    assert_eq!(
        drawn_as_items(&structure, &entries)
            .iter()
            .collect::<Vec<_>>(),
        ["create:millstone"]
    );
}

#[tokio::test]
async fn the_section_shows_with_create_or_with_a_schematic_in_the_folder() {
    let dir = Scratch::new("shown");
    let instance = instance_in(&dir).await;
    let schematics = Schematics::new(shared(&dir), dir.join("cache"), remove);
    assert!(!schematics.is_shown(&instance, Some("1.21.1")).await);
    assert!(!schematics.is_shown(&instance, None).await);
    let folder = Schematics::folder(&instance);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("ship.nbt"), structure_nbt()).unwrap();
    assert!(schematics.is_shown(&instance, None).await);
    fs::remove_file(folder.join("ship.nbt")).unwrap();
    add_create(&instance);
    assert!(!schematics.is_shown(&instance, None).await);
    assert!(schematics.is_shown(&instance, Some("1.21.1")).await);
}

#[tokio::test]
async fn an_import_copies_schematics_under_free_names_and_refuses_other_files() {
    let dir = Scratch::new("import");
    let instance = instance_in(&dir).await;
    let schematics = Schematics::new(shared(&dir), dir.join("cache"), remove);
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
}

#[test]
fn a_copy_that_fails_leaves_no_file_under_the_name_it_took() {
    let dir = Scratch::new("import-cut-off");
    let folder = dir.join("schematics");
    fs::create_dir_all(&folder).unwrap();
    let unreadable = dir.join("folder.nbt");
    fs::create_dir_all(&unreadable).unwrap();

    let failed = copy_new(&folder, "ship", &unreadable);
    assert!(
        matches!(failed, Err(SchematicsError::Import(_))),
        "{failed:?}"
    );
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);

    fs::write(dir.join("ship.nbt"), structure_nbt()).unwrap();
    let copied = copy_new(&folder, "ship", &dir.join("ship.nbt")).unwrap();
    assert_eq!(copied, "ship.nbt");
    assert_eq!(fs::read(folder.join(&copied)).unwrap(), structure_nbt());
}

#[tokio::test]
async fn names_from_the_window_never_leave_the_folder_and_a_delete_removes_the_file() {
    let dir = Scratch::new("names");
    let instance = instance_in(&dir).await;
    let schematics = Schematics::new(shared(&dir), dir.join("cache"), remove);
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
    let refusing = Schematics::new(shared(&dir), dir.join("cache"), remove_nothing);
    assert_eq!(
        refusing
            .delete(&instance, "ship.nbt")
            .await
            .unwrap_err()
            .kind(),
        SchematicsFailureKind::Delete
    );
    assert!(folder.join("ship.nbt").is_file());
    schematics.delete(&instance, "ship.nbt").await.unwrap();
    assert!(!folder.join("ship.nbt").exists());
    assert!(instance.folder().join("outside.nbt").exists());
}

#[tokio::test]
#[ignore = "reads a real instance: set LAUNCHER_LIVE_INSTANCE, LAUNCHER_LIVE_SHARED and LAUNCHER_LIVE_VERSION, and LAUNCHER_LIVE_CHANNEL to the channel of its data folder when that is not dev, or the list makes an empty dev instance there; with LAUNCHER_LIVE_DUMP set to a folder, every view is written there with its atlas and its mesh data"]
async fn live_view_of_every_schematic_of_a_real_instance() {
    let instance_folder = PathBuf::from(std::env::var("LAUNCHER_LIVE_INSTANCE").unwrap());
    let shared = PathBuf::from(std::env::var("LAUNCHER_LIVE_SHARED").unwrap());
    let version = std::env::var("LAUNCHER_LIVE_VERSION").unwrap();
    let channel = match std::env::var("LAUNCHER_LIVE_CHANNEL").as_deref() {
        Ok("staging") => Channel::Staging,
        Ok("production") => Channel::Production,
        _ => Channel::Dev,
    };
    let root = instance_folder.parent().unwrap().parent().unwrap();
    let instance = Instances::new(root, channel)
        .list()
        .await
        .unwrap()
        .into_iter()
        .find(|instance| instance.folder() == instance_folder)
        .unwrap();
    let schematics = Schematics::new(
        shared,
        std::env::temp_dir().join("launcher-live-cache"),
        remove,
    );
    let dump = std::env::var_os("LAUNCHER_LIVE_DUMP").map(PathBuf::from);
    let started = std::time::Instant::now();
    assert!(schematics.is_shown(&instance, Some(&version)).await);
    println!("index and shown in {:?}", started.elapsed());
    for schematic in schematics.list(&instance).await.unwrap() {
        let started = std::time::Instant::now();
        let view = schematics
            .view(&instance, &schematic.file, &version, Swaps::new())
            .await
            .unwrap();
        if let Some(dump) = &dump {
            let folder = dump.join(&schematic.name);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("view.json"), serde_json::to_vec(&view).unwrap()).unwrap();
            let atlas = schematics.atlas(&view.atlas).await.unwrap().unwrap();
            fs::write(folder.join("atlas.png"), atlas).unwrap();
            if let Some(key) = &view.mesh_data {
                let numbers = schematics.mesh_data(key).await.unwrap().unwrap();
                fs::write(folder.join("mesh.bin"), numbers).unwrap();
            }
        }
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
        for part in &view.sub_levels {
            println!(
                "  moving part {:?} of {} blocks at {:?} turned {:?}",
                part.size,
                part.blocks.len() / 4,
                part.position,
                part.orientation
            );
        }
        println!(
            "  moving parts take {} items of {} kinds: {}",
            view.sub_level_items
                .iter()
                .map(|item| item.count)
                .sum::<u32>(),
            view.sub_level_items.len(),
            view.sub_level_items
                .iter()
                .map(|item| format!("{} {}", item.count, item.id))
                .collect::<Vec<_>>()
                .join(", ")
        );
        println!(
            "  {} items of {} kinds: {}",
            view.items.iter().map(|item| item.count).sum::<u32>(),
            view.items.len(),
            view.items
                .iter()
                .map(|item| format!("{} {}", item.count, item.id))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
}
