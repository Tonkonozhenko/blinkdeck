//! Tail the hook event log, one JSON object per line as in [`HookEvent`].

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{num, s};

pub const MAX_LOG_BYTES: u64 = 2_000_000;

#[derive(Debug, Clone, PartialEq)]
pub struct HookEvent {
    pub ts: f64,
    pub session_id: String,
    pub event: String,
    pub notification_type: Option<String>,
    pub tool: Option<String>,
}

impl HookEvent {
    pub fn new(ts: f64, session_id: &str, event: &str) -> HookEvent {
        HookEvent {
            ts,
            session_id: session_id.into(),
            event: event.into(),
            notification_type: None,
            tool: None,
        }
    }
}

pub fn parse_event(raw: &[u8]) -> Option<HookEvent> {
    let d: Value = serde_json::from_slice(raw).ok()?;
    Some(HookEvent {
        ts: num(&d, "ts")?,
        session_id: s(&d, "session_id")?.to_string(),
        event: s(&d, "event")?.to_string(),
        notification_type: s(&d, "notification_type").map(str::to_string),
        tool: s(&d, "tool").map(str::to_string),
    })
}

/// Position in one log file.
#[derive(Debug, Default)]
struct Cursor {
    inode: Option<u64>,
    offset: u64,
    partial: Vec<u8>,
}

impl Cursor {
    fn at_end(path: &Path) -> Cursor {
        fs::metadata(path).map_or_else(
            |_| Cursor::default(),
            |m| Cursor {
                inode: Some(m.ino()),
                offset: m.len(),
                partial: Vec::new(),
            },
        )
    }

    fn is_behind(&self, m: &fs::Metadata) -> bool {
        Some(m.ino()) != self.inode || m.len() != self.offset
    }

    /// Complete lines added to `file` since the previous call. Starts over when it is another file
    /// or was truncated.
    fn read(&mut self, file: &fs::File) -> Vec<HookEvent> {
        let Ok(m) = file.metadata() else {
            return Vec::new();
        };
        if Some(m.ino()) != self.inode || m.len() < self.offset {
            *self = Cursor {
                inode: Some(m.ino()),
                ..Cursor::default()
            };
        }
        if m.len() == self.offset {
            return Vec::new();
        }
        let mut chunk = Vec::new();
        let mut f = file;
        let ok = f
            .seek(SeekFrom::Start(self.offset))
            .and_then(|_| f.take(m.len() - self.offset).read_to_end(&mut chunk));
        if ok.is_err() {
            return Vec::new();
        }
        self.offset += chunk.len() as u64;
        let mut data = std::mem::take(&mut self.partial);
        data.extend_from_slice(&chunk);
        let Some(end) = data.iter().rposition(|&b| b == b'\n') else {
            self.partial = data;
            return Vec::new();
        };
        self.partial = data[end + 1..].to_vec();
        data[..end]
            .split(|&b| b == b'\n')
            .filter(|l| !l.is_empty())
            .filter_map(|l| {
                let ev = parse_event(l);
                if ev.is_none() {
                    tracing::debug!("skip malformed hook event line");
                }
                ev
            })
            .collect()
    }
}

/// Reads events appended to the log since the previous call.
///
/// Handles the file being created later, truncated or replaced. After a rotation it finishes the
/// moved file first and keeps watching it, because a hook that opened the log before the rotation
/// still writes there.
#[derive(Debug)]
pub struct EventTail {
    pub path: PathBuf,
    current: Cursor,
    rotated: Cursor,
}

impl EventTail {
    /// Start at the end of the existing log, or with `from_start` at the beginning of what is kept:
    /// the rotated file, then the log.
    pub fn new(path: impl Into<PathBuf>, from_start: bool) -> EventTail {
        let path = path.into();
        let (current, rotated) = if from_start {
            Default::default()
        } else {
            (Cursor::at_end(&path), Cursor::at_end(&rotated_path(&path)))
        };
        EventTail {
            path,
            current,
            rotated,
        }
    }

    /// The log grew, shrank or was replaced since the last [`EventTail::read`] (two `stat`s).
    pub fn has_new(&self) -> bool {
        let behind = |c: &Cursor, p: &Path| fs::metadata(p).is_ok_and(|m| c.is_behind(&m));
        behind(&self.current, &self.path) || behind(&self.rotated, &rotated_path(&self.path))
    }

    pub fn read(&mut self) -> Vec<HookEvent> {
        // Open the log before the rotated file: a rotation in between then shows up as the same
        // file twice instead of a file that neither handle covers.
        let open = |p: &Path| {
            let f = fs::File::open(p).ok()?;
            let inode = f.metadata().ok()?.ino();
            Some((f, inode))
        };
        let log = open(&self.path);
        let old = open(&rotated_path(&self.path));
        let inode = |f: &Option<(fs::File, u64)>| f.as_ref().map(|(_, inode)| *inode);

        let mut events = Vec::new();
        if let Some((file, old_inode)) = &old
            && inode(&log) != Some(*old_inode)
        {
            if self.current.inode == Some(*old_inode) {
                self.rotated = std::mem::take(&mut self.current);
            }
            events = self.rotated.read(file);
        }
        if let Some((file, _)) = &log {
            events.extend(self.current.read(file));
        }
        events
    }
}

/// Where [`rotate`] moves a full log.
pub fn rotated_path(path: &Path) -> PathBuf {
    path.with_extension("jsonl.1")
}

/// Keep the event log bounded: move it aside when it grows past `limit`.
pub fn rotate_if_large(path: &Path, limit: u64) {
    if let Ok(log) = fs::File::open(path) {
        rotate(&log, path, limit);
    }
}

/// [`rotate_if_large`] for a log that is already open.
///
/// The moved file is kept until the next rotation, and [`EventTail`] reads it, so nothing is lost
/// as long as a running reader looks at least once per `limit` bytes. Never waits.
pub fn rotate(log: &fs::File, path: &Path, limit: u64) {
    let Ok(m) = log.metadata() else { return };
    // Without the lock, two hooks could both rotate, and the second would replace the full file by
    // the one just started. With it, only one of them can find its file still at `path`.
    if m.len() > limit
        && log.try_lock().is_ok()
        && fs::metadata(path).is_ok_and(|now| now.ino() == m.ino())
    {
        let _ = fs::rename(path, rotated_path(path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn tail_reads_new_events_and_handles_rotation() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("events.jsonl");
        let mut tail = EventTail::new(&path, false);
        assert!(tail.read().is_empty());
        fs::write(
            &path,
            "{\"ts\":1,\"session_id\":\"a\",\"event\":\"Stop\"}\n{\"ts\":2,\"session_id\"",
        )
        .unwrap();
        let ids: Vec<String> = tail.read().into_iter().map(|e| e.session_id).collect();
        assert_eq!(ids, ["a"]);
        let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(b":\"b\",\"event\":\"UserPromptSubmit\"}\nnot-json\n")
            .unwrap();
        let got: Vec<(String, String)> = tail
            .read()
            .into_iter()
            .map(|e| (e.session_id, e.event))
            .collect();
        assert_eq!(got, [("b".to_string(), "UserPromptSubmit".to_string())]);

        rotate_if_large(&path, 10);
        assert!(!path.exists());
        assert!(d.path().join("events.jsonl.1").exists());
        fs::write(
            &path,
            "{\"ts\":3,\"session_id\":\"c\",\"event\":\"Stop\"}\n",
        )
        .unwrap();
        let ids: Vec<String> = tail.read().into_iter().map(|e| e.session_id).collect();
        assert_eq!(ids, ["c"]);
    }

    #[test]
    fn has_new_detects_appends_and_rotation() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("events.jsonl");
        let mut tail = EventTail::new(&path, false);
        assert!(!tail.has_new()); // no file yet
        fs::write(
            &path,
            "{\"ts\":1,\"session_id\":\"a\",\"event\":\"Stop\"}\n",
        )
        .unwrap();
        assert!(tail.has_new());
        tail.read();
        assert!(!tail.has_new());
        let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(b"{\"ts\":2,\"session_id\":\"a\",\"event\":\"Stop\"}\n")
            .unwrap();
        assert!(tail.has_new());
        tail.read();
        rotate_if_large(&path, 10);
        fs::write(
            &path,
            "{\"ts\":3,\"session_id\":\"c\",\"event\":\"Stop\"}\n",
        )
        .unwrap();
        assert!(tail.has_new());
    }

    #[test]
    fn tail_skips_history_by_default() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("events.jsonl");
        fs::write(
            &path,
            "{\"ts\":1,\"session_id\":\"old\",\"event\":\"Stop\"}\n",
        )
        .unwrap();
        assert!(EventTail::new(&path, false).read().is_empty());
        assert_eq!(EventTail::new(&path, true).read().len(), 1);
    }

    #[test]
    fn parse_rejects_wrong_types() {
        assert!(parse_event(b"{\"ts\":\"1\",\"session_id\":\"a\",\"event\":\"Stop\"}").is_none());
        assert!(parse_event(b"[1]").is_none());
        let e = parse_event(b"{\"ts\":1,\"session_id\":\"a\",\"event\":\"Notification\",\"notification_type\":\"idle_prompt\"}").unwrap();
        assert_eq!(e.notification_type.as_deref(), Some("idle_prompt"));
    }

    fn line(sid: &str) -> String {
        format!("{{\"ts\":1,\"session_id\":\"{sid}\",\"event\":\"Stop\"}}\n")
    }

    fn ids(tail: &mut EventTail) -> Vec<String> {
        tail.read().into_iter().map(|e| e.session_id).collect()
    }

    #[test]
    fn rotation_loses_no_unread_events() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("events.jsonl");
        fs::write(&path, line("a")).unwrap();
        let mut tail = EventTail::new(&path, true);
        assert_eq!(ids(&mut tail), ["a"]);

        // "b" is not read yet when the log is rotated, "c" comes from a hook that had it open
        let mut slow_hook = fs::OpenOptions::new().append(true).open(&path).unwrap();
        slow_hook.write_all(line("b").as_bytes()).unwrap();
        rotate_if_large(&path, 10);
        assert!(tail.has_new());
        assert_eq!(ids(&mut tail), ["b"]);
        assert!(!tail.has_new());
        fs::write(&path, line("d")).unwrap();
        slow_hook.write_all(line("c").as_bytes()).unwrap();
        assert!(tail.has_new());
        assert_eq!(ids(&mut tail), ["c", "d"]);
        assert!(!tail.has_new());

        // a reader started after the rotation gets the whole history, or none of it
        assert_eq!(ids(&mut EventTail::new(&path, true)), ["a", "b", "c", "d"]);
        let mut late = EventTail::new(&path, false);
        assert!(!late.has_new());
        assert!(late.read().is_empty());
    }

    #[test]
    fn late_rotation_keeps_the_full_file() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("events.jsonl");
        fs::write(&path, line("a")).unwrap();
        // two hooks see the full log at the same time
        let (first, second) = (
            fs::File::open(&path).unwrap(),
            fs::File::open(&path).unwrap(),
        );
        rotate(&first, &path, 10);
        fs::write(&path, line("b")).unwrap();
        rotate(&second, &path, 10);
        drop(first);
        rotate(&second, &path, 10);
        assert_eq!(fs::read_to_string(&path).unwrap(), line("b"));
        assert_eq!(fs::read_to_string(rotated_path(&path)).unwrap(), line("a"));
    }
}
