use std::path::PathBuf;

use launcher_game::{Game, GameFailure, GarbageCollector, JvmContext, JvmSettings};
use launcher_install::{Installers, Instance, InstanceId, Instances, LaunchProfile};
use tauri::State;

use super::usable_instance;

struct Context {
    profile: Option<LaunchProfile>,
    others: Vec<Instance>,
}

impl Context {
    async fn of(instance: &Instance, instances: &Instances, installers: &Installers) -> Self {
        let profile = installers.of(instance).profile().await.ok();
        let others = instances.list().await.unwrap_or_default();
        Self { profile, others }
    }

    fn as_ref(&self) -> JvmContext<'_> {
        JvmContext {
            profile: self.profile.as_ref(),
            others: &self.others,
        }
    }
}

#[tauri::command]
pub async fn jvm_get(
    instance: InstanceId,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<JvmSettings, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    let context = Context::of(&instance, &instances, &installers).await;
    Ok(game.jvm(&instance, context.as_ref()).await)
}

#[tauri::command]
pub async fn jvm_set_java(
    instance: InstanceId,
    path: Option<PathBuf>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<JvmSettings, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    let context = Context::of(&instance, &instances, &installers).await;
    Ok(game.set_java(&instance, context.as_ref(), path).await?)
}

#[tauri::command]
pub async fn jvm_set_collector(
    instance: InstanceId,
    collector: GarbageCollector,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<JvmSettings, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    let context = Context::of(&instance, &instances, &installers).await;
    Ok(game
        .set_collector(&instance, context.as_ref(), collector)
        .await?)
}

#[tauri::command]
pub async fn jvm_set_flags(
    instance: InstanceId,
    flags: String,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<JvmSettings, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    let context = Context::of(&instance, &instances, &installers).await;
    Ok(game
        .set_extra_flags(&instance, context.as_ref(), flags)
        .await?)
}

#[tauri::command]
pub async fn jvm_set_flags_on(
    instance: InstanceId,
    on: bool,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<JvmSettings, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    let context = Context::of(&instance, &instances, &installers).await;
    Ok(game
        .set_extra_flags_on(&instance, context.as_ref(), on)
        .await?)
}

#[tauri::command]
pub async fn jvm_set_environment(
    instance: InstanceId,
    environment: String,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<JvmSettings, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    let context = Context::of(&instance, &instances, &installers).await;
    Ok(game
        .set_environment(&instance, context.as_ref(), environment)
        .await?)
}

#[tauri::command]
pub async fn jvm_set_environment_on(
    instance: InstanceId,
    on: bool,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<JvmSettings, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    let context = Context::of(&instance, &instances, &installers).await;
    Ok(game
        .set_environment_on(&instance, context.as_ref(), on)
        .await?)
}

#[tauri::command]
pub async fn jvm_reset(
    instance: InstanceId,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<JvmSettings, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    let context = Context::of(&instance, &instances, &installers).await;
    Ok(game.reset_jvm(&instance, context.as_ref()).await?)
}
