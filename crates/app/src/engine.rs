//! Follows Claude Code's activity and hands out a new [`View`] whenever the picture changes.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use claude_activity::claude::events::EventTail;
use claude_activity::claude::registry::read_registry;
use claude_activity::close::{self, Outcome};
use claude_activity::model::ActivitySnapshot;
use claude_activity::tracker::{Tracker, local_date, wall_clock};
use claude_ultrawide_core::config::Config;
use claude_ultrawide_core::view::{Days, Interaction, Stop, View};

use crate::input::InputActivity;

/// How soon new hook events, blink phases and a stop request are noticed.
const TICK: Duration = Duration::from_millis(50);
/// Registry and transcripts are read this often, and at once after a hook event.
const SNAPSHOT_EVERY: Duration = Duration::from_secs(1);

/// The sessions of an open list are read this often, like the totals.
const LIST_EVERY: Duration = Duration::from_secs(5);
/// An open list closes when the pointer was not used on the dashboard for this long.
const CLOSE_LIST_AFTER: Duration = Duration::from_secs(60);

/// What the user did on the dashboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    ToggleList,
    CloseList,
    ShowYesterday,
    /// The pointer moved, scrolled or clicked.
    Touched,
    /// Stop the session with this id, or ask first.
    Stop(String),
    /// Stop it, the user has been asked.
    ConfirmStop(String),
    KeepSession,
}

/// A question that nobody answers goes away, and so does the message that stopping failed.
const FORGET_STOP_AFTER: Duration = Duration::from_secs(10);

/// Sessions the user stops, by id, and since when they are in that state.
#[derive(Debug, Default)]
struct Stops(HashMap<String, (Stop, Instant)>);

impl Stops {
    /// Apply a click on the session `id`; true if its process has to be stopped now.
    fn click(&mut self, id: &str, confirmed: bool, must_ask: bool, now: Instant) -> bool {
        let state = self.0.get(id).map(|(stop, _)| *stop);
        // a confirmation counts only while the question is on the screen
        if state == Some(Stop::Stopping) || (confirmed && state != Some(Stop::Asking)) {
            return false;
        }
        self.keep();
        let stop = if confirmed || !must_ask {
            Stop::Stopping
        } else {
            Stop::Asking
        };
        self.0.insert(id.to_string(), (stop, now));
        stop == Stop::Stopping
    }

    /// Withdraw the open question.
    fn keep(&mut self) {
        self.0.retain(|_, (stop, _)| *stop != Stop::Asking);
    }

    fn failed(&mut self, id: String, now: Instant) {
        self.0.insert(id, (Stop::Failed, now));
    }

    fn forget(&mut self, now: Instant, live: impl Fn(&str) -> bool) {
        self.0.retain(|id, (stop, since)| {
            let old = now.duration_since(*since) >= FORGET_STOP_AFTER;
            live(id) && (*stop == Stop::Stopping || !old)
        });
    }
}

/// The open list of sessions.
#[derive(Debug)]
struct List {
    yesterday: bool,
    used: Instant,
    /// With the time they were read; `None` if they have to be read now.
    days: Option<(Days, Instant)>,
}

/// Apply `action` to the list, which is `None` while closed.
fn apply(list: &mut Option<List>, action: Action, now: Instant) {
    match (action, list.as_mut()) {
        (Action::ToggleList, None) => {
            *list = Some(List {
                yesterday: false,
                used: now,
                days: None,
            });
        }
        (Action::ToggleList | Action::CloseList, _) => *list = None,
        (Action::ShowYesterday, Some(list)) => {
            list.yesterday = true;
            list.used = now;
            list.days = None;
        }
        (Action::Touched, Some(list)) => list.used = now,
        (Action::ShowYesterday | Action::Touched, None) => {}
        // not about the list
        (Action::Stop(_) | Action::ConfirmStop(_) | Action::KeepSession, _) => {}
    }
}

fn close_if_unused(list: &mut Option<List>, now: Instant) {
    let unused = |l: &mut List| now.duration_since(l.used) >= CLOSE_LIST_AFTER;
    list.take_if(unused);
}

/// End the session's process on a thread of its own, because that can take seconds.
fn stop_session(cfg: &Config, id: String, failures: Sender<String>) {
    let sessions_dir = cfg.sessions_dir();
    std::thread::spawn(move || {
        let entries = read_registry(&sessions_dir);
        let Some(entry) = entries.into_iter().find(|e| e.session_id == id) else {
            return; // it has just ended
        };
        match close::terminate(entry.pid, entry.proc_start.as_deref(), close::EXIT_WAIT) {
            Outcome::Closed | Outcome::NotRegistered => {
                tracing::info!("stopped the session with pid {}", entry.pid);
            }
            outcome => {
                tracing::warn!("cannot stop pid {}: {outcome:?}", entry.pid);
                let _ = failures.send(id);
            }
        }
    });
}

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
    actions: Receiver<Action>,
    list: Option<List>,
    stops: Stops,
    /// Ids of sessions that could not be stopped.
    failures: (Sender<String>, Receiver<String>),
}

impl Engine {
    pub fn new(cfg: Config, input: InputActivity, actions: Receiver<Action>) -> Engine {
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
            actions,
            list: None,
            stops: Stops::default(),
            failures: mpsc::channel(),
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

        while let Ok(action) = self.actions.try_recv() {
            let (id, confirmed) = match &action {
                Action::Stop(id) => (id, false),
                Action::ConfirmStop(id) => (id, true),
                Action::KeepSession => {
                    self.stops.keep();
                    continue;
                }
                _ => {
                    apply(&mut self.list, action, Instant::now());
                    continue;
                }
            };
            let Some(session) = snapshot.live.iter().find(|s| s.session_id == *id) else {
                continue; // it has just ended
            };
            let must_ask = close::needs_confirmation(session);
            if self.stops.click(id, confirmed, must_ask, Instant::now()) {
                stop_session(&self.cfg, id.clone(), self.failures.0.clone());
            }
        }
        for id in self.failures.1.try_iter() {
            self.stops.failed(id, Instant::now());
        }
        let live = |id: &str| snapshot.live.iter().any(|s| s.session_id == id);
        self.stops.forget(Instant::now(), live);
        close_if_unused(&mut self.list, Instant::now());
        if let Some(list) = &mut self.list
            && list
                .days
                .as_ref()
                .is_none_or(|(_, read)| read.elapsed() >= LIST_EVERY)
        {
            let today = local_date(now);
            let yesterday = today.pred_opt().filter(|_| list.yesterday);
            let days = Days {
                today: self.tracker.sessions_of(today, snapshot),
                yesterday: yesterday.map(|day| self.tracker.sessions_of(day, snapshot)),
            };
            list.days = Some((days, Instant::now()));
        }
        let days = self.list.as_ref().and_then(|l| l.days.as_ref());
        let stops = self.stops.0.iter();
        let interaction = Interaction {
            days: days.map(|(days, _)| days.clone()),
            stops: stops.map(|(id, (stop, _))| (id.clone(), *stop)).collect(),
        };
        let last_input = self.input.last_input(now);
        View::with(snapshot, &interaction, now, last_input, &self.cfg)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_opens_closes_and_forgets_yesterday() {
        let now = Instant::now();
        let mut list = None;
        // nothing to act on
        apply(&mut list, Action::ShowYesterday, now);
        apply(&mut list, Action::Touched, now);
        assert!(list.is_none());

        apply(&mut list, Action::ToggleList, now);
        apply(&mut list, Action::ShowYesterday, now);
        assert!(list.as_ref().unwrap().yesterday);
        apply(&mut list, Action::ToggleList, now);
        assert!(list.is_none());
        apply(&mut list, Action::ToggleList, now);
        assert!(!list.as_ref().unwrap().yesterday);
        apply(&mut list, Action::CloseList, now);
        assert!(list.is_none());
    }

    #[test]
    fn unused_list_closes_after_a_minute() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut list = None;
        apply(&mut list, Action::ToggleList, start);
        close_if_unused(&mut list, at(59));
        assert!(list.is_some());
        apply(&mut list, Action::Touched, at(59));
        close_if_unused(&mut list, at(118));
        assert!(list.is_some());
        close_if_unused(&mut list, at(119));
        assert!(list.is_none());
    }

    #[test]
    fn stopping_asks_once_and_only_a_visible_question_can_be_confirmed() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut stops = Stops::default();
        let state = |stops: &Stops, id: &str| stops.0.get(id).map(|(stop, _)| *stop);

        assert!(stops.click("empty", false, false, start));
        assert_eq!(state(&stops, "empty"), Some(Stop::Stopping));
        // not twice
        assert!(!stops.click("empty", false, false, start));

        assert!(!stops.click("a", true, true, start));
        assert!(!stops.click("a", false, true, start));
        assert_eq!(state(&stops, "a"), Some(Stop::Asking));
        // one question at a time
        assert!(!stops.click("b", false, true, start));
        assert_eq!(state(&stops, "a"), None);
        assert!(stops.click("b", true, true, start));

        stops.click("a", false, true, start);
        stops.forget(at(9), |_| true);
        assert_eq!(state(&stops, "a"), Some(Stop::Asking));
        stops.forget(at(10), |_| true);
        assert_eq!(state(&stops, "a"), None);
        assert_eq!(state(&stops, "b"), Some(Stop::Stopping));
        stops.failed("b".into(), at(10));
        stops.forget(at(20), |_| true);
        assert_eq!(state(&stops, "b"), None);
        // ended
        stops.forget(at(20), |_| false);
        assert!(stops.0.is_empty());
    }

    #[test]
    fn a_click_ends_the_registered_process() {
        let dir = tempfile::tempdir().unwrap();
        let mut child = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let pid = child.id();
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
        let start = stat
            .rsplit(") ")
            .next()
            .unwrap()
            .split(' ')
            .nth(19)
            .unwrap();
        let entry = serde_json::json!({"pid": pid, "sessionId": "s1", "cwd": "/home/u/shop",
            "status": "idle", "procStart": start, "startedAt": 1000, "updatedAt": 1000,
            "statusUpdatedAt": wall_clock() * 1000.0});
        let sessions = dir.path().join("sessions");
        std::fs::create_dir_all(&sessions).unwrap();
        std::fs::write(sessions.join(format!("{pid}.json")), entry.to_string()).unwrap();
        let cfg = Config {
            claude_dir: dir.path().into(),
            events_file: dir.path().join("events.jsonl"),
            limits_file: dir.path().join("limits.json"),
            ..Config::default()
        };
        let input = InputActivity::new(std::sync::Arc::new(wall_clock));
        let (sender, actions) = mpsc::channel();
        let mut engine = Engine::new(cfg, input, actions);
        // unknown, and not asked: neither may end anything
        sender.send(Action::Stop("s2".into())).unwrap();
        sender.send(Action::ConfirmStop("s1".into())).unwrap();
        engine.view();
        assert!(child.try_wait().unwrap().is_none());
        assert!(engine.stops.0.is_empty());
        sender.send(Action::Stop("s1".into())).unwrap();
        engine.view();
        use std::os::unix::process::ExitStatusExt as _;
        assert_eq!(child.wait().unwrap().signal(), Some(libc::SIGTERM));
    }
}
