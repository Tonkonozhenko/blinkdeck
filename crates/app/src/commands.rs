//! The `status` and `close` commands.

use std::collections::HashMap;

use claude_activity::claude::events::EventTail;
use claude_activity::claude::registry::read_registry;
use claude_activity::close;
use claude_activity::model::{ActivitySnapshot, Session};
use claude_activity::tracker::{Tracker, wall_clock};
use claude_ultrawide_core::config::Config;

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

/// One snapshot of the current activity, from the same files the dashboard reads.
fn snapshot(cfg: &Config, now: f64) -> ActivitySnapshot {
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
    tracker.apply_events(&EventTail::new(&cfg.events_file, true).read());
    tracker.snapshot(now)
}

pub fn close(cfg: &Config, target: Option<&str>, force: bool, dormant: bool) -> Result {
    let snap = snapshot(cfg, wall_clock());
    let starts: HashMap<String, Option<String>> = read_registry(&cfg.sessions_dir())
        .into_iter()
        .map(|e| (e.session_id, e.proc_start))
        .collect();
    let is_dormant = |s: &Session| snap.dormant.iter().any(|d| d.session_id == s.session_id);
    let list = |sessions: &[&Session]| {
        for s in sessions {
            eprintln!("{}", close::describe(s, is_dormant(s)));
        }
    };
    let targets: Vec<&Session> = if dormant {
        if snap.dormant.is_empty() {
            println!("no dormant sessions");
            return Ok(());
        }
        snap.dormant.iter().collect()
    } else {
        let target = target.expect("clap requires a target without --dormant");
        let all: Vec<&Session> = snap.live.iter().chain(&snap.dormant).collect();
        match close::pick(&all, target) {
            close::Pick::One(s) => {
                if let Some(why) = close::refusal(s, force) {
                    return Err(why.into());
                }
                vec![s]
            }
            close::Pick::Ambiguous(found) => {
                eprintln!("{target:?} matches {} sessions:", found.len());
                list(&found);
                return Err("give a pid or a session-id prefix instead".into());
            }
            close::Pick::NotFound => {
                eprintln!("no live session matches {target:?}; live sessions:");
                list(&all);
                return Err("nothing closed".into());
            }
        }
    };
    let mut failed = 0;
    for s in targets {
        let start = starts.get(&s.session_id).cloned().flatten();
        let what = format!("{} (pid {}, {})", s.project, s.pid, s.title);
        match close::terminate(s.pid, start.as_deref(), close::EXIT_WAIT) {
            close::Outcome::Closed => println!("closed {what}"),
            outcome => {
                failed += 1;
                let why = match outcome {
                    close::Outcome::StillRunning => format!(
                        "still running {}s after SIGTERM",
                        close::EXIT_WAIT.as_secs()
                    ),
                    close::Outcome::NotRegistered => {
                        "not signalled: the pid no longer belongs to this session".into()
                    }
                    close::Outcome::NoStartTime => {
                        "not signalled: the registry has no process start time to check".into()
                    }
                    close::Outcome::Failed(e) => format!("SIGTERM failed: {e}"),
                    close::Outcome::Closed => unreachable!(),
                };
                eprintln!("{what}: {why}");
            }
        }
    }
    if failed > 0 {
        return Err(format!("{failed} session(s) not closed").into());
    }
    Ok(())
}

pub fn status(cfg: &Config, json: bool) -> Result {
    let snap = snapshot(cfg, wall_clock());
    if json {
        println!("{}", serde_json::to_string_pretty(&snap)?);
        return Ok(());
    }
    for (sessions, dormant) in [(&snap.live, false), (&snap.dormant, true)] {
        for s in sessions {
            println!("{}", close::describe(s, dormant));
        }
    }
    let t = &snap.totals;
    println!(
        "today: {} sessions, {} tokens, ${:.2}, +{} -{} lines",
        t.sessions,
        t.tokens(),
        t.cost_usd,
        t.lines_added,
        t.lines_removed
    );
    Ok(())
}
