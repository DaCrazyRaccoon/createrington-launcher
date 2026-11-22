use std::{future::Future, process::Stdio, sync::Arc, time::Duration};

use launcher_core::files::blocking_or_none;
use launcher_install::{Instance, LaunchProfile};
use tokio::{
    fs,
    process::Command,
    time::{Instant, MissedTickBehavior},
};

use super::{
    command_line::{arguments, java_args},
    log_files::open_log,
    Around, Game, GameEnd, GameExit, Player, QuickPlay,
};
use crate::{
    backups::BackupsMade,
    crash,
    error::GameError,
    game_window::GameWindow,
    hooks::{self, Hook, HookContext, HookFailure, Hooks, Ran},
    memory,
    process_tree::ProcessTree,
};

const WINDOW_POLL: Duration = Duration::from_millis(500);
const WINDOW_WAIT: Duration = Duration::from_secs(300);

struct Counted {
    from: Instant,
    noted_seconds: u64,
}

impl Counted {
    fn now() -> Self {
        Self {
            from: Instant::now(),
            noted_seconds: 0,
        }
    }

    fn fresh_seconds(&mut self) -> u64 {
        let total = self.from.elapsed().as_secs();
        let fresh = total.saturating_sub(self.noted_seconds);
        self.noted_seconds = total;
        fresh
    }
}

impl Game {
    /// Starts the game of this instance and returns when it has ended. With `quick_play`, the game joins that server or opens that world instead of showing its title screen, when its version can. `on_window` is called once, when the game shows its window.
    pub async fn play(
        &self,
        instance: &Instance,
        profile: &LaunchProfile,
        player: Player,
        quick_play: Option<QuickPlay<'_>>,
        on_window: impl FnOnce(),
    ) -> Result<GameExit, GameError> {
        self.play_when(
            instance,
            profile,
            player,
            quick_play,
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
        quick_play: Option<QuickPlay<'_>>,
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
        let (launcher, own) = self.settings.read(instance).await;
        let memory_mb = memory::settings(
            launcher.memory_mb,
            own.custom_memory_mb,
            memory::total_memory_mb(),
        )
        .in_effect_mb();
        let jvm = self
            .settings
            .jvm_for_launch(&launcher, &own, profile)
            .await?;
        let window = GameWindow::of(&launcher, &own);
        let hooks = Hooks::of(&launcher, &own);
        let folder = instance.folder();
        let log = self.log_of(instance);
        for needed in [folder, &profile.natives_dir] {
            fs::create_dir_all(needed)
                .await
                .map_err(GameError::Folder)?;
        }
        let context = HookContext {
            name: instance.name.clone(),
            id: instance.folder_name(),
            dir: folder.to_path_buf(),
            java: jvm.java.clone(),
            java_args: java_args(memory_mb, &jvm.flags),
        };
        let variables = context.variables();
        let run_hook = |hook: Hook| {
            let words = hooks::words(hook, hooks.command(hook), &variables);
            let (environment, variables, stop) = (&jvm.environment, &variables, &stop);
            async move { hooks::run(hook, &words, folder, environment, variables, stop).await }
        };
        if run_hook(Hook::PreLaunch).await? == Ran::Stopped {
            return Ok(GameExit::stopped_early());
        }
        let noted = (around.before)().await;
        let version = profile
            .values
            .get("version_name")
            .map_or("", String::as_str);
        let wrapper = hooks::words(Hook::Wrapper, &hooks.wrapper, &variables);
        let through = match wrapper.is_empty() {
            true => String::new(),
            false => format!(" through {}", wrapper.join(" ")),
        };
        let headline = match quick_play {
            Some(quick_play) => format!(
                "Starting Minecraft {version} for {} with {memory_mb} MB {quick_play}{window} using {}{through}",
                player.name, jvm.note
            ),
            None => format!(
                "Starting Minecraft {version} for {} with {memory_mb} MB{window} using {}{through}",
                player.name, jvm.note
            ),
        };
        let (output, errors) = open_log(&log, &headline).await;

        let mut command = match wrapper.split_first() {
            Some((program, rest)) => {
                let mut command = Command::new(program);
                command.args(rest).arg(&jvm.java);
                command
            }
            None => Command::new(&jvm.java),
        };
        command
            .args(arguments(
                profile, &player, folder, memory_mb, &jvm.flags, quick_play, &window,
            ))
            .envs(jvm.environment.iter().map(|(name, value)| (name, value)))
            .envs(variables.iter().map(|(name, value)| (*name, value)))
            .current_dir(folder)
            .stdin(Stdio::null())
            .stdout(output)
            .stderr(errors);
        ProcessTree::prepare(&mut command);
        let started = hooks::spawn(&mut command).await;
        let mut game = started.map_err(|error| match wrapper.is_empty() {
            true => GameError::Start(error),
            false => GameError::Hook(HookFailure {
                hook: Hook::Wrapper,
                problem: format!("The wrapper command could not be started: {error}."),
                output: String::new(),
            }),
        })?;
        let tree = Arc::new(ProcessTree::of(&game));
        drop(player);
        log::info!("{headline}");
        self.settings.note_played(instance).await;

        let mut on_window = Some(on_window);
        let mut poll = tokio::time::interval(WINDOW_POLL);
        let give_up = Instant::now() + WINDOW_WAIT;
        let mut save = tokio::time::interval(self.playtime_save);
        save.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut counted: Option<Counted> = None;
        let mut stopped = false;
        let status = loop {
            tokio::select! {
                status = game.wait() => break status.map_err(GameError::Wait)?,
                _ = stop.notified() => {
                    if stopped {
                        continue;
                    }
                    on_window = None;
                    match tree.end(&mut game) {
                        Ok(()) => stopped = true,
                        Err(error) => log::warn!("could not end Minecraft: {error}"),
                    }
                }
                _ = poll.tick(), if on_window.is_some() => {
                    let (has_window, looked_in) = (self.has_window, tree.clone());
                    let look = move || has_window(&looked_in.processes());
                    let shown = blocking_or_none("the look for the game's window", look)
                        .await
                        .unwrap_or(false);
                    if shown || Instant::now() > give_up {
                        if let Some(on_window) = on_window.take().filter(|_| shown) {
                            counted = Some(Counted::now());
                            save.reset();
                            on_window();
                        }
                    }
                }
                _ = save.tick(), if counted.is_some() => {
                    if let Some(counted) = &mut counted {
                        self.settings.note_time_played(instance, counted.fresh_seconds()).await;
                    }
                }
            }
        };
        if let Some(mut counted) = counted {
            self.settings
                .note_time_played(instance, counted.fresh_seconds())
                .await;
        }

        let end = match (stopped, status.success()) {
            (true, _) => GameEnd::Stopped,
            (false, true) => GameEnd::Closed,
            (false, false) => GameEnd::Crashed {
                code: status.code(),
                cause: crash::cause(&log, &jvm.flags).await,
            },
        };
        match &end {
            GameEnd::Closed => log::info!("Minecraft was closed"),
            GameEnd::Stopped => log::info!("Minecraft was stopped"),
            GameEnd::Crashed { code, cause } => {
                log::warn!("Minecraft ended with code {code:?}, known cause: {cause:?}");
            }
        }
        let after = (around.after)(noted, end != GameEnd::Closed);
        tokio::pin!(after);
        let backups = loop {
            tokio::select! {
                made = &mut after => break made,
                _ = stop.notified() => {}
            }
        };
        let post_exit = run_hook(Hook::PostExit).await.err();
        Ok(GameExit {
            end,
            post_exit,
            backups,
        })
    }
}
