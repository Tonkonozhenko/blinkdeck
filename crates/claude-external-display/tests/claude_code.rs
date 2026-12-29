//! `hook`, `statusline`, `install-hooks` and `uninstall-hooks` as subprocesses, with temporary
//! state and settings.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

fn run(args: &[&str], stdin: &[u8], state: &Path) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_claude-external-display"))
        .args(args)
        .env("XDG_STATE_HOME", state)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn hook_appends_event_without_text() {
    let dir = tempfile::tempdir().unwrap();
    let payload = br#"{"session_id":"s1","hook_event_name":"Notification","notification_type":"permission_prompt",
                       "message":"Claude needs your permission to run SECRET","transcript_path":"/x"}"#;
    let out = run(&["hook"], payload, dir.path());
    assert!(out.status.success() && out.stdout.is_empty() && out.stderr.is_empty());
    let path = dir.path().join("claude-external-display/events.jsonl");
    let text = std::fs::read_to_string(&path).unwrap();
    let ev: serde_json::Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
    assert_eq!(
        (ev["session_id"].as_str(), ev["notification_type"].as_str()),
        (Some("s1"), Some("permission_prompt"))
    );
    assert!(!text.contains("SECRET"));
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn hook_exits_zero_on_garbage() {
    let dir = tempfile::tempdir().unwrap();
    for junk in [
        &b""[..],
        b"not json",
        b"[1,2]",
        br#"{"session_id": 5}"#,
        &[0xff, 0xfe],
    ] {
        let out = run(&["hook"], junk, dir.path());
        assert!(out.status.success() && out.stdout.is_empty());
    }
    assert!(
        !dir.path()
            .join("claude-external-display/events.jsonl")
            .exists()
    );
}

#[test]
fn hook_process_is_fast() {
    let dir = tempfile::tempdir().unwrap();
    let payload = br#"{"session_id":"s","hook_event_name":"Stop"}"#;
    let best = (0..5)
        .map(|_| {
            let t = Instant::now();
            assert!(run(&["hook"], payload, dir.path()).status.success());
            t.elapsed()
        })
        .min()
        .unwrap();
    // process start included; debug builds are slower than release, so allow some headroom there
    let limit = if cfg!(debug_assertions) { 20 } else { 5 };
    assert!(best < Duration::from_millis(limit), "{best:?}");
}

#[test]
fn statusline_wrap_passes_output_and_status_through() {
    let dir = tempfile::tempdir().unwrap();
    let input = br#"{"rate_limits":{"five_hour":{"used_percentage":42,"resets_at":2000000000}},"cwd":"/p"}"#;
    let out = run(&["statusline", "--wrap", "cat; exit 3"], input, dir.path());
    assert_eq!(out.stdout, input);
    assert_eq!(out.status.code(), Some(3));
    let limits: serde_json::Value = serde_json::from_slice(
        &std::fs::read(dir.path().join("claude-external-display/limits.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(limits["five_hour"]["used_percentage"], 42.0);

    let bare = run(&["statusline"], b"garbage", dir.path());
    assert!(bare.status.success() && bare.stdout.is_empty());
}

#[test]
fn statusline_model_write_error_keeps_status() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("claude-external-display")).unwrap();
    std::fs::write(
        dir.path().join("claude-external-display/models"),
        b"not a dir",
    )
    .unwrap();
    let input = br#"{"session_id":"s1","model":{"id":"claude-opus-5-5"}}"#;
    let out = run(&["statusline", "--wrap", "cat; exit 3"], input, dir.path());
    assert_eq!(out.stdout, input);
    assert_eq!(out.status.code(), Some(3));
}

#[test]
fn statusline_survives_an_unwritable_state_directory() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let mode = |m| std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(m));
    mode(0o500).unwrap();
    let input = br#"{"session_id":"s1","model":{"id":"claude-opus-5-5"},"rate_limits":{"five_hour":{"used_percentage":1}}}"#;
    let out = run(&["statusline", "--wrap", "cat; exit 3"], input, dir.path());
    mode(0o700).unwrap();
    assert_eq!(out.stdout, input);
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stderr.is_empty());
}

#[test]
fn statusline_reports_a_signal_like_a_shell() {
    let dir = tempfile::tempdir().unwrap();
    let out = run(
        &["statusline", "--wrap", "kill -TERM $$"],
        b"{}",
        dir.path(),
    );
    assert_eq!(out.status.code(), Some(128 + 15));
}

#[test]
fn hook_and_statusline_ignore_a_broken_configuration() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("bad.toml");
    std::fs::write(&config, "nonsense").unwrap();
    let config = config.to_str().unwrap();
    let event = br#"{"session_id":"s","hook_event_name":"Stop"}"#;
    let out = run(&["--config", config, "hook"], event, dir.path());
    assert!(out.status.success() && out.stdout.is_empty() && out.stderr.is_empty());
    assert!(
        dir.path()
            .join("claude-external-display/events.jsonl")
            .exists()
    );
    let out = run(
        &["--config", config, "statusline", "--wrap=cat"],
        b"{}",
        dir.path(),
    );
    assert_eq!(out.stdout, b"{}");
}

#[test]
fn hook_rotates_a_full_log() {
    use claude_activity::claude::events::{EventTail, MAX_LOG_BYTES};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("claude-external-display/events.jsonl");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let old = "{\"ts\":1.0,\"session_id\":\"old\",\"event\":\"PermissionRequest\"}\n";
    let count = MAX_LOG_BYTES as usize / old.len() + 1;
    std::fs::write(&path, old.repeat(count)).unwrap();
    // hooks at the same time: exactly one may rotate
    std::thread::scope(|s| {
        for i in 0..20 {
            let state = dir.path();
            s.spawn(move || {
                let event = format!(r#"{{"session_id":"s{i}","hook_event_name":"Stop"}}"#);
                assert!(run(&["hook"], event.as_bytes(), state).status.success());
            });
        }
    });
    assert!(std::fs::metadata(&path).map_or(0, |m| m.len()) < 20 * 100);
    assert_eq!(EventTail::new(&path, true).read().len(), count + 20);
}

mod install {
    use super::*;
    use claude_activity::hooks_install::HOOK_EVENTS;
    use serde_json::{Value, json};

    fn command(dir: &Path, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_claude-external-display"))
            .arg("--config")
            .arg(dir.join("config.toml"))
            .args(args)
            // never the real settings
            .env("HOME", dir)
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("OPENCODE_CONFIG_DIR")
            .output()
            .unwrap()
    }

    /// Both former programs are installed, as `claude-turzx` and `claude-ultrawide` left it.
    #[test]
    fn replaces_both_former_programs_and_restores_the_status_line() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("claude/settings.json");
        std::fs::create_dir(dir.path().join("claude")).unwrap();
        let config = format!("claude_dir = {:?}\n", dir.path().join("claude"));
        std::fs::write(dir.path().join("config.toml"), config).unwrap();
        let read =
            || -> Value { serde_json::from_slice(&std::fs::read(&settings).unwrap()).unwrap() };
        let hook = |exe: &str| {
            let command = format!("{exe} hook");
            json!({"hooks": [{"type": "command", "command": command, "timeout": 2}]})
        };
        let line = "/b/claude-turzx statusline --wrap \
                    '/b/claude-ultrawide statusline --wrap ccstatusline'";
        let mut before =
            json!({"model": "opus", "statusLine": {"type": "command", "command": line}});
        for event in HOOK_EVENTS {
            before["hooks"][event] = json!([hook("/b/claude-turzx"), hook("/b/claude-ultrawide")]);
        }
        std::fs::write(&settings, before.to_string()).unwrap();

        assert!(command(dir.path(), &["install-hooks"]).status.success());
        let exe = env!("CARGO_BIN_EXE_claude-external-display");
        let after = read();
        for event in HOOK_EVENTS {
            assert_eq!(after["hooks"][event], json!([hook(exe)]));
        }
        let wrapped = format!("{exe} statusline --wrap ccstatusline");
        assert_eq!(after["statusLine"]["command"], wrapped);

        assert!(command(dir.path(), &["uninstall-hooks"]).status.success());
        let left = json!({"model": "opus",
            "statusLine": {"type": "command", "command": "ccstatusline"}});
        assert_eq!(read(), left);
    }
}
