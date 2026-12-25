//! Claude Code session activity on a TURZX 3.5" USB screen: draws the picture and keeps the screen
//! up to date. Tracking is in `claude-activity`, the driver in `turzx`.

pub mod daemon;
pub mod power;
pub mod render;

use std::path::{Path, PathBuf};

use claude_display_config::Config;
use turzx::Sim;

use crate::render::renderer::RenderOptions;
use crate::render::{demo, theme};

/// Show the dashboard on the screen, or keep drawing it into the file `simulate`, until SIGTERM or
/// SIGINT.
pub fn run(cfg: &Config, simulate: Option<&Path>) -> std::io::Result<()> {
    match simulate {
        Some(png) => {
            let screen = Sim::new(theme::WIDTH, theme::HEIGHT).saving_to(png);
            daemon::run(daemon::build(cfg, screen))
        }
        None => daemon::run(daemon::build(cfg, daemon::hardware(cfg))),
    }
}

/// Draw the reference screens into PNG files in the directory `out`.
pub fn render_demo(cfg: &Config, out: &Path) -> std::io::Result<Vec<PathBuf>> {
    demo::render_demo(out, RenderOptions::from(cfg))
}
