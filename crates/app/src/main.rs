mod commands;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use claude_ultrawide_core::config;
use tracing_subscriber::filter::LevelFilter;

/// Claude Code session activity on a 1920x480 monitor.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Log debug messages.
    #[arg(short, long, global = true)]
    verbose: bool,
    /// Config file [default: $XDG_CONFIG_HOME/claude-ultrawide/config.toml].
    #[arg(short, long, global = true, value_name = "FILE")]
    config: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Print the current sessions and today's totals.
    Status {
        /// Print the whole activity model as JSON.
        #[arg(long)]
        json: bool,
    },
    /// End a live session: SIGTERM to its Claude Code process.
    #[command(group(clap::ArgGroup::new("which").required(true).args(["target", "dormant"])))]
    Close {
        /// Pid, session-id prefix (4+ characters) or project name.
        target: Option<String>,
        /// Close every dormant session.
        #[arg(long)]
        dormant: bool,
        /// Also close a session that is working or waiting for permission.
        #[arg(long)]
        force: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let level = if cli.verbose {
        LevelFilter::DEBUG
    } else {
        LevelFilter::INFO
    };
    tracing_subscriber::fmt()
        .with_max_level(level)
        .with_writer(std::io::stderr)
        .init();
    let cfg = match config::load(cli.config.as_deref()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let res = match cli.cmd {
        Cmd::Status { json } => commands::status(&cfg, json),
        Cmd::Close {
            target,
            dormant,
            force,
        } => commands::close(&cfg, target.as_deref(), force, dormant),
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("claude-ultrawide: {e}");
            ExitCode::FAILURE
        }
    }
}
