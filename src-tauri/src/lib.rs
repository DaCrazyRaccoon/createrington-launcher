use launcher_core::config::{self, LauncherInfo};

#[tauri::command]
fn launcher_info() -> LauncherInfo {
    config::launcher_info()
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![launcher_info])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
