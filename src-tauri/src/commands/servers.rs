use launcher_install::Instances;
use launcher_servers::{ServerRow, ServerStatus, Servers, ServersFailure};
use tauri::State;

#[tauri::command]
pub(crate) async fn servers_list(
    instances: State<'_, Instances>,
    servers: State<'_, Servers>,
) -> Result<Vec<ServerRow>, ServersFailure> {
    let listed = instances.list().await?;
    Ok(servers.list(&listed).await?)
}

#[tauri::command]
pub(crate) async fn server_check(
    key: String,
    servers: State<'_, Servers>,
) -> Result<ServerStatus, ServersFailure> {
    Ok(servers.check(&key).await?)
}

#[tauri::command]
pub(crate) async fn server_star(
    key: String,
    on: bool,
    servers: State<'_, Servers>,
) -> Result<(), ServersFailure> {
    Ok(servers.star(&key, on).await?)
}
