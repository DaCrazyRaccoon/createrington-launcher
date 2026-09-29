fn main() {
    println!("cargo:rerun-if-env-changed=LAUNCHER_API_BASE_URL");
    println!("cargo:rerun-if-env-changed=MSA_CLIENT_ID");
    tauri_build::build()
}
