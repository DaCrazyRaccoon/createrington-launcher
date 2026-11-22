use std::{
    path::PathBuf,
    process::{ExitStatus, Stdio},
    sync::Arc,
    time::Duration,
};

use launcher_core::files::blocking_or_none;
use launcher_install::{Instance, LaunchProfile};
use tokio::{
    fs,
    process::{Child, Command},
    sync::Notify,
    time::{Instant, MissedTickBehavior},
};

use super::{
    command_line::{arguments, java_args},
    log_files::open_log,
    Game, GameEnd, Player, QuickPlay,
};
use crate::{
    crash,
    error::GameError,
    game_window::GameWindow,
    hooks::{self, Hook, HookContext, HookFailure, Hooks, Ran},
    jvm_settings::Jvm,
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

/// One start of the game of an instance, with what its settings say the game starts with.
pub(super) struct Launch<'a> {
    game: &'a Game,
    instance: &'a Instance,
    profile: &'a LaunchProfile,
    stop: Arc<Notify>,
    memory_mb: u64,
    jvm: Jvm,
    window: GameWindow,
    hooks: Hooks,
    variables: Vec<(&'static str, String)>,
    log: PathBuf,
}

/// The process the game was started as, with the tree of the processes it starts.
pub(super) struct Started {
    first: Child,
    tree: Arc<ProcessTree>,
}

impl<'a> Launch<'a> {
    /// Reads the settings into what the game starts with and makes the folders it needs. Nothing runs yet. `stop` is told when the player stops the game.
    pub(super) async fn prepare(
        game: &'a Game,
        instance: &'a Instance,
        profile: &'a LaunchProfile,
        stop: Arc<Notify>,
    ) -> Result<Self, GameError> {
        let (launcher, own) = game.settings.read(instance).await;
        let memory_mb = memory::settings(
            launcher.memory_mb,
            own.custom_memory_mb,
            memory::total_memory_mb().await,
        )
        .in_effect_mb();
        let jvm = game
            .settings
            .jvm_for_launch(&launcher, &own, profile)
            .await?;
        let folder = instance.folder();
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
        Ok(Self {
            game,
            instance,
            profile,
            stop,
            memory_mb,
            window: GameWindow::of(&launcher, &own),
            hooks: Hooks::of(&launcher, &own),
            variables: context.variables(),
            log: game.log_of(instance),
            jvm,
        })
    }

    /// Runs the command of `hook`, when there is one, and waits for it. The player's Stop ends it early.
    pub(super) async fn run_hook(&self, hook: Hook) -> Result<Ran, HookFailure> {
        let words = hooks::words(hook, self.hooks.command(hook), &self.variables);
        hooks::run(
            hook,
            &words,
            self.instance.folder(),
            &self.jvm.environment,
            &self.variables,
            &self.stop,
        )
        .await
    }

    /// Starts the game, through the wrapper command when there is one, with its output going to the log of the instance.
    pub(super) async fn spawn(
        &self,
        player: Player,
        quick_play: Option<QuickPlay<'_>>,
    ) -> Result<Started, GameError> {
        let folder = self.instance.folder();
        let wrapper = hooks::words(Hook::Wrapper, &self.hooks.wrapper, &self.variables);
        let headline = self.headline(&player, quick_play, &wrapper);
        let (output, errors) = open_log(&self.log, &headline).await;
        let mut command = match wrapper.split_first() {
            Some((program, rest)) => {
                let mut command = Command::new(program);
                command.args(rest).arg(&self.jvm.java);
                command
            }
            None => Command::new(&self.jvm.java),
        };
        command
            .args(arguments(
                self.profile,
                &player,
                folder,
                self.memory_mb,
                &self.jvm.flags,
                quick_play,
                &self.window,
            ))
            .envs(
                self.jvm
                    .environment
                    .iter()
                    .map(|(name, value)| (name, value)),
            )
            .envs(self.variables.iter().map(|(name, value)| (*name, value)))
            .current_dir(folder)
            .stdin(Stdio::null())
            .stdout(output)
            .stderr(errors);
        ProcessTree::prepare(&mut command);
        let started = hooks::spawn(&mut command).await;
        let first = started.map_err(|error| match wrapper.is_empty() {
            true => GameError::Start(error),
            false => GameError::Hook(HookFailure {
                hook: Hook::Wrapper,
                problem: format!("The wrapper command could not be started: {error}."),
                output: String::new(),
            }),
        })?;
        let tree = Arc::new(ProcessTree::of(&first));
        drop(player);
        log::info!("{headline}");
        self.game.settings.note_played(self.instance).await;
        Ok(Started { first, tree })
    }

    /// Waits for the game to end and answers how it did. Meanwhile the player's Stop ends it, `on_window` is called once when it shows its window, and the time played counts from then on.
    pub(super) async fn follow(
        &self,
        started: Started,
        on_window: impl FnOnce(),
    ) -> Result<GameEnd, GameError> {
        let Started { mut first, tree } = started;
        let (game, instance) = (self.game, self.instance);
        let mut on_window = Some(on_window);
        let mut poll = tokio::time::interval(WINDOW_POLL);
        let give_up = Instant::now() + WINDOW_WAIT;
        let mut save = tokio::time::interval(game.playtime_save);
        save.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut counted: Option<Counted> = None;
        let mut stopped = false;
        let status = loop {
            tokio::select! {
                status = first.wait() => break status.map_err(GameError::Wait)?,
                _ = self.stop.notified() => {
                    if stopped {
                        continue;
                    }
                    on_window = None;
                    match tree.end(&mut first) {
                        Ok(()) => stopped = true,
                        Err(error) => log::warn!("could not end Minecraft: {error}"),
                    }
                }
                _ = poll.tick(), if on_window.is_some() => {
                    let (has_window, looked_in) = (game.has_window, tree.clone());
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
                        game.settings.note_time_played(instance, counted.fresh_seconds()).await;
                    }
                }
            }
        };
        if let Some(mut counted) = counted {
            game.settings
                .note_time_played(instance, counted.fresh_seconds())
                .await;
        }
        Ok(self.read_end(status, stopped).await)
    }

    fn headline(
        &self,
        player: &Player,
        quick_play: Option<QuickPlay<'_>>,
        wrapper: &[String],
    ) -> String {
        let values = &self.profile.values;
        let version = values.get("version_name").map_or("", String::as_str);
        let joining = quick_play.map_or_else(String::new, |quick_play| format!(" {quick_play}"));
        let through = match wrapper.is_empty() {
            true => String::new(),
            false => format!(" through {}", wrapper.join(" ")),
        };
        format!(
            "Starting Minecraft {version} for {} with {} MB{joining}{} using {}{through}",
            player.name, self.memory_mb, self.window, self.jvm.note
        )
    }

    async fn read_end(&self, status: ExitStatus, stopped: bool) -> GameEnd {
        let end = match (stopped, status.success()) {
            (true, _) => GameEnd::Stopped,
            (false, true) => GameEnd::Closed,
            (false, false) => GameEnd::Crashed {
                code: status.code(),
                cause: crash::cause(&self.log, &self.jvm.flags).await,
            },
        };
        match &end {
            GameEnd::Closed => log::info!("Minecraft was closed"),
            GameEnd::Stopped => log::info!("Minecraft was stopped"),
            GameEnd::Crashed { code, cause } => {
                log::warn!("Minecraft ended with code {code:?}, known cause: {cause:?}");
            }
        }
        end
    }
}
