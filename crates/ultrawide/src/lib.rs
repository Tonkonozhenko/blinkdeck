//! Claude Code session activity on a 1920x480 monitor: the parts that need the desktop or draw.
//! Tracking is in `claude-activity`, layout and texts in `claude-ultrawide-core`.

pub mod engine;
pub mod monitor;
pub mod offscreen;
pub mod outputs;
pub mod ui;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;

use anyhow::Context as _;
use claude_activity::tracker::wall_clock;
use claude_display_config::Config;
use claude_ultrawide_core::demo;

use crate::engine::Engine;
use crate::offscreen::Offscreen;

/// Show the dashboard on the monitor, or keep drawing it into the file `simulate`, until SIGTERM or
/// SIGINT.
pub fn run(cfg: &Config, simulate: Option<&Path>) -> anyhow::Result<()> {
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [libc::SIGTERM, libc::SIGINT] {
        signal_hook::flag::register(signal, stop.clone())?;
    }
    let Some(file) = simulate else {
        return monitor::run(cfg, &stop);
    };
    let input = input_idle::watch(Arc::new(wall_clock));
    // replace the file at once, so that nobody reads half of it
    let new = file.with_extension("new.png");
    let mut offscreen: Option<Offscreen> = None;
    // nobody can click on a file
    let (_, actions) = mpsc::channel();
    Engine::new(cfg.clone(), input, actions).run(&stop, |view| {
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
    })
}

/// Draw the reference screens into PNG files in the directory `out`.
pub fn render_demo(cfg: &Config, out: &Path) -> anyhow::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(out).with_context(|| format!("cannot create {}", out.display()))?;
    let mut offscreen = Offscreen::new(demo::view(demo::SCREENS[0], cfg))?;
    let mut files = Vec::new();
    for screen in demo::SCREENS {
        let path = out.join(format!("{screen}.png"));
        offscreen.show(demo::view(screen, cfg))?;
        offscreen.save_png(&path)?;
        files.push(path);
    }
    Ok(files)
}
