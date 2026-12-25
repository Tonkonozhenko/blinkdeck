//! The `run`, `status`, `close`, `render`, `install-hooks` and `uninstall-hooks` commands.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use claude_activity::claude::events::EventTail;
use claude_activity::claude::registry::read_registry;
use claude_activity::close;
use claude_activity::hooks_install::{self, Program};
use claude_activity::model::{ActivitySnapshot, Session};
use claude_activity::tracker::wall_clock;
use claude_ultrawide::engine::{self, Engine};
use claude_ultrawide::input::InputActivity;
use claude_ultrawide::monitor;
use claude_ultrawide::offscreen::Offscreen;
use claude_ultrawide_core::config::Config;
use claude_ultrawide_core::demo;
use claude_ultrawide_core::view::View;

const PROGRAM: Program = Program {
    name: "claude-ultrawide",
    former_names: &[],
    // its uninstall-hooks only finds its own wrapper when that is outermost (design decision 8);
    // turzx-claude is its former name
    outer_wrappers: &["claude-turzx", "turzx-claude"],
};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

/// One snapshot of the current activity, from the same files the dashboard reads.
fn snapshot(cfg: &Config, now: f64) -> ActivitySnapshot {
    let mut tracker = engine::tracker(cfg);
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

fn settings_file(cfg: &Config) -> PathBuf {
    cfg.claude_dir.join("settings.json")
}

pub fn install_hooks(cfg: &Config, command: Option<String>, no_statusline: bool) -> Result {
    let command = command.unwrap_or_else(|| hooks_install::self_command(&PROGRAM, "hook"));
    let wrapper = (!no_statusline).then(|| hooks_install::self_command(&PROGRAM, "statusline"));
    let out = hooks_install::install(&settings_file(cfg), &PROGRAM, &command, wrapper.as_deref())?;
    if out.hooks > 0 {
        println!("updated {} hook entries -> {command}", out.hooks);
    } else {
        println!("hooks already installed");
    }
    if out.statusline {
        println!(
            "status line now records plan usage via {}",
            wrapper.unwrap_or_default()
        );
    }
    if let Some(b) = out.backup {
        println!("backup: {}", b.display());
    }
    Ok(())
}

pub fn uninstall_hooks(cfg: &Config) -> Result {
    let out = hooks_install::uninstall(&settings_file(cfg), &PROGRAM)?;
    println!("removed {} hook entries", out.hooks);
    if out.statusline {
        println!("status line no longer runs through {}", PROGRAM.name);
    }
    if let Some(b) = out.backup {
        println!("backup: {}", b.display());
    }
    Ok(())
}

pub fn render_demo(cfg: &Config, out: &Path) -> Result {
    std::fs::create_dir_all(out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    let view = |screen| {
        let snap = demo::snapshot(screen);
        View::new(&snap, snap.now, None, cfg)
    };
    let mut offscreen = Offscreen::new(view(demo::SCREENS[0]))?;
    for screen in demo::SCREENS {
        let path = out.join(format!("{screen}.png"));
        offscreen.show(view(screen))?;
        offscreen.save_png(&path)?;
        println!("{}", path.display());
    }
    Ok(())
}

/// Show the dashboard on the monitor, or keep drawing it into the file `simulate`, until SIGTERM or
/// SIGINT.
pub fn run(cfg: &Config, simulate: Option<&Path>) -> Result {
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [libc::SIGTERM, libc::SIGINT] {
        signal_hook::flag::register(signal, stop.clone())?;
    }
    let Some(file) = simulate else {
        return Ok(monitor::run(cfg, &stop)?);
    };
    let input = InputActivity::new(Arc::new(wall_clock));
    input.start();
    // replace the file at once, so that nobody reads half of it
    let new = file.with_extension("new.png");
    let mut offscreen: Option<Offscreen> = None;
    Engine::new(cfg.clone(), input).run(&stop, |view| {
        let offscreen = match &mut offscreen {
            Some(o) => {
                o.show(view)?;
                o
            }
            none => none.insert(Offscreen::new(view)?),
        };
        offscreen.save_png(&new)?;
        std::fs::rename(&new, file)?;
        anyhow::Ok(())
    })?;
    Ok(())
}
