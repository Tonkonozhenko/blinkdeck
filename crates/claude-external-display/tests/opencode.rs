//! opencode sessions in `status` and `close`, and connecting to opencode, as subprocesses with a home
//! of their own.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output};

use claude_activity::claude::registry::proc_start_time;
use serde_json::{Value, json};

struct Home(tempfile::TempDir);

impl Home {
    /// With the configuration directories of these harnesses.
    fn new(set_up: &[&str]) -> Home {
        let dir = tempfile::tempdir().unwrap();
        for path in set_up {
            std::fs::create_dir_all(dir.path().join(path)).unwrap();
        }
        Home(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_claude-external-display"));
        command.args(args).env("HOME", self.0.path());
        for var in ["XDG_CONFIG_HOME", "XDG_STATE_HOME", "OPENCODE_CONFIG_DIR"] {
            command.env_remove(var);
        }
        command
    }
}

const CLAUDE: &str = ".claude";
const OPENCODE: &str = ".config/opencode";
const SETTINGS: &str = ".claude/settings.json";
const PLUGIN: &str = ".config/opencode/plugins/claude-external-display/index.js";

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

#[test]
fn connects_what_is_set_up_and_removes_it_again() {
    for (set_up, claude, opencode) in [
        (&[CLAUDE, OPENCODE][..], true, true),
        (&[CLAUDE], true, false),
        (&[OPENCODE], false, true),
    ] {
        let home = Home::new(set_up);
        assert!(home.run(&["install-hooks"]).status.success());
        assert_eq!(home.path(SETTINGS).exists(), claude, "{set_up:?}");
        assert_eq!(home.path(PLUGIN).exists(), opencode, "{set_up:?}");
        assert_eq!(home.path(CLAUDE).exists(), claude);
        assert_eq!(home.path(OPENCODE).exists(), opencode);
        let again = stdout(&home.run(&["install-hooks"]));
        assert_eq!(again.contains("opencode already connected"), opencode);
        assert!(home.run(&["uninstall-hooks"]).status.success());
        assert!(!home.path(PLUGIN).exists());
    }

    let home = Home::new(&[]);
    let out = home.run(&["install-hooks"]);
    let error = String::from_utf8(out.stderr).unwrap();
    assert!(!out.status.success());
    assert!(error.contains("Claude Code") && error.contains("opencode"));
    assert_eq!(std::fs::read_dir(home.0.path()).unwrap().count(), 0);
}

#[test]
fn only_leaves_the_other_one_alone_and_connects_it_anyway() {
    let home = Home::new(&[CLAUDE]);
    let run = |args: &[&str]| assert!(home.run(args).status.success(), "{args:?}");
    run(&["install-hooks", "--only", "opencode"]);
    assert!(home.path(PLUGIN).exists() && !home.path(SETTINGS).exists());
    let plugin = std::fs::read_to_string(home.path(PLUGIN)).unwrap();
    let state = home.path(".local/state/claude-external-display/opencode");
    assert!(plugin.contains(state.to_str().unwrap()));
    run(&["uninstall-hooks", "--only", "claude-code"]);
    assert!(home.path(PLUGIN).exists());
    run(&["install-hooks", "--only", "claude-code"]);
    assert!(home.path(SETTINGS).exists());
}

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A dormant session of the process `pid`.
fn record(dir: &Path, id: &str, pid: u32) {
    let session = json!({
        "version": 1, "session_id": id, "pid": pid, "proc_start": proc_start_time(pid.into()),
        "title": "Fix the cart", "cwd": "/p/shop", "state": "waiting-input", "since": 1000,
    });
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(format!("{id}.json")), session.to_string()).unwrap();
}

#[test]
fn sessions_are_listed_but_their_server_is_never_ended() {
    let home = Home::new(&[]);
    let mut server = Server(Command::new("sleep").arg("60").spawn().unwrap());
    let pid = server.0.id();
    let dir = home.path(".local/state/claude-external-display/opencode");
    record(&dir, "ses_1", pid);
    record(&dir, "ses_2", pid);

    let status: Value = serde_json::from_slice(&home.run(&["status", "--json"]).stdout).unwrap();
    assert_eq!(status["dormant"][0]["harness"], "opencode");
    assert!(stdout(&home.run(&["close"])).contains("[opencode] Fix the cart"));

    for target in ["ses_1", &pid.to_string()] {
        let out = home.run(&["close", target, "--force"]);
        assert!(!out.status.success());
        assert!(
            String::from_utf8(out.stderr)
                .unwrap()
                .contains("other sessions")
        );
    }
    let out = home.run(&["close", "--dormant"]);
    assert!(out.status.success() && stdout(&out).contains("2 dormant opencode session(s)"));
    assert!(server.0.try_wait().unwrap().is_none(), "still running");
}
