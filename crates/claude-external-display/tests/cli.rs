//! `status` and `close` as subprocesses. The "sessions" are `sleep` processes started here,
//! registered in a temporary Claude directory.

use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Child, Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use claude_activity::claude::registry::proc_start_time;
use serde_json::{Value, json};

struct Env {
    dir: tempfile::TempDir,
    children: Vec<Child>,
}

impl Env {
    fn new() -> Env {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("claude/sessions")).unwrap();
        let path = |name: &str| dir.path().join(name).display().to_string();
        let config = format!(
            "claude_dir = {:?}\nevents_file = {:?}\nlimits_file = {:?}\n",
            path("claude"),
            path("state/events.jsonl"),
            path("state/limits.json")
        );
        std::fs::write(dir.path().join("config.toml"), config).unwrap();
        Env {
            dir,
            children: Vec::new(),
        }
    }

    /// Start a process and register it as a session whose status is `age` seconds old.
    fn session(&mut self, project: &str, status: &str, age: u64) -> usize {
        let child = Command::new("sleep").arg("60").spawn().unwrap();
        let pid = child.id();
        self.children.push(child);
        let start = proc_start_time(pid.into()).unwrap();
        self.register(pid, project, status, age, &start);
        self.children.len() - 1
    }

    fn register(&self, pid: u32, project: &str, status: &str, age: u64, start: &str) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let since = (now.as_secs() - age) * 1000;
        let entry = json!({
            "pid": pid, "sessionId": format!("{pid:08}-test"), "cwd": format!("/p/{project}"),
            "startedAt": since, "updatedAt": since, "statusUpdatedAt": since,
            "status": status, "procStart": start,
        });
        let file = self.dir.path().join(format!("claude/sessions/{pid}.json"));
        std::fs::write(file, entry.to_string()).unwrap();
    }

    fn pid(&self, i: usize) -> u32 {
        self.children[i].id()
    }

    fn running(&mut self, i: usize) -> bool {
        self.children[i].try_wait().unwrap().is_none()
    }

    /// Run the command while reaping child `i`, so an ended one does not linger as a zombie.
    fn run_reaping(&mut self, args: &[&str], reap: &[usize]) -> Output {
        let mut cmd = command(self.dir.path(), args);
        let run = std::thread::spawn(move || cmd.output().unwrap());
        while !run.is_finished() {
            for &i in reap {
                let _ = self.children[i].try_wait();
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        run.join().unwrap()
    }

    fn run(&self, args: &[&str]) -> Output {
        command(self.dir.path(), args).output().unwrap()
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        for c in &mut self.children {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

fn command(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_claude-external-display"));
    c.arg("--config").arg(dir.join("config.toml")).args(args);
    c
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn status_lists_dormant_sessions_last() {
    let mut env = Env::new();
    let forgotten = env.session("dataops", "idle", 4 * 3600);
    let busy = env.session("shop-api", "busy", 5);

    let out = env.run(&["status", "--json"]);
    assert!(out.status.success());
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["dormant"][0]["pid"], env.pid(forgotten));
    assert_eq!(v["live"][0]["pid"], env.pid(busy));
    assert_eq!(v["live"][0]["state"], "working");

    let out = text(&env.run(&["status"]).stdout);
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[0].contains(&env.pid(busy).to_string()) && lines[0].contains("working"));
    assert!(lines[1].contains("dataops") && lines[1].contains("dormant"));
    assert!(lines[2].starts_with("today: "), "{out}");
}

#[test]
fn close_without_a_target_lists_all_sessions() {
    let mut env = Env::new();
    let out = env.run(&["close"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), "no live sessions\n");

    let forgotten = env.session("dataops", "idle", 4 * 3600);
    let busy = env.session("shop-api", "busy", 5);
    let out = env.run(&["close"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let list = text(&out.stdout);
    let lines: Vec<&str> = list.lines().collect();
    assert_eq!(lines.len(), 2, "{list}");
    assert!(lines[0].contains(&env.pid(busy).to_string()) && lines[0].contains("working"));
    assert!(lines[1].contains(&env.pid(forgotten).to_string()) && lines[1].contains("dormant"));
    assert!(!env.run(&["close", "--force"]).status.success());
    assert!(env.running(forgotten) && env.running(busy));
}

#[test]
fn close_ends_one_idle_session_by_project() {
    let mut env = Env::new();
    let target = env.session("dataops", "idle", 5);
    let other = env.session("shop-api", "idle", 5);
    let out = env.run_reaping(&["close", "dataops"], &[target]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(text(&out.stdout).contains("closed dataops"));
    let status = env.children[target].wait().unwrap();
    assert_eq!(status.signal(), Some(15));
    assert!(env.running(other));
}

#[test]
fn close_refuses_ambiguous_busy_and_reused_targets() {
    let mut env = Env::new();
    let a = env.session("shop-web", "idle", 5);
    let b = env.session("shop-web", "idle", 5);
    let busy = env.session("shop-api", "busy", 5);

    let out = env.run(&["close", "shop-web"]);
    let err = text(&out.stderr);
    assert!(!out.status.success());
    assert!(err.contains(&env.pid(a).to_string()) && err.contains(&env.pid(b).to_string()));

    let out = env.run(&["close", "shop-api"]);
    assert!(!out.status.success());
    assert!(text(&out.stderr).contains("--force"));

    // the pid now belongs to a process with another start time
    env.register(env.pid(a), "reused", "idle", 5, "1");
    assert!(!env.run(&["close", "reused"]).status.success());

    for i in [a, b, busy] {
        assert!(env.running(i));
    }
}

#[test]
fn close_dormant_spares_the_others() {
    let mut env = Env::new();
    let d1 = env.session("dataops", "idle", 4 * 3600);
    let d2 = env.session("etl-jobs", "idle", 5 * 3600);
    let busy = env.session("shop-api", "busy", 5);
    let out = env.run_reaping(&["close", "--dormant"], &[d1, d2]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(!env.running(d1) && !env.running(d2));
    assert!(env.running(busy));
}

#[test]
fn run_without_a_display_names_the_choices() {
    let out = Env::new().run(&["run"]);
    assert!(!out.status.success());
    let err = text(&out.stderr);
    assert!(err.contains("turzx") && err.contains("ultrawide"), "{err}");
}
