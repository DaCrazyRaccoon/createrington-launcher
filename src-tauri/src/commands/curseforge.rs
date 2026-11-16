use std::sync::Arc;

use launcher_auth::{Auth, Membership};
use launcher_content::{CurseforgeAccess, CurseforgeKey, KeyFailure, KeyStatus};
use tauri::State;

#[tauri::command]
pub(crate) async fn curseforge_key_status(
    key: State<'_, Arc<CurseforgeKey>>,
) -> Result<KeyStatus, KeyFailure> {
    Ok(key.status().await)
}

#[tauri::command]
pub(crate) async fn curseforge_access(
    auth: State<'_, Auth>,
    key: State<'_, Arc<CurseforgeKey>>,
) -> Result<CurseforgeAccess, KeyFailure> {
    let member = auth.membership().await.is_some_and(Membership::is_member);
    Ok(CurseforgeAccess::of(member, key.status().await))
}

#[tauri::command]
pub(crate) async fn curseforge_key_set(
    key: String,
    holder: State<'_, Arc<CurseforgeKey>>,
) -> Result<KeyStatus, KeyFailure> {
    Ok(holder.set(&key).await?)
}

#[tauri::command]
pub(crate) async fn curseforge_key_clear(
    holder: State<'_, Arc<CurseforgeKey>>,
) -> Result<KeyStatus, KeyFailure> {
    Ok(holder.clear().await?)
}
