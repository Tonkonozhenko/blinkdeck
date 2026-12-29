//! `run ultrawide --simulate`: the whole program, with a PNG file instead of the monitor.
#![cfg(target_os = "linux")]

use std::io::Write as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Stops the program also when the test fails.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Wait until the first tile's icon block has a colour that `wanted` accepts.
fn wait_for(file: &Path, limit: Duration, wanted: impl Fn([u8; 3]) -> bool) -> Duration {
    let started = Instant::now();
    let mut seen = None;
    let mut changed = None;
    while started.elapsed() < limit {
        let written = std::fs::metadata(file).and_then(|m| m.modified()).ok();
        if written.is_some() && written != changed {
            changed = written;
            // read after taking the time: decoding is not part of the program's latency
            let at = started.elapsed();
            let image = image::open(file).unwrap().into_rgb8();
            let pixel = image.get_pixel(24, 30).0;
            if wanted(pixel) {
                return at;
            }
            seen = Some(pixel);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("not drawn within {limit:?}, last colour {seen:?}");
}

#[test]
fn events_change_the_picture_at_once_and_sigterm_ends_the_program() {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name);
    // a session that belongs to this test process
    let pid = std::process::id();
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    let start = stat.rsplit(") ").next().unwrap().split(' ').nth(19);
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_millis() as u64;
    let session = serde_json::json!({
        "pid": pid, "sessionId": "s1", "cwd": "/home/u/shop", "status": "busy",
        "procStart": start, "startedAt": now - 60_000, "updatedAt": now - 5_000,
        "statusUpdatedAt": now - 5_000,
    });
    std::fs::create_dir_all(path("claude/sessions")).unwrap();
    std::fs::create_dir_all(path("claude/projects")).unwrap();
    std::fs::write(
        path(&format!("claude/sessions/{pid}.json")),
        session.to_string(),
    )
    .unwrap();
    // a constant picture while waiting, so that only the event changes it
    let config = format!(
        "claude_dir = {:?}\n[ultrawide]\nblink_low = 100\n",
        path("claude")
    );
    std::fs::write(path("config.toml"), config).unwrap();

    let program = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_claude-external-display"));
        command
            .args(args)
            .current_dir(&dir)
            .env("XDG_STATE_HOME", dir.path())
            .env("XDG_RUNTIME_DIR", dir.path())
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY");
        command
    };
    let mut running = Running(
        program(&[
            "run",
            "ultrawide",
            "--simulate",
            "out.png",
            "--config",
            "config.toml",
        ])
        .spawn()
        .unwrap(),
    );
    let blue = |[r, _, b]: [u8; 3]| b > 50 && r < 40;
    let red = |[r, _, b]: [u8; 3]| r > 120 && b < 60;
    wait_for(&path("out.png"), Duration::from_secs(20), blue);

    // an opencode session needs permission, as its plugin records it, and then is over
    let state = path("claude-external-display/opencode");
    std::fs::create_dir_all(&state).unwrap();
    let record = |ended: bool| {
        let session = serde_json::json!({
            "version": 1, "session_id": "ses_1", "pid": pid, "proc_start": start, "cwd": "/p/shop",
            "state": "needs-permission", "since": now / 1000, "ended": ended,
        });
        std::fs::write(state.join("new.tmp"), session.to_string()).unwrap();
        std::fs::rename(state.join("new.tmp"), state.join("ses_1.json")).unwrap();
    };
    record(false);
    let took = wait_for(&path("out.png"), Duration::from_secs(5), red);
    println!("opencode drawn after {took:?}");
    assert!(took < Duration::from_millis(200), "{took:?}");
    record(true);
    wait_for(&path("out.png"), Duration::from_secs(5), blue);

    let mut hook = program(&["hook"]).stdin(Stdio::piped()).spawn().unwrap();
    let event = br#"{"session_id":"s1","hook_event_name":"PermissionRequest","tool_name":"Bash"}"#;
    hook.stdin.take().unwrap().write_all(event).unwrap();
    assert!(hook.wait().unwrap().success());
    let took = wait_for(&path("out.png"), Duration::from_secs(5), red);
    println!("drawn after {took:?}");
    assert!(took < Duration::from_millis(200), "{took:?}");

    // SAFETY: only sends a signal to our own child
    unsafe { libc::kill(running.0.id() as i32, libc::SIGTERM) };
    let stopped = Instant::now();
    while running.0.try_wait().unwrap().is_none() {
        assert!(stopped.elapsed() < Duration::from_secs(5), "still running");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(running.0.wait().unwrap().success());
}
