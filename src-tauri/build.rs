use std::{env, fs};

use launcher_core::config;

const CONFIG_FILE: &str = "tauri.conf.json";
const CONFIG_OVERLAY: &str = "TAURI_CONFIG";

fn main() {
    println!("cargo:rerun-if-env-changed=LAUNCHER_API_BASE_URL");
    println!("cargo:rerun-if-env-changed=MSA_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=DISCORD_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=LAUNCHER_UPDATER_PUBLIC_KEY");
    println!("cargo:rerun-if-env-changed=LAUNCHER_CHANNEL");
    println!("cargo:rerun-if-env-changed={CONFIG_OVERLAY}");
    println!("cargo:rerun-if-changed={CONFIG_FILE}");
    // The translate window: its command and its code exist in no production build.
    println!("cargo:rustc-check-cfg=cfg(translate)");
    if config::channel() != config::Channel::Production {
        println!("cargo:rustc-cfg=translate");
    }
    check_identifier();
    tauri_build::build()
}

#[expect(
    clippy::panic,
    reason = "a build script stops the build by panicking, with the message cargo shows"
)]
fn check_identifier() {
    let channel = config::channel();
    let wanted = channel.identifier();
    let built = env::var(CONFIG_OVERLAY)
        .ok()
        .and_then(|overlay| identifier_in(&overlay))
        .or_else(|| identifier_in(&fs::read_to_string(CONFIG_FILE).ok()?));
    if built.as_deref() != Some(wanted) {
        panic!(
            "a build for the {channel:?} channel keeps its files in {wanted}, but this one is configured as {}: build with `--config src-tauri/tauri.<channel>.conf.json`, and without it for a dev build",
            built.as_deref().unwrap_or("nothing")
        );
    }
}

fn identifier_in(config: &str) -> Option<String> {
    let config: serde_json::Value = serde_json::from_str(config).ok()?;
    Some(config.get("identifier")?.as_str()?.to_owned())
}
