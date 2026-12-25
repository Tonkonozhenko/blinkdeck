//! `hook`, `statusline`, `install-hooks` and `uninstall-hooks` as subprocesses, with temporary
//! state and settings.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

fn run(args: &[&str], stdin: &[u8], state: &Path) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_claude-ultrawide"))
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
    let path = dir.path().join("claude-ultrawide/events.jsonl");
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
    assert!(!dir.path().join("claude-ultrawide/events.jsonl").exists());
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
        &std::fs::read(dir.path().join("claude-ultrawide/limits.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(limits["five_hour"]["used_percentage"], 42.0);

    let bare = run(&["statusline"], b"garbage", dir.path());
    assert!(bare.status.success() && bare.stdout.is_empty());
}

#[test]
fn statusline_model_write_error_keeps_status() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("claude-ultrawide")).unwrap();
    std::fs::write(dir.path().join("claude-ultrawide/models"), b"not a dir").unwrap();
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
    assert!(dir.path().join("claude-ultrawide/events.jsonl").exists());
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
    let path = dir.path().join("claude-ultrawide/events.jsonl");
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
    //! `claude-turzx` is played by a copy of our own logic with its names, because the real binary
    //! is not available everywhere. `real_claude_turzx` repeats the test with the real one.
    use super::*;
    use claude_activity::hooks_install::{HOOK_EVENTS, Program, install, uninstall};
    use serde_json::{Value, json};
    use std::path::PathBuf;

    const TURZX: Program = Program {
        name: "claude-turzx",
        former_names: &[],
        outer_wrappers: &[],
    };

    struct Env {
        dir: tempfile::TempDir,
        /// The real binary, or `None` for the stand-in.
        turzx: Option<PathBuf>,
    }

    impl Env {
        fn new(turzx: Option<PathBuf>, settings: &Value) -> Env {
            let dir = tempfile::tempdir().unwrap();
            std::fs::create_dir(dir.path().join("claude")).unwrap();
            let config = format!("claude_dir = {:?}\n", dir.path().join("claude"));
            std::fs::write(dir.path().join("config.toml"), config).unwrap();
            let env = Env { dir, turzx };
            std::fs::write(env.settings(), settings.to_string()).unwrap();
            env
        }

        fn settings(&self) -> PathBuf {
            self.dir.path().join("claude/settings.json")
        }

        fn read(&self) -> Value {
            serde_json::from_slice(&std::fs::read(self.settings()).unwrap()).unwrap()
        }

        fn turzx_exe(&self) -> String {
            let exe = self.turzx.clone().unwrap_or("/t/claude-turzx".into());
            exe.to_str().unwrap().to_owned()
        }

        /// Run a command of one tool; `+U` installs ours, `-T` uninstalls `claude-turzx`, ...
        fn apply(&self, step: &str) {
            let sub = match &step[..1] {
                "+" => "install-hooks",
                _ => "uninstall-hooks",
            };
            let exe = match (&step[1..], &self.turzx) {
                ("U", _) => env!("CARGO_BIN_EXE_claude-ultrawide").into(),
                (_, Some(exe)) => exe.clone(),
                (_, None) => {
                    let (p, exe) = (self.settings(), self.turzx_exe());
                    let line = format!("{exe} statusline");
                    if sub == "install-hooks" {
                        install(&p, &TURZX, &format!("{exe} hook"), Some(&line)).unwrap();
                    } else {
                        uninstall(&p, &TURZX).unwrap();
                    }
                    return;
                }
            };
            let out = Command::new(exe)
                .arg("--config")
                .arg(self.dir.path().join("config.toml"))
                .arg(sub)
                .env("HOME", self.dir.path()) // never the real settings
                .output()
                .unwrap();
            assert!(out.status.success(), "{out:?}");
        }

        /// How many of the seven events run `exe hook`.
        fn hooks(&self, exe: &str) -> usize {
            let data = self.read();
            let command = format!("{exe} hook");
            let count = |event: &str| {
                let groups = data["hooks"][event].as_array().cloned();
                let entries = groups.into_iter().flatten().flat_map(|g| {
                    let list = g["hooks"].as_array().cloned();
                    list.into_iter().flatten()
                });
                entries.filter(|h| h["command"] == *command).count()
            };
            let counts: Vec<usize> = HOOK_EVENTS.iter().map(|e| count(e)).collect();
            assert!(
                counts.iter().all(|c| *c == counts[0] && *c <= 1),
                "{counts:?}"
            );
            counts.iter().sum()
        }
    }

    /// Walk through all sequences of `depth` steps and check the settings after each step.
    fn every_order(turzx: Option<PathBuf>, depth: u32) {
        let ours = env!("CARGO_BIN_EXE_claude-ultrawide");
        let steps = ["+U", "-U", "+T", "-T"];
        let other = json!([{"matcher": "Bash", "hooks": [{"type": "command", "command": "mine"}]}]);
        let base = json!({"model": "opus", "hooks": {"PreToolUse": other}, "permissions": {}});
        let mut with_line = base.clone();
        with_line["statusLine"] =
            json!({"type": "command", "command": "echo 'my line'", "padding": 1});
        for original in [base, with_line] {
            for n in 0..steps.len().pow(depth) {
                let env = Env::new(turzx.clone(), &original);
                let turzx_exe = env.turzx_exe();
                let (mut u, mut t) = (false, false);
                let mut done = Vec::new();
                for i in 0..depth {
                    let step = steps[n / steps.len().pow(i) % steps.len()];
                    let before = std::fs::read(env.settings()).unwrap();
                    env.apply(step);
                    done.push(step);
                    let on = step.starts_with('+');
                    let installed = if step.ends_with('U') { &mut u } else { &mut t };
                    if *installed == on {
                        let now = std::fs::read(env.settings()).unwrap();
                        assert_eq!(now, before, "{done:?}: repeated, but not the same");
                    }
                    *installed = on;

                    assert_eq!(env.hooks(ours), if u { 7 } else { 0 }, "{done:?}");
                    assert_eq!(env.hooks(&turzx_exe), if t { 7 } else { 0 }, "{done:?}");
                    let mut line = original["statusLine"]["command"].as_str().map(String::from);
                    for (exe, on) in [(ours, u), (turzx_exe.as_str(), t)] {
                        if on {
                            line = Some(match line {
                                Some(c) => format!(
                                    "{exe} statusline --wrap {}",
                                    shlex::try_quote(&c).unwrap()
                                ),
                                None => format!("{exe} statusline"),
                            });
                        }
                    }
                    let now = env.read();
                    assert_eq!(
                        now["statusLine"]["command"].as_str(),
                        line.as_deref(),
                        "{done:?}"
                    );
                    if turzx.is_some() || !t {
                        check_output(
                            &env,
                            &original,
                            [("claude-ultrawide", u), ("claude-turzx", t)],
                        );
                    }
                    if !u && !t {
                        assert_eq!(now, original, "{done:?}");
                    }
                }
            }
        }
    }

    /// Run the installed status line as Claude Code does. The user has to see the same as without
    /// the tools, and each installed tool has to get the plan usage.
    fn check_output(env: &Env, original: &Value, tools: [(&str, bool); 2]) {
        let line = env.read()["statusLine"]["command"].clone();
        let Some(line) = line.as_str() else { return };
        let state = env.dir.path().join("state");
        let input = br#"{"rate_limits":{"five_hour":{"used_percentage":42}}}"#;
        let mut child = Command::new("sh")
            .args(["-c", line])
            .env("XDG_STATE_HOME", &state)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        // without a wrapper, `echo` may exit before it gets the input
        let _ = child.stdin.take().unwrap().write_all(input);
        let out = child.wait_with_output().unwrap();
        let shown = if original["statusLine"].is_null() {
            ""
        } else {
            "my line\n"
        };
        assert_eq!(String::from_utf8_lossy(&out.stdout), shown, "{line}");
        for (name, installed) in tools {
            let recorded = state.join(name).join("limits.json").exists();
            assert_eq!(recorded, installed, "{name}: {line}");
        }
        let _ = std::fs::remove_dir_all(&state);
    }

    #[test]
    fn every_order_with_claude_turzx() {
        every_order(None, 3);
    }

    /// `CLAUDE_TURZX=~/.cargo/bin/claude-turzx cargo test --locked -- --ignored real_claude_turzx`
    #[test]
    #[ignore = "needs the claude-turzx binary, named by CLAUDE_TURZX"]
    fn real_claude_turzx() {
        let exe = std::env::var_os("CLAUDE_TURZX").expect("CLAUDE_TURZX is not set");
        every_order(Some(exe.into()), 4);
    }
}
