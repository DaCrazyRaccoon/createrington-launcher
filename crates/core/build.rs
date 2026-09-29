use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=LAUNCHER_CHANNEL");

    let channel = env::var("LAUNCHER_CHANNEL").unwrap_or_default();
    let notes_file = match channel.as_str() {
        "staging" => Some("testers.json"),
        "production" => Some("players.json"),
        "" | "dev" => None,
        other => panic!("LAUNCHER_CHANNEL must be dev, staging or production, got {other:?}"),
    };

    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo"));
    let notes_dir = manifest_dir.join("../../release-notes");
    println!("cargo:rerun-if-changed={}", notes_dir.display());

    let notes = notes_file
        .and_then(|name| fs::read_to_string(notes_dir.join(name)).ok())
        .unwrap_or_else(|| "[]".to_string());

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is set by cargo"));
    fs::write(out_dir.join("release-notes.json"), notes)
        .expect("the build output directory is writable");
}
