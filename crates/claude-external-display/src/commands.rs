//! The `status`, `close`, `install-hooks` and `uninstall-hooks` commands, the same for all displays.

use std::collections::HashMap;
use std::path::PathBuf;

use claude_activity::claude::registry::read_registry;
use claude_activity::close;
use claude_activity::hooks_install::{self, Program};
use claude_activity::model::{Harness, Session};
use claude_activity::opencode::install as opencode;
use claude_activity::tracker::wall_clock;
use display_config::{Config, paths};
use display_ultrawide_core::format;

pub const PROGRAM: Program = Program {
    name: "claude-external-display",
    // one program each for the USB screen (first under the other name) and for the monitor
    former_names: &["claude-turzx", "turzx-claude", "claude-ultrawide"],
    outer_wrappers: &[],
};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

/// Close the session matching `target`, or all dormant ones; with neither, list the sessions.
pub fn close(cfg: &Config, target: Option<&str>, force: bool, dormant: bool) -> Result {
    let snap = cfg.snapshot(wall_clock());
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
        let all = snap.dormant.iter();
        let (own, shared): (Vec<_>, Vec<_>) = all.partition(|s| s.harness.own_process());
        if !shared.is_empty() {
            let n = shared.len();
            println!("{n} dormant opencode session(s) left alone: end them in opencode");
        } else if own.is_empty() {
            println!("no dormant sessions");
        }
        own
    } else {
        let all: Vec<&Session> = snap.live.iter().chain(&snap.dormant).collect();
        let Some(target) = target else {
            if all.is_empty() {
                println!("no live sessions");
                return Ok(());
            }
            for s in &all {
                println!("{}", close::describe(s, is_dormant(s)));
            }
            eprintln!("\nto end one: {} close <pid>", PROGRAM.name);
            return Ok(());
        };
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
    let now = wall_clock();
    let snap = cfg.snapshot(now);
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
    if let Some(l) = &snap.limits {
        for (label, w) in [("5h", &l.session), ("week", &l.week)] {
            if let Some(w) = w {
                let reset = w.resets_at.map(|t| format::resets_in(t, now));
                println!(
                    "limit {label}: {:.0}% ({})",
                    w.used,
                    reset.as_deref().unwrap_or("reset time unknown")
                );
            }
        }
    }
    for r in &snap.recent {
        let harness = r.harness.label().map(|l| format!("[{l}] "));
        let harness = harness.unwrap_or_default();
        println!("recent: {:20} {harness}{}", r.project, r.title);
    }
    Ok(())
}

fn settings_file(cfg: &Config) -> PathBuf {
    cfg.claude_dir.join("settings.json")
}

/// `only`, or whatever has a configuration directory.
fn harnesses(cfg: &Config, only: Option<Harness>) -> Vec<Harness> {
    let set_up = |h: &Harness| match h {
        Harness::ClaudeCode => cfg.claude_dir.is_dir(),
        Harness::OpenCode => paths::opencode_dir().is_dir(),
    };
    match only {
        Some(harness) => vec![harness],
        None => [Harness::ClaudeCode, Harness::OpenCode]
            .into_iter()
            .filter(set_up)
            .collect(),
    }
}

pub fn install_hooks(
    cfg: &Config,
    only: Option<Harness>,
    command: Option<String>,
    no_statusline: bool,
) -> Result {
    let harnesses = harnesses(cfg, only);
    if harnesses.is_empty() {
        return Err(format!(
            "neither Claude Code ({}) nor opencode ({}) is set up; --only connects one anyway",
            cfg.claude_dir.display(),
            paths::opencode_dir().display()
        )
        .into());
    }
    if harnesses.contains(&Harness::ClaudeCode) {
        install_claude_code(cfg, command, no_statusline)?;
    }
    if harnesses.contains(&Harness::OpenCode) {
        let dir = paths::opencode_dir();
        if opencode::install(&dir, &PROGRAM, &paths::opencode_sessions_dir())? {
            let file = opencode::plugin_file(&dir, &PROGRAM);
            println!("connected to opencode by the plugin {}", file.display());
        } else {
            println!("opencode already connected");
        }
    }
    Ok(())
}

fn install_claude_code(cfg: &Config, command: Option<String>, no_statusline: bool) -> Result {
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

pub fn uninstall_hooks(cfg: &Config, only: Option<Harness>) -> Result {
    let harnesses = harnesses(cfg, only);
    if harnesses.contains(&Harness::ClaudeCode) {
        uninstall_claude_code(cfg)?;
    }
    if harnesses.contains(&Harness::OpenCode) {
        if opencode::uninstall(&paths::opencode_dir(), &PROGRAM)? {
            println!("removed the opencode plugin");
        } else {
            println!("opencode was not connected");
        }
    }
    Ok(())
}

fn uninstall_claude_code(cfg: &Config) -> Result {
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
