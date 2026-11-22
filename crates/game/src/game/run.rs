use std::future::Future;

use launcher_install::{Instance, LaunchProfile};

use super::{launch::Launch, Around, Game, GameEnd, GameExit, Player};
use crate::{
    backups::BackupsMade,
    error::GameError,
    hooks::{Hook, Ran},
    target::Target,
};

impl Game {
    /// Starts the game of this instance and returns when it has ended. With a `target`, the game goes there instead of showing its title screen, when its version can. `on_window` is called once, when the game shows its window.
    pub async fn play(
        &self,
        instance: &Instance,
        profile: &LaunchProfile,
        player: Player,
        target: Option<&Target>,
        on_window: impl FnOnce(),
    ) -> Result<GameExit, GameError> {
        self.play_when(
            instance,
            profile,
            player,
            target,
            || Ok(()),
            on_window,
            Around {
                before: || async {},
                after: |(), _| async { None },
            },
        )
        .await
    }

    /// Starts the game as `play` does, once `allowed` lets it. `allowed` is asked after the game counts as running, so whatever it asks about and that checks `is_any_running` before it starts cannot start next to this game. The steps of `around` run while the game still counts as running: `before` once the pre-launch command has run, `after` once the game has ended and before the post-exit command.
    #[expect(
        clippy::too_many_arguments,
        reason = "the caller hands in each step of the launch where it happens, a struct would only rename them"
    )]
    pub async fn play_when<Noted, Before, After>(
        &self,
        instance: &Instance,
        profile: &LaunchProfile,
        player: Player,
        target: Option<&Target>,
        allowed: impl FnOnce() -> Result<(), GameError>,
        on_window: impl FnOnce(),
        around: Around<impl FnOnce() -> Before, impl FnOnce(Noted, bool) -> After>,
    ) -> Result<GameExit, GameError>
    where
        Before: Future<Output = Noted>,
        After: Future<Output = Option<BackupsMade>>,
    {
        let (_playing, stop) = self.claim(&instance.id).ok_or(GameError::AlreadyRunning)?;
        allowed()?;
        let launch = Launch::prepare(self, instance, profile, stop.clone()).await?;
        if launch.run_hook(Hook::PreLaunch).await? == Ran::Stopped {
            return Ok(GameExit::stopped_early());
        }
        let noted = (around.before)().await;
        let started = launch.spawn(player, target).await?;
        let end = launch.follow(started, on_window).await?;
        let after = (around.after)(noted, end != GameEnd::Closed);
        tokio::pin!(after);
        let backups = loop {
            tokio::select! {
                made = &mut after => break made,
                _ = stop.notified() => {}
            }
        };
        let post_exit = launch.run_hook(Hook::PostExit).await.err();
        Ok(GameExit {
            end,
            post_exit,
            backups,
        })
    }
}
