use std::path::PathBuf;

use launcher_auth::{Auth, Profile, SkinVariant};
use launcher_game::Game;
use launcher_skins::{
    OfferedSkins, PlayerSkin, SavedSkin, SkinSource, Skins, SkinsError, SkinsFailure,
};
use tauri::State;

#[tauri::command]
pub(crate) async fn skins_saved(skins: State<'_, Skins>) -> Result<Vec<SavedSkin>, SkinsFailure> {
    Ok(skins.saved().await?)
}

#[tauri::command]
pub(crate) async fn skins_offered(skins: State<'_, Skins>) -> Result<OfferedSkins, SkinsFailure> {
    Ok(skins.offered().await)
}

#[tauri::command]
pub(crate) async fn skin_of_player(
    name: String,
    skins: State<'_, Skins>,
) -> Result<PlayerSkin, SkinsFailure> {
    Ok(skins.of_player(&name).await?)
}

#[tauri::command]
pub(crate) async fn skin_add(
    path: PathBuf,
    skins: State<'_, Skins>,
) -> Result<SavedSkin, SkinsFailure> {
    Ok(skins.add_file(path).await?)
}

#[tauri::command]
pub(crate) async fn skin_keep(
    name: String,
    variant: SkinVariant,
    image: String,
    replaces: Option<String>,
    skins: State<'_, Skins>,
) -> Result<SavedSkin, SkinsFailure> {
    Ok(skins.keep_painted(name, variant, &image, replaces).await?)
}

#[tauri::command]
pub(crate) async fn skin_export(
    path: PathBuf,
    image: String,
    skins: State<'_, Skins>,
) -> Result<(), SkinsFailure> {
    Ok(skins.export(path, &image).await?)
}

#[tauri::command]
pub(crate) async fn skin_rename(
    id: String,
    name: String,
    skins: State<'_, Skins>,
) -> Result<SavedSkin, SkinsFailure> {
    Ok(skins.rename(id, name).await?)
}

#[tauri::command]
pub(crate) async fn skin_remove(id: String, skins: State<'_, Skins>) -> Result<(), SkinsFailure> {
    Ok(skins.remove(id).await?)
}

#[tauri::command]
pub(crate) async fn skin_wear(
    source: SkinSource,
    variant: SkinVariant,
    skins: State<'_, Skins>,
    auth: State<'_, Auth>,
    game: State<'_, Game>,
) -> Result<Profile, SkinsFailure> {
    if game.is_any_running() {
        return Err(SkinsError::GameRunning.into());
    }
    Ok(skins.wear(auth.inner(), source, variant).await?)
}
