use std::{
    fs::{self, File},
    io::{Cursor, Write},
    path::{Path, PathBuf},
};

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
            (
                "assets/minecraft/blockstates/dirt.json",
                br#"{"variants":{"":{"model":"block/stone"}}}"#,
            ),
            (
                "assets/minecraft/models/item/stone.json",
                br#"{"parent":"block/stone"}"#,
            ),
            (
                "assets/minecraft/models/item/redstone.json",
                br#"{"parent":"item/generated","textures":{"layer0":"item/redstone"}}"#,
            ),
            ("assets/minecraft/textures/item/redstone.png", b"dust png"),
            (
                "assets/minecraft/lang/en_us.json",
                br#"{"item.minecraft.redstone":"Redstone Dust","block.minecraft.dirt":"Dirt"}"#,
            ),
        ],
    );
    let inner = jar_bytes(&[
        (
            "assets/simulated/blockstates/sail.json",
            br#"{"multipart":[{"apply":[{"model":"simulated:block/sail"}]},{"when":{"up":"true"},"apply":{"model":"simulated:block/sail_up"}}]}"#,
        ),
        ("assets/simulated/models/item/sail.json", b"{}"),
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
        Items::of(&index),
        &blocks,
        &BTreeSet::new(),
        &UsedStates::new(),
        &BTreeSet::new(),
        &BTreeSet::new(),
        &BTreeSet::new(),
    );
    assert_eq!(resolved.missing, ["create:shaft"]);
    assert_eq!(
        resolved.blockstates.keys().collect::<Vec<_>>(),
        ["minecraft:stone", "simulated:sail"]
    );
    assert!(resolved.item_icons.is_empty());
    let listed: BTreeSet<String> = [
        "minecraft:stone",
        "minecraft:dirt",
        "minecraft:redstone",
        "create:belt_connector",
    ]
    .iter()
    .map(|id| (*id).to_owned())
    .collect();
    let with_items = resolve(
        Items::of(&index),
        &blocks,
        &BTreeSet::new(),
        &UsedStates::new(),
        &BTreeSet::new(),
        &BTreeSet::new(),
        &listed,
    );
    assert_eq!(with_items.missing, ["create:shaft"]);
    assert_eq!(
        with_items.blockstates.keys().collect::<Vec<_>>(),
        ["minecraft:dirt", "minecraft:stone", "simulated:sail"]
    );
    assert_eq!(
        with_items.item_icons.iter().collect::<Vec<_>>(),
        [(
            &"minecraft:redstone".to_owned(),
            &"minecraft:item/redstone".to_owned()
        )]
    );
    assert_eq!(with_items.textures["minecraft:item/redstone"], b"dust png");
    assert_eq!(with_items.names["minecraft:redstone"], "Redstone Dust");
    assert_eq!(with_items.names["minecraft:dirt"], "Dirt");
    let mut items = Items::of(&index);
    assert!(items.has("minecraft:stone"));
    assert!(items.has("minecraft:redstone"));
    assert!(!items.has("minecraft:dirt"));
    assert!(!items.has("minecraft:water"));
    assert!(items.has("simulated:sail"));
    assert!(!items.has("simulated:red_sail"));
    assert!(items.has("create:shaft"));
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
        Items::of(&index),
        &blocks,
        &BTreeSet::new(),
        &used,
        &parts,
        &swapped_in,
        &BTreeSet::new(),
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
        Items::of(&index),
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
    let empty_key_first = json(r#"{"variants":{"axis=x":{"model":"a:x"},"":{"model":"a:any"}}}"#);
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

#[test]
fn the_jars_tell_which_blocks_fill_their_space_and_what_a_state_draws() {
    let dir = scratch("whole");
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
                br##"{"parent":"block/cube","textures":{"all":"block/stone"}}"##,
            ),
            (
                "assets/minecraft/models/block/cube.json",
                br##"{"elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{"down":{"texture":"#all"},"up":{"texture":"#all"},"north":{"texture":"#all"},"south":{"texture":"#all"},"west":{"texture":"#all"},"east":{"texture":"#all"}}}]}"##,
            ),
            (
                "assets/minecraft/blockstates/stone_slab.json",
                br#"{"variants":{"type=bottom":{"model":"block/slab"},"type=double":{"model":"block/stone"}}}"#,
            ),
            (
                "assets/minecraft/models/block/slab.json",
                br##"{"textures":{"all":"block/stone"},"elements":[{"from":[0,0,0],"to":[16,8,16],"faces":{"up":{"texture":"#all"}}}]}"##,
            ),
            (
                "assets/create/blockstates/metal_bracket.json",
                br#"{"variants":{"facing=up,type=shaft":{"model":"create:block/bracket/shaft/ground_metal"},"facing=north,type=shaft":{"model":"create:block/bracket/shaft/wall_metal","x":90,"y":270}}}"#,
            ),
        ],
    );
    let index = Index::of(stamps(&client, &dir.join("mods")));
    let mut jars = Items::of(&index);
    assert!(jars.is_whole_cube("minecraft:stone"));
    assert!(jars.is_whole_cube("minecraft:stone"));
    assert!(!jars.is_whole_cube("minecraft:stone_slab"));
    assert!(!jars.is_whole_cube("create:metal_bracket"));
    assert!(!jars.is_whole_cube("minecraft:unknown"));
    let properties = |facing: &str| -> BTreeMap<String, String> {
        [("facing", facing), ("type", "shaft")]
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    };
    assert_eq!(
        jars.variants("create:metal_bracket", &properties("north")),
        [Variant {
            model: "create:block/bracket/shaft/wall_metal".to_owned(),
            x: 90.0,
            y: 270.0
        }]
    );
    assert_eq!(
        jars.variants("create:metal_bracket", &properties("up")),
        [Variant {
            model: "create:block/bracket/shaft/ground_metal".to_owned(),
            x: 0.0,
            y: 0.0
        }]
    );
    assert!(jars
        .variants("create:metal_bracket", &properties("east"))
        .is_empty());
    assert!(jars
        .variants("create:unknown", &properties("up"))
        .is_empty());
    let _ = fs::remove_dir_all(&dir);
}
