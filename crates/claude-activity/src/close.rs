//! End a live session by sending SIGTERM to its registered process.
//!
//! Only for what the user asks for, by a command or a click; never call [`terminate`] by itself.

use std::time::{Duration, Instant};

use crate::claude::registry::is_alive;
use crate::model::{Session, SessionState};

/// How long to wait for a signalled process to exit.
pub const EXIT_WAIT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(100);
/// Shortest session-id prefix accepted as a target.
const MIN_ID_PREFIX: usize = 4;

#[derive(Debug, PartialEq)]
pub enum Pick<'a> {
    One(&'a Session),
    Ambiguous(Vec<&'a Session>),
    NotFound,
}

/// Match `target` against `sessions`: a pid first, then a session-id prefix (4+ characters),
/// then an exact project name.
pub fn pick<'a>(sessions: &[&'a Session], target: &str) -> Pick<'a> {
    if let Ok(pid) = target.parse::<i64>()
        && let Some(s) = sessions.iter().find(|s| s.pid == pid)
    {
        return Pick::One(s);
    }
    let mut found: Vec<&Session> = Vec::new();
    if target.len() >= MIN_ID_PREFIX {
        found = sessions
            .iter()
            .filter(|s| s.session_id.starts_with(target))
            .copied()
            .collect();
    }
    if found.is_empty() {
        found = sessions
            .iter()
            .filter(|s| s.project == target)
            .copied()
            .collect();
    }
    match found.len() {
        0 => Pick::NotFound,
        1 => Pick::One(found[0]),
        _ => Pick::Ambiguous(found),
    }
}

/// Why `s` must not be closed, if it must not: its process can run other sessions, or it is
/// working or needs permission and `force` is off.
pub fn refusal(s: &Session, force: bool) -> Option<String> {
    if !s.harness.own_process() {
        let harness = s.harness.label().unwrap_or_default();
        return Some(format!(
            "{} is an {harness} session: its server (pid {}) can run other sessions too; \
             end it in {harness}",
            s.project, s.pid
        ));
    }
    let busy = matches!(
        s.state,
        SessionState::Working | SessionState::NeedsPermission
    );
    (busy && !force).then(|| {
        format!(
            "{} (pid {}) is {}; add --force to close it anyway",
            s.project,
            s.pid,
            s.state.as_str()
        )
    })
}

/// Whether to ask before a click closes `s`: it is at work or waits for an answer, or a conversation
/// has begun.
pub fn needs_confirmation(s: &Session) -> bool {
    s.state != SessionState::Idle || s.last_activity.is_some()
}

#[derive(Debug)]
pub enum Outcome {
    /// SIGTERM sent and the process exited.
    Closed,
    /// SIGTERM sent, but the process was still running after the wait.
    StillRunning,
    /// Not signalled: the pid is gone or now belongs to another process.
    NotRegistered,
    /// Not signalled: the registry recorded no start time to check the pid against.
    NoStartTime,
    Failed(std::io::Error),
}

/// Send SIGTERM to `pid` if it is still the process started at `proc_start`, then wait up to
/// `wait` for it to exit. Never sends a stronger signal.
pub fn terminate(pid: i64, proc_start: Option<&str>, wait: Duration) -> Outcome {
    let Some(start) = proc_start else {
        return Outcome::NoStartTime;
    };
    let Ok(pid32) = i32::try_from(pid) else {
        return Outcome::NotRegistered;
    };
    if !is_alive(pid, Some(start)) {
        return Outcome::NotRegistered;
    }
    // SAFETY: plain kill(2) on a pid we just checked against its recorded start time.
    if unsafe { libc::kill(pid32, libc::SIGTERM) } != 0 {
        return Outcome::Failed(std::io::Error::last_os_error());
    }
    let deadline = Instant::now() + wait;
    loop {
        if !is_alive(pid, Some(start)) {
            return Outcome::Closed;
        }
        if Instant::now() >= deadline {
            return Outcome::StillRunning;
        }
        std::thread::sleep(POLL);
    }
}

/// One line per session for listings: pid, project, state, harness unless Claude Code, title.
pub fn describe(s: &Session, dormant: bool) -> String {
    let state = if dormant { "dormant" } else { s.state.as_str() };
    let harness = s.harness.label().map(|l| format!("[{l}] "));
    let harness = harness.unwrap_or_default();
    let (pid, project, title) = (s.pid, &s.project, &s.title);
    format!("{pid:>8}  {project:20} {state:17} {harness}{title}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claude::registry::proc_start_time;
    use crate::model::tests::mk;

    fn sess(sid: &str, pid: i64, project: &str, state: SessionState) -> Session {
        let mut s = mk(sid, state, 0.0, 0.0);
        s.pid = pid;
        s.project = project.into();
        s
    }

    #[test]
    fn only_an_idle_session_without_a_reply_closes_unasked() {
        let mut s = sess("a", 1, "p", SessionState::Idle);
        s.last_activity = None;
        assert!(!needs_confirmation(&s));
        s.last_activity = Some(1.0);
        assert!(needs_confirmation(&s));
        for state in [
            SessionState::Working,
            SessionState::NeedsPermission,
            SessionState::WaitingInput,
        ] {
            let mut s = sess("a", 1, "p", state);
            s.last_activity = None;
            assert!(needs_confirmation(&s), "{state:?}");
        }
    }

    #[test]
    fn pick_by_pid_id_prefix_or_project() {
        let a = sess("aaaa1111-0001", 4101, "etl-jobs", SessionState::Idle);
        let b = sess("bbbb2222-0002", 4102, "web-app", SessionState::Idle);
        let c = sess("cccc3333-0003", 4103, "web-app", SessionState::Working);
        let all = [&a, &b, &c];
        assert_eq!(pick(&all, "4101"), Pick::One(&a));
        assert_eq!(pick(&all, "bbbb"), Pick::One(&b));
        assert_eq!(pick(&all, "etl-jobs"), Pick::One(&a));
        assert_eq!(pick(&all, "web-app"), Pick::Ambiguous(vec![&b, &c]));
        assert_eq!(pick(&all, "nothing"), Pick::NotFound);
        // a short prefix is not an id match, and an unknown pid falls through to names
        assert_eq!(pick(&all, "aaa"), Pick::NotFound);
        assert_eq!(pick(&all, "99999"), Pick::NotFound);
    }

    #[test]
    fn busy_sessions_need_force() {
        for (state, refused) in [
            (SessionState::Working, true),
            (SessionState::NeedsPermission, true),
            (SessionState::WaitingInput, false),
            (SessionState::Idle, false),
        ] {
            let s = sess("s1", 1, "p", state);
            assert_eq!(refusal(&s, false).is_some(), refused, "{state:?}");
            assert!(refusal(&s, true).is_none());
        }
        // a shared process, whatever the state and even with --force
        let mut shared = sess("ses_1", 42, "p", SessionState::Idle);
        shared.harness = crate::model::Harness::OpenCode;
        assert!(refusal(&shared, true).unwrap().contains("other sessions"));
        assert!(describe(&shared, false).ends_with("[opencode] ses_1"));
        let msg = refusal(&sess("s1", 42, "etl-jobs", SessionState::Working), false).unwrap();
        assert!(msg.contains("working") && msg.contains("--force"), "{msg}");
    }

    fn sleeper() -> (i64, String, std::thread::JoinHandle<()>) {
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let pid = i64::from(child.id());
        let start = proc_start_time(pid).unwrap();
        // reap it, so an exited child does not linger as a zombie that still "exists"
        let reaper = std::thread::spawn(move || {
            child.wait().unwrap();
        });
        (pid, start, reaper)
    }

    #[test]
    fn terminate_ends_the_registered_process() {
        let (pid, start, reaper) = sleeper();
        assert!(matches!(
            terminate(pid, Some(&start), EXIT_WAIT),
            Outcome::Closed
        ));
        reaper.join().unwrap();
    }

    #[test]
    fn terminate_skips_a_reused_pid_or_unknown_start() {
        let (pid, start, reaper) = sleeper();
        assert!(matches!(
            terminate(pid, Some("1"), EXIT_WAIT),
            Outcome::NotRegistered
        ));
        assert!(matches!(
            terminate(pid, None, EXIT_WAIT),
            Outcome::NoStartTime
        ));
        // neither call signalled it
        assert!(is_alive(pid, Some(&start)));
        // SAFETY: cleaning up our own child.
        unsafe { libc::kill(pid as i32, libc::SIGKILL) };
        reaper.join().unwrap();
    }
}
