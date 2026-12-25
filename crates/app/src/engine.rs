//! Follows Claude Code's activity and hands out a new [`View`] whenever the picture changes.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use claude_activity::claude::events::EventTail;
use claude_activity::claude::registry::read_registry;
use claude_activity::model::ActivitySnapshot;
use claude_activity::tracker::{Tracker, wall_clock};
use claude_ultrawide_core::config::Config;
use claude_ultrawide_core::view::View;

use crate::input::InputActivity;

/// How soon new hook events, blink phases and a stop request are noticed.
const TICK: Duration = Duration::from_millis(50);
/// Registry and transcripts are read this often, and at once after a hook event.
const SNAPSHOT_EVERY: Duration = Duration::from_secs(1);

/// A tracker that reads the files named in `cfg`.
pub fn tracker(cfg: &Config) -> Tracker {
    let mut tracker = Tracker::new(
        cfg.sessions_dir(),
        cfg.projects_dir(),
        Box::new(read_registry),
    )
    .with_limits(&cfg.limits_file)
    .with_models(cfg.models_dir());
    tracker.idle_threshold = cfg.session_idle_threshold;
    tracker.dormant_after = cfg.dormant_after;
    tracker.recent_max = cfg.recent_max;
    tracker
}

pub struct Engine {
    cfg: Config,
    tracker: Tracker,
    tail: EventTail,
    input: InputActivity,
    /// With the time it was taken on a clock that never jumps: at boot, NTP can move the wall
    /// clock by an hour.
    snapshot: Option<(ActivitySnapshot, Instant)>,
}

impl Engine {
    pub fn new(cfg: Config, input: InputActivity) -> Engine {
        let mut tracker = tracker(&cfg);
        tracker.sweep_models(wall_clock());
        // from the start: restores who is waiting after a restart
        let tail = EventTail::new(PathBuf::from(&cfg.events_file), true);
        Engine {
            cfg,
            tracker,
            tail,
            input,
            snapshot: None,
        }
    }

    fn view(&mut self) -> View {
        let now = wall_clock();
        let fresh = match &self.snapshot {
            Some((_, taken)) => taken.elapsed() < SNAPSHOT_EVERY && !self.tail.has_new(),
            None => false,
        };
        if !fresh {
            self.tracker.apply_events(&self.tail.read());
            self.snapshot = Some((self.tracker.snapshot(now), Instant::now()));
        }
        let (snapshot, _) = self.snapshot.as_ref().expect("taken above");
        View::new(snapshot, now, self.input.last_input(now), &self.cfg)
    }

    /// Call `show` with the first view and each one that differs from the one before, until
    /// `stop` is set or `show` fails.
    pub fn run<E>(
        mut self,
        stop: &AtomicBool,
        mut show: impl FnMut(View) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut shown = None;
        while !stop.load(Ordering::Relaxed) {
            let view = self.view();
            if shown.as_ref() != Some(&view) {
                show(view.clone())?;
                shown = Some(view);
            }
            std::thread::sleep(TICK);
        }
        Ok(())
    }
}
