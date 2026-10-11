fn main() {
    println!("cargo:rerun-if-env-changed=LAUNCHER_API_BASE_URL");
    println!("cargo:rerun-if-env-changed=MSA_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=DISCORD_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=LAUNCHER_UPDATER_PUBLIC_KEY");
    tauri_build::build()
}
