//! Runs the plugin for opencode under Node, which is not needed otherwise.

use std::path::Path;
use std::process::Command;

const PLUGIN: &str = include_str!("../src/opencode/plugin.js");

fn node(script: &str, plugin: &Path, dir: &Path) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(script);
    let mut command = Command::new("node");
    let status = command.arg(script).arg(plugin).arg(dir).status();
    assert!(status.unwrap().success());
}

#[test]
fn records_states_usage_and_subagents() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("skipped: node is not installed");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let plugin = dir.path().join("plugin.mjs");
    let text = PLUGIN.replace("@STATE_DIR@", state.to_str().unwrap());
    std::fs::write(&plugin, text).unwrap();
    node("opencode_plugin.mjs", &plugin, &state);
}

/// With a home of its own and a fake model.
#[test]
#[ignore = "needs opencode 2.x and node"]
fn records_turns_in_a_real_opencode() {
    let dir = tempfile::tempdir().unwrap();
    let plugin = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/opencode/plugin.js");
    node("opencode_real.mjs", &plugin, dir.path());
}
