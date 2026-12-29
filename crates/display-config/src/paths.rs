//! Default file locations (XDG base directories).

use std::path::PathBuf;

fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// The specification says to ignore relative paths.
fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(fallback))
}

/// `$XDG_STATE_HOME/claude-external-display` (default `~/.local/state/claude-external-display`).
pub fn state_dir() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state").join("claude-external-display")
}

/// Hook event log written by `claude-external-display hook`.
pub fn events_file() -> PathBuf {
    state_dir().join("events.jsonl")
}

/// Plan-limit usage saved by `claude-external-display statusline`.
pub fn limits_file() -> PathBuf {
    state_dir().join("limits.json")
}

/// Per-session selected model (`<session_id>.json`) saved by `claude-external-display statusline`.
pub fn models_dir() -> PathBuf {
    state_dir().join("models")
}

/// `$XDG_CONFIG_HOME/claude-external-display/config.toml`.
pub fn config_file() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config")
        .join("claude-external-display")
        .join("config.toml")
}

pub fn claude_dir() -> PathBuf {
    home().join(".claude")
}

/// Sessions recorded by the plugin for opencode.
pub fn opencode_sessions_dir() -> PathBuf {
    state_dir().join("opencode")
}

/// opencode's own configuration: `$OPENCODE_CONFIG_DIR`, else `$XDG_CONFIG_HOME/opencode`.
pub fn opencode_dir() -> PathBuf {
    match std::env::var_os("OPENCODE_CONFIG_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => xdg("XDG_CONFIG_HOME", ".config").join("opencode"),
    }
}

/// Expand a leading `~/`.
pub fn expand_user(p: &str) -> PathBuf {
    match p.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None if p == "~" => home(),
        None => PathBuf::from(p),
    }
}
