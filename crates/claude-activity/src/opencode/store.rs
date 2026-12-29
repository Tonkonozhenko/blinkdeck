//! Reads the state files that the plugin writes, one per session.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use chrono::NaiveDate;
use serde_json::Value;

use crate::claude::registry::is_alive;
use crate::claude::transcript::mtime;
use crate::claude::{count, int, num, s};
use crate::model::{SessionState, Usage};

/// Format of the files; must match `VERSION` in `plugin.js`.
const VERSION: i64 = 1;

/// File times advance in steps of a few milliseconds: another change this soon after the last one
/// may not show.
const TIME_STEP: Duration = Duration::from_millis(20);

/// A session of the user as last recorded, with its subagents counted in.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub session_id: String,
    /// The server process that last worked on it. It can run other sessions too.
    pub pid: i64,
    pub proc_start: Option<String>,
    pub title: Option<String>,
    pub cwd: String,
    pub model: Option<String>,
    pub state: SessionState,
    pub detail: Option<String>,
    /// Working only because background tasks still run.
    pub background_only: bool,
    pub since: f64,
    pub started_at: f64,
    pub last_reply: Option<f64>,
    pub updated_at: f64,
    /// Archived or deleted.
    pub ended: bool,
    pub usage: Usage,
    /// The local days on which it was active.
    pub days: BTreeMap<NaiveDate, Usage>,
}

impl Record {
    pub fn is_live(&self) -> bool {
        !self.ended && is_alive(self.pid, self.proc_start.as_deref())
    }
}

fn usage(v: &Value) -> Usage {
    Usage {
        cost_usd: num(v, "cost_usd").unwrap_or(0.0).max(0.0),
        input_tokens: count(v, "input_tokens"),
        output_tokens: count(v, "output_tokens"),
        lines_added: count(v, "lines_added"),
        lines_removed: count(v, "lines_removed"),
    }
}

pub fn parse_record(d: &Value) -> Option<Record> {
    if int(d, "version")? != VERSION {
        return None;
    }
    let state = match s(d, "state")? {
        "needs-permission" => SessionState::NeedsPermission,
        "waiting-input" => SessionState::WaitingInput,
        "working" => SessionState::Working,
        "idle" => SessionState::Idle,
        _ => return None,
    };
    let text = |key| s(d, key).filter(|x| !x.trim().is_empty());
    let flag = |key| d.get(key).and_then(Value::as_bool).unwrap_or(false);
    let since = num(d, "since")?;
    let days = d.get("days").and_then(Value::as_object);
    Some(Record {
        session_id: text("session_id")?.into(),
        pid: int(d, "pid")?,
        proc_start: text("proc_start").map(Into::into),
        title: text("title").map(Into::into),
        cwd: s(d, "cwd").unwrap_or_default().into(),
        model: text("model").map(Into::into),
        state,
        detail: text("detail").map(Into::into),
        background_only: flag("background_only"),
        since,
        started_at: num(d, "started_at").unwrap_or(since),
        last_reply: num(d, "last_reply"),
        updated_at: num(d, "updated_at").unwrap_or(since),
        ended: flag("ended"),
        usage: d.get("usage").map(usage).unwrap_or_default(),
        days: days
            .into_iter()
            .flatten()
            .filter_map(|(day, v)| Some((day.parse().ok()?, usage(v))))
            .collect(),
    })
}

/// The plugin replaces files by renaming, which changes the modification time of the directory.
fn changed_at(dir: &Path) -> Option<SystemTime> {
    std::fs::metadata(dir).and_then(|m| m.modified()).ok()
}

#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    /// Modification time of the directory when it was last read.
    seen: Option<SystemTime>,
    /// When to read again, because the directory had changed just before it was read.
    again: Option<Instant>,
    records: Vec<Record>,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Store {
        Store {
            dir: dir.into(),
            seen: None,
            again: None,
            records: Vec::new(),
        }
    }

    /// Something was recorded since the last `read`. Cheap enough to call many times a second.
    pub fn has_new(&self) -> bool {
        self.again.is_some_and(|at| Instant::now() >= at) || changed_at(&self.dir) != self.seen
    }

    pub fn read(&mut self) -> &[Record] {
        // taken before reading: a file replaced meanwhile is then read again next time
        let changed = changed_at(&self.dir);
        if changed != self.seen || self.again.is_some() {
            // an error means that the clock was set back; then rely on the next change
            let age = changed.and_then(|at| at.elapsed().ok());
            let again = age.is_some_and(|age| age < TIME_STEP);
            self.again = again.then(|| Instant::now() + TIME_STEP);
            self.records = self.read_files();
            self.seen = changed;
        }
        &self.records
    }

    /// What the last `read` returned.
    pub fn records(&self) -> &[Record] {
        &self.records
    }

    fn files(&self) -> impl Iterator<Item = PathBuf> + use<> {
        let entries = std::fs::read_dir(&self.dir).into_iter().flatten();
        entries.filter_map(|e| Some(e.ok()?.path()))
    }

    fn read_files(&self) -> Vec<Record> {
        let mut records = Vec::new();
        for path in self
            .files()
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
        {
            let raw = std::fs::read(&path).ok();
            let json = raw.and_then(|raw| serde_json::from_slice(&raw).ok());
            match json.as_ref().and_then(parse_record) {
                Some(record) => records.push(record),
                None => tracing::debug!("skip opencode session file {}", path.display()),
            }
        }
        records
    }

    /// Delete files not modified for `max_age` seconds, also temporary ones left by a crash.
    pub fn sweep(&mut self, now: f64, max_age: f64) {
        for path in self.files() {
            let ours = path.extension().is_some_and(|x| x == "json" || x == "tmp");
            if ours && mtime(&path).is_some_and(|m| now - m > max_age) {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::claude::registry::proc_start_time;
    use serde_json::json;

    /// A file of a session run by this test process.
    pub fn file(id: &str, state: &str, since: f64) -> Value {
        let pid = i64::from(std::process::id());
        json!({
            "version": 1, "session_id": id, "pid": pid, "proc_start": proc_start_time(pid),
            "title": "Fix the cart", "cwd": "/home/u/shop", "model": "m1", "state": state,
            "detail": null, "background_only": false, "since": since, "started_at": since,
            "last_reply": since, "updated_at": since, "ended": false, "usage": {}, "days": {},
        })
    }

    /// As the plugin does it.
    pub fn save(dir: &Path, v: &Value) {
        std::fs::create_dir_all(dir).unwrap();
        let tmp = dir.join(".x.tmp");
        std::fs::write(&tmp, v.to_string()).unwrap();
        let name = format!("{}.json", v["session_id"].as_str().unwrap());
        std::fs::rename(tmp, dir.join(name)).unwrap();
    }

    #[test]
    fn live_needs_the_same_process_and_a_session_that_is_not_ended() {
        let live = |key: &str, value: Value| {
            let mut v = file("ses_1", "working", 1.0);
            v[key] = value;
            parse_record(&v).unwrap().is_live()
        };
        assert!(live("title", json!("still the same")));
        assert!(!live("ended", json!(true)));
        assert!(!live("proc_start", json!("1")), "reused pid");
        assert!(!live("pid", json!(i32::MAX)), "dead server");
    }

    #[test]
    fn skips_what_it_cannot_read_and_tolerates_missing_details() {
        let dir = tempfile::tempdir().unwrap();
        save(dir.path(), &file("ses_ok", "working", 1.0));
        let few = json!({"version": 1, "session_id": "ses_few", "pid": 1, "state": "idle",
                         "since": 5, "days": {"2026-12-27": {"cost_usd": 1}, "junk": {}}});
        save(dir.path(), &few);
        for (id, key, value) in [
            ("ses_version", "version", json!(2)),
            ("ses_state", "state", json!("dancing")),
            ("ses_pid", "pid", json!("x")),
        ] {
            let mut v = file(id, "working", 1.0);
            v[key] = value;
            save(dir.path(), &v);
        }
        std::fs::write(dir.path().join("half.json"), "{\"version\": 1, \"ses").unwrap();
        let mut store = Store::new(dir.path());
        let mut records = store.read().to_vec();
        records.sort_by(|a, b| a.session_id.cmp(&b.session_id));
        let ids: Vec<_> = records.iter().map(|r| r.session_id.as_str()).collect();
        assert_eq!(ids, ["ses_few", "ses_ok"]);
        assert_eq!((records[0].started_at, records[0].days.len()), (5.0, 1));
    }

    #[test]
    fn notices_new_files_and_sweeps_old_ones() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().join("opencode");
        let mut store = Store::new(&dir);
        assert!(store.read().is_empty() && !store.has_new());
        save(&dir, &file("ses_1", "working", 1.0));
        assert!(store.has_new());
        assert_eq!(store.read()[0].state, SessionState::Working);
        // at once, so that the directory can keep its time
        save(&dir, &file("ses_1", "idle", 1.0));
        std::thread::sleep(TIME_STEP);
        assert!(store.has_new());
        assert_eq!(store.read()[0].state, SessionState::Idle);
        std::thread::sleep(TIME_STEP);
        store.read();
        assert!(!store.has_new());

        let now = crate::tracker::wall_clock();
        std::fs::write(dir.join("notes.txt"), "").unwrap();
        store.sweep(now + 50.0, 100.0);
        assert_eq!(store.read().len(), 1);
        store.sweep(now + 200.0, 100.0);
        assert!(store.read().is_empty() && dir.join("notes.txt").exists());
    }
}
