use launcher_game::LauncherValues;
use launcher_install::{InstallFailure, Instance, InstanceId, Instances};
use launcher_presence::{Activity, Detail, Modpack, Page, Presence, Setting};
use tauri::State;

pub(crate) fn presence_setting(values: &LauncherValues) -> Setting {
    Setting {
        on: values.preferences.discord_presence,
        detail: Detail {
            modpack: values.preferences.discord_shows_modpack,
            server: values.preferences.discord_shows_server,
        },
    }
}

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
pub(crate) async fn presence_page(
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
pub(crate) fn presence_leave(presence: State<'_, Presence>) {
    presence.leave();
}
