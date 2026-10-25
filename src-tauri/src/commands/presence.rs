use launcher_game::{Game, GameFailure};
use launcher_install::{InstallFailure, Instance, InstanceId, Instances};
use launcher_presence::{Activity, Modpack, Page, Presence};
use tauri::State;

pub(super) fn shown_modpack(instance: &Instance) -> Modpack {
    Modpack {
        name: instance.name.clone(),
        icon_url: instance
            .project
            .as_ref()
            .and_then(|project| project.icon_url.clone()),
    }
}

#[tauri::command]
pub async fn presence_page(
    instance: Option<InstanceId>,
    page: Page,
    instances: State<'_, Instances>,
    presence: State<'_, Presence>,
) -> Result<(), InstallFailure> {
    let activity = match instance {
        Some(id) => Activity::browsing(&shown_modpack(&instances.find(&id).await?), page),
        None => Activity::browsing_launcher(page),
    };
    presence.browse(activity);
    Ok(())
}

#[tauri::command]
pub fn presence_leave(presence: State<'_, Presence>) {
    presence.leave();
}

#[tauri::command]
pub async fn discord_presence_get(game: State<'_, Game>) -> Result<bool, GameFailure> {
    Ok(game.discord_presence().await)
}

#[tauri::command]
pub async fn discord_presence_set(
    on: bool,
    game: State<'_, Game>,
    presence: State<'_, Presence>,
) -> Result<bool, GameFailure> {
    Ok(presence.switch_with(game.set_discord_presence(on)).await?)
}
