use std::{
    io,
    path::{Path, PathBuf},
};

use launcher_core::{
    diagnostics::{self, Collected, Diagnostics, GameLog, InstanceFacts},
    files::blocking_or_none,
};
use launcher_install::{Installers, Instance, Instances, Loader, ReleaseGame};

use super::{log_files::LAUNCHER_LOG, Game};
use crate::{memory, settings, share::LogShare};

const LOG_LINES: usize = 200;
const NO_SETTINGS: &str = "none saved, every setting is at its default";
const NOT_SETTINGS: &str = "the file is not valid settings";

impl Game {
    /// Everything a bug report asks for as one text: the machine, every instance, the settings file and the ends of the launcher's log and of the game log of the instance that ran last. Masked as a shared log is, so it can be pasted anywhere.
    pub async fn diagnostics(
        &self,
        installers: &Installers,
        instances: &Instances,
        share: &LogShare,
    ) -> String {
        let java = match installers.java_runtimes().await {
            Ok(runtimes) => runtimes
                .into_iter()
                .map(|runtime| format!("{} ({})", runtime.version, runtime.component))
                .collect(),
            Err(error) => {
                log::warn!("the diagnostics name no Java: {error}");
                Vec::new()
            }
        };
        let listed = instances.list().await.unwrap_or_else(|error| {
            log::warn!("the diagnostics list no instances: {error}");
            Vec::new()
        });
        let mut facts = Vec::with_capacity(listed.len());
        let mut last: Option<(u64, &Instance)> = None;
        for instance in &listed {
            let state = installers
                .of(instance)
                .versions()
                .installed_state()
                .await
                .ok();
            let last_played = self.last_played(instance).await;
            if let Some(at) = last_played {
                if last.is_none_or(|(seen, _)| at > seen) {
                    last = Some((at, instance));
                }
            }
            facts.push(InstanceFacts {
                name: instance.name.clone(),
                game: state
                    .as_ref()
                    .and_then(|state| state.game.as_ref())
                    .map(game_line),
                release: state
                    .and_then(|state| state.installed)
                    .map(|release| release.trim().to_owned()),
                last_played,
            });
        }
        let game_log = match last {
            Some((_, instance)) => tail(self.log_of(instance)).await.map(|lines| GameLog {
                instance: instance.name.clone(),
                lines,
            }),
            None => None,
        };
        let collected = Collected {
            memory_mb: memory::total_memory_mb(),
            free_bytes: installers.free_space().await,
            java,
            instances: facts,
            settings: settings_shown(&self.settings).await,
            launcher_log: tail(self.logs.join(LAUNCHER_LOG)).await,
            game_log,
        };
        share.masked(&Diagnostics::of(collected).text(LOG_LINES))
    }

    /// Writes `diagnostics` as a text file at `path`.
    pub async fn save_diagnostics(
        &self,
        installers: &Installers,
        instances: &Instances,
        share: &LogShare,
        path: &Path,
    ) -> io::Result<()> {
        let text = self.diagnostics(installers, instances, share).await;
        tokio::fs::write(path, text).await
    }
}

async fn settings_shown(path: &Path) -> Option<String> {
    match tokio::fs::read_to_string(path).await {
        Ok(text) => Some(settings::redacted(&text).unwrap_or_else(|| NOT_SETTINGS.to_owned())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Some(NO_SETTINGS.to_owned()),
        Err(_) => None,
    }
}

async fn tail(path: PathBuf) -> Option<String> {
    blocking_or_none("the read of a log's last lines", move || {
        diagnostics::tail(&path, LOG_LINES)
    })
    .await?
    .ok()
}

fn game_line(game: &ReleaseGame) -> String {
    let minecraft = format!("Minecraft {}", game.minecraft_version);
    match (game.loader, &game.loader_version) {
        (Some(kind), Some(version)) => {
            let loader = Loader {
                kind,
                version: version.clone(),
            };
            format!("{minecraft}, {loader}")
        }
        _ => minecraft,
    }
}

#[cfg(test)]
mod tests {
    use launcher_install::LoaderKind;

    use launcher_testing::Scratch;

    use super::*;

    #[test]
    fn the_game_line_names_minecraft_and_the_loader_with_its_version() {
        let neoforge = ReleaseGame {
            minecraft_version: "1.21.1".into(),
            loader: Some(LoaderKind::NeoForge),
            loader_version: Some("21.1.249".into()),
        };
        let plain = ReleaseGame {
            minecraft_version: "1.21.1".into(),
            loader: None,
            loader_version: None,
        };

        assert_eq!(game_line(&neoforge), "Minecraft 1.21.1, NeoForge 21.1.249");
        assert_eq!(game_line(&plain), "Minecraft 1.21.1");
    }

    #[tokio::test]
    async fn the_settings_say_whether_none_were_saved_or_they_cannot_be_read() {
        let dir = Scratch::new("diagnostics-settings");
        let path = dir.join("settings.json");

        let missing = settings_shown(&path).await;
        std::fs::write(&path, "{\"environment\": \"TOKEN=secret\"}").unwrap();
        let saved = settings_shown(&path).await;
        std::fs::write(&path, "not json").unwrap();
        let broken = settings_shown(&path).await;

        assert_eq!(missing.as_deref(), Some(NO_SETTINGS));
        assert_eq!(saved.as_deref(), Some("{\n  \"environment\": \"set\"\n}"));
        assert_eq!(broken.as_deref(), Some(NOT_SETTINGS));
    }
}
