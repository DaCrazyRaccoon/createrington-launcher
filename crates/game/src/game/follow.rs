use std::{future::Future, io, process::ExitStatus, sync::Arc, time::Duration};

use launcher_core::files::blocking_or_none;
use launcher_install::Instance;
use tokio::{
    sync::Notify,
    time::{Instant, MissedTickBehavior},
};

use super::Game;
use crate::{
    process::{First, Opened},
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

/// The process the game was started as, with the tree of the processes it starts.
pub(super) struct Started {
    first: First,
    tree: Arc<ProcessTree>,
}

impl Started {
    pub(super) fn of(first: First) -> Self {
        Self {
            tree: Arc::new(ProcessTree::of(&first)),
            first,
        }
    }

    /// A game found running. `None` when it could not be looked at.
    pub(super) async fn found(process: Opened) -> Option<Self> {
        let first = First::Found(Arc::new(process));
        blocking_or_none("the look at what the game started", move || Self::of(first)).await
    }

    pub(super) fn id(&self) -> Option<u32> {
        self.first.id()
    }
}

/// How a game that was followed ended.
pub(super) struct Ended {
    /// `None` for a game this launcher did not start.
    pub status: Option<ExitStatus>,
    pub stopped: bool,
}

impl Game {
    /// Waits for the game to end and answers how it did. Meanwhile the player's Stop ends it, `on_window` is called once when it shows its window, and the time played counts from then on.
    pub(super) async fn follow(
        &self,
        instance: &Instance,
        started: Started,
        stop: &Notify,
        on_window: impl FnOnce(),
    ) -> io::Result<Ended> {
        let Started { mut first, tree } = started;
        let mut on_window = Some(on_window);
        let mut poll = tokio::time::interval(WINDOW_POLL);
        let give_up = Instant::now() + WINDOW_WAIT;
        let mut save = tokio::time::interval(self.playtime_save);
        save.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut counted: Option<Counted> = None;
        let mut stopped = false;
        let status = loop {
            tokio::select! {
                status = first.wait() => break status?,
                _ = stop.notified() => {
                    if stopped {
                        continue;
                    }
                    on_window = None;
                    match tree.end(&mut first).await {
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
        Ok(Ended { status, stopped })
    }
}

/// Lets `work` finish, with every Stop of the player that comes meanwhile taken and left unanswered: there is no game left to end.
pub(super) async fn past_stops<T>(stop: &Notify, work: impl Future<Output = T>) -> T {
    tokio::pin!(work);
    loop {
        tokio::select! {
            done = &mut work => return done,
            _ = stop.notified() => {}
        }
    }
}
