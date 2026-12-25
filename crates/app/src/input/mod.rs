//! User input activity (keyboard/mouse) for "stop blinking when I start typing".
//!
//! Claude Code has no hook for typing in the prompt box (only `UserPromptSubmit` on Enter), so
//! the dashboard asks the compositor when the user last touched an input device. Only timestamps
//! are used: no key data, no window information.
//!
//! [`InputActivity`] holds the state; the [`wayland`] thread feeds it and keeps retrying until a
//! compositor is reachable. Until then `last_input` returns `None`, and the screen blinks plainly.

pub mod wayland;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const RETRY_EVERY: Duration = Duration::from_secs(30);

pub type Clock = Arc<dyn Fn() -> f64 + Send + Sync>;

#[derive(Debug, Default)]
struct State {
    available: bool,
    active: bool,
    last_input: Option<f64>,
}

/// Tracks when the user last touched keyboard or mouse.
///
/// `last_input(now)` is `now` while the user is active, the estimated time of the last input
/// when idle, or `None` while the compositor does not tell.
#[derive(Clone)]
pub struct InputActivity {
    state: Arc<Mutex<State>>,
    clock: Clock,
    stop: Arc<AtomicBool>,
}

impl InputActivity {
    pub fn new(clock: Clock) -> InputActivity {
        InputActivity {
            state: Arc::default(),
            clock,
            stop: Arc::default(),
        }
    }

    fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        f(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Input happened just now.
    pub fn on_resumed(&self) {
        let now = (self.clock)();
        self.with(|s| {
            s.active = true;
            s.last_input = Some(now);
        });
    }

    /// No input for `idle_for` seconds.
    pub fn on_idled(&self, idle_for: f64) {
        let now = (self.clock)();
        self.with(|s| {
            s.active = false;
            s.last_input = Some(now - idle_for);
        });
    }

    pub fn set_available(&self, available: bool) {
        self.with(|s| {
            s.available = available;
            if !available {
                s.active = false;
            }
        });
    }

    pub fn last_input(&self, now: f64) -> Option<f64> {
        self.with(|s| {
            if !s.available {
                None
            } else if s.active {
                Some(now)
            } else {
                s.last_input
            }
        })
    }

    /// Watch the compositor on a background thread, reconnecting after failures.
    pub fn start(&self) {
        let me = self.clone();
        let spawned = std::thread::Builder::new()
            .name("idle-wayland".into())
            .spawn(move || {
                while !me.stop.load(Ordering::Relaxed) {
                    if let Err(e) = wayland::run(&me, &me.stop) {
                        tracing::debug!("input-idle watcher: {e}");
                    }
                    me.set_available(false);
                    std::thread::sleep(RETRY_EVERY);
                }
            });
        if let Err(e) = spawned {
            tracing::warn!("cannot start input-idle thread: {e}");
        }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
