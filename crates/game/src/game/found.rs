use std::{future::Future, io, sync::Arc};

use launcher_install::{InstallError, Instance, InstanceId, LaunchProfile};
use launcher_saves::WorldsBefore;
use tokio::sync::Notify;

use super::{
    follow::{past_stops, Started},
    launch::Launch,
    Game, Playing, Running,
};
use crate::{
    backups::BackupsMade,
    error::GameError,
    hooks::{Hook, Hooks},
    process::{First, Opened},
};

/// A run a launcher before this one started and did not see to its end. It counts as running until `follow_found` or `wait_out` is through with it.
pub struct FoundRun {
    pub instance: InstanceId,
    worlds: WorldsBefore,
    process: Option<Opened>,
    stop: Arc<Notify>,
}

impl FoundRun {
    /// Whether its game still runs. One that does not ended while no launcher saw it.
    pub fn is_on(&self) -> bool {
        self.process.is_some()
    }
}

impl Game {
    /// The run a launcher before this one left behind, when there is one and no game runs. Ask it before anything else can start: the run counts as running from here on. Blocks.
    pub fn find_run(&self) -> Option<FoundRun> {
        let note = self.notes.read()?;
        let stop = Arc::new(Notify::new());
        let mut playing = self.playing();
        if playing.is_some() {
            return None;
        }
        *playing = Some(Running {
            id: note.instance.clone(),
            stop: stop.clone(),
        });
        self.running.send_replace(Some(note.instance.clone()));
        Some(FoundRun {
            process: note.process.find(),
            instance: note.instance,
            worlds: note.worlds,
            stop,
        })
    }

    /// Follows a found run of `instance` to its end, as `play_when` does one it started: Stop ends it, the time played counts on from here, and `after` runs once it has ended. How the game ended is not known, so `after` is told it ended badly. The post-exit command runs only after a game that was seen to end, with the variables the settings and `profile` give then.
    pub async fn follow_found<After>(
        &self,
        found: FoundRun,
        instance: &Instance,
        profile: impl Future<Output = Result<LaunchProfile, InstallError>>,
        on_window: impl FnOnce(),
        after: impl FnOnce(WorldsBefore, bool) -> After,
    ) -> Option<BackupsMade>
    where
        After: Future<Output = Option<BackupsMade>>,
    {
        let _playing = Playing(self);
        let seen = found.process.is_some();
        if let Some(process) = found.process {
            let ended = match Started::found(process).await {
                Some(started) => {
                    let following = self.follow(instance, started, &found.stop, on_window);
                    following.await
                }
                None => Err(io::Error::other("it could not be looked at")),
            };
            match ended {
                Ok(ended) if ended.stopped => log::info!("Minecraft was stopped"),
                Ok(_) => log::info!("Minecraft ended"),
                Err(error) => log::warn!("the launcher lost track of the game: {error}"),
            }
        }
        let backups = past_stops(&found.stop, after(found.worlds, true)).await;
        self.notes.clear().await;
        if seen {
            let post_exit = self.post_exit_of_found(instance, profile, found.stop);
            if let Err(error) = post_exit.await {
                log::warn!("the post-exit command did not run through: {error}");
            }
        }
        backups
    }

    /// Waits for the game of a found run to end and does nothing else, for a run whose instance cannot be read.
    pub async fn wait_out(&self, found: FoundRun) {
        let _playing = Playing(self);
        if let Some(process) = found.process {
            let mut first = First::Found(Arc::new(process));
            if let Err(error) = past_stops(&found.stop, first.wait()).await {
                log::warn!("the launcher lost track of the game: {error}");
            }
        }
        self.notes.clear().await;
    }

    async fn post_exit_of_found(
        &self,
        instance: &Instance,
        profile: impl Future<Output = Result<LaunchProfile, InstallError>>,
        stop: Arc<Notify>,
    ) -> Result<(), GameError> {
        let (launcher, own) = self.settings.read(instance).await;
        if Hooks::of(&launcher, &own).post_exit.is_empty() {
            return Ok(());
        }
        let profile = profile.await?;
        let launch = Launch::prepare(self, instance, &profile, stop).await?;
        launch.run_hook(Hook::PostExit).await?;
        Ok(())
    }
}
