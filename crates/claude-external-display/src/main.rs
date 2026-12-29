mod commands;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use claude_activity::model::Harness;
use claude_activity::{hook, statusline};
use display_config::{self as config, Config, paths};
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::prelude::*;

/// Claude Code and opencode session activity on a TURZX 3.5" USB screen or a 1920x480 monitor.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Log debug messages.
    #[arg(short, long, global = true)]
    verbose: bool,
    /// Config file [default: $XDG_CONFIG_HOME/claude-external-display/config.toml].
    #[arg(short, long, global = true, value_name = "FILE")]
    config: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Clone, Copy, ValueEnum)]
enum Display {
    /// TURZX 3.5" USB screen.
    Turzx,
    /// 1920x480 monitor (Wayland).
    #[cfg(target_os = "linux")]
    Ultrawide,
}

#[derive(Clone, Copy, ValueEnum)]
enum HarnessArg {
    ClaudeCode,
    Opencode,
}

impl From<HarnessArg> for Harness {
    fn from(arg: HarnessArg) -> Harness {
        match arg {
            HarnessArg::ClaudeCode => Harness::ClaudeCode,
            HarnessArg::Opencode => Harness::OpenCode,
        }
    }
}

type AnyError = Box<dyn std::error::Error>;

impl Display {
    fn run(self, cfg: &Config, simulate: Option<&Path>) -> Result<(), AnyError> {
        match self {
            Display::Turzx => Ok(display_turzx::run(cfg, simulate)?),
            #[cfg(target_os = "linux")]
            Display::Ultrawide => Ok(display_ultrawide::run(cfg, simulate)?),
        }
    }

    fn render_demo(self, cfg: &Config, out: &Path) -> Result<(), AnyError> {
        let files = match self {
            Display::Turzx => display_turzx::render_demo(cfg, out)?,
            #[cfg(target_os = "linux")]
            Display::Ultrawide => display_ultrawide::render_demo(cfg, out)?,
        };
        for file in files {
            println!("{}", file.display());
        }
        Ok(())
    }
}

#[derive(Subcommand)]
enum Cmd {
    /// Show the dashboard on a display until stopped.
    Run {
        #[arg(value_name = "turzx|ultrawide")]
        display: Display,
        /// Keep drawing into this PNG file instead of on the display.
        #[arg(long, value_name = "FILE")]
        simulate: Option<PathBuf>,
    },
    /// Print the current sessions and today's totals.
    Status {
        /// Print the whole activity model as JSON.
        #[arg(long)]
        json: bool,
    },
    /// End a live session: SIGTERM to its Claude Code process. Without a target, list the sessions.
    #[command(group(clap::ArgGroup::new("which").args(["target", "dormant"])))]
    Close {
        /// Pid, session-id prefix (4+ characters) or project name.
        target: Option<String>,
        /// Close every dormant session.
        #[arg(long)]
        dormant: bool,
        /// Also close a session that is working or waiting for permission.
        #[arg(long, requires = "which")]
        force: bool,
    },
    /// Draw the dashboard into PNG files instead of on a display.
    Render {
        #[arg(value_name = "turzx|ultrawide")]
        display: Display,
        /// Draw the reference screens from sample data.
        #[arg(long, required = true)]
        demo: bool,
        /// Directory for the files; created if missing.
        #[arg(short, long, value_name = "DIR")]
        out: PathBuf,
    },
    /// Connect to Claude Code (hooks and status line wrapper in settings.json) and to opencode
    /// (plugin), as far as they are set up.
    InstallHooks {
        /// Connect just this one, even if it is not set up yet.
        #[arg(long, value_name = "HARNESS")]
        only: Option<HarnessArg>,
        /// Hook command [default: this executable + " hook"].
        #[arg(long)]
        command: Option<String>,
        /// Do not wrap the status line (no plan usage and no model check).
        #[arg(long)]
        no_statusline: bool,
    },
    /// Remove our hooks, status line wrapper and opencode plugin.
    UninstallHooks {
        /// Disconnect just this one.
        #[arg(long, value_name = "HARNESS")]
        only: Option<HarnessArg>,
    },
    /// Claude Code hook command: records one session event from stdin (always exits 0).
    Hook,
    /// Status line command: records plan usage, then runs the wrapped command.
    Statusline {
        /// The original status line command.
        #[arg(long, value_name = "CMD")]
        wrap: Option<String>,
    },
}

fn run_hook() -> ExitCode {
    ExitCode::from(hook::main(&paths::events_file()) as u8)
}

fn run_statusline(wrap: Option<&str>) -> ExitCode {
    let status = statusline::main(wrap, &paths::limits_file(), &paths::models_dir());
    ExitCode::from(status.clamp(0, 255) as u8)
}

fn main() -> ExitCode {
    // Hot paths first: Claude Code runs these on every event and status line refresh.
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let args: Vec<_> = args.iter().map(|a| a.to_str()).collect();
    match args.as_slice() {
        [Some("hook")] => return run_hook(),
        [Some("statusline")] => return run_statusline(None),
        [Some("statusline"), Some("--wrap"), Some(cmd)] => return run_statusline(Some(cmd)),
        _ => {}
    }

    let cli = Cli::parse();
    let level = if cli.verbose {
        LevelFilter::DEBUG
    } else {
        LevelFilter::INFO
    };
    // GPUI warns that drawing off-screen uses a fake HTTP client; nothing here uses HTTP
    let filter = Targets::new()
        .with_default(LevelFilter::INFO)
        // prefixes: all crates called claude-... and display-...
        .with_target("claude_", level)
        .with_target("display_", level)
        .with_target("input_idle", level)
        .with_target("turzx", level)
        .with_target("http_client", LevelFilter::ERROR);
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .with(filter)
        .init();
    // reached only with unusual arguments; a broken configuration must not disturb Claude Code
    match &cli.cmd {
        Cmd::Hook => return run_hook(),
        Cmd::Statusline { wrap } => return run_statusline(wrap.as_deref()),
        _ => {}
    }
    let cfg = match config::load(cli.config.as_deref()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let res = match cli.cmd {
        Cmd::Run { display, simulate } => display.run(&cfg, simulate.as_deref()),
        Cmd::Status { json } => commands::status(&cfg, json),
        Cmd::Close {
            target,
            dormant,
            force,
        } => commands::close(&cfg, target.as_deref(), force, dormant),
        Cmd::Render { display, out, .. } => display.render_demo(&cfg, &out),
        Cmd::InstallHooks {
            only,
            command,
            no_statusline,
        } => commands::install_hooks(&cfg, only.map(Into::into), command, no_statusline),
        Cmd::UninstallHooks { only } => commands::uninstall_hooks(&cfg, only.map(Into::into)),
        Cmd::Hook | Cmd::Statusline { .. } => unreachable!("handled above"),
    };
    // NVIDIA's EGL library still logs while the process exits, when the subscriber's thread-local
    // data is gone; without this that aborts the process
    log::set_max_level(log::LevelFilter::Off);
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}: {e}", commands::PROGRAM.name);
            ExitCode::FAILURE
        }
    }
}
