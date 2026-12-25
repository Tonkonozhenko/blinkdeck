use clap::Parser;
use tracing_subscriber::filter::LevelFilter;

/// Claude Code session activity on a 1920x480 monitor.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Log debug messages.
    #[arg(short, long, global = true)]
    verbose: bool,
}

fn main() {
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
    tracing::debug!("nothing to do yet");
}
