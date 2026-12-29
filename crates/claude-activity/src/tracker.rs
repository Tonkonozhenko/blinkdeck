//! Builds [`ActivitySnapshot`]s from the registry, hook events and transcripts.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use chrono::{Local, NaiveDate, TimeZone};

use crate::claude::events::HookEvent;
use crate::claude::limits::LimitsReader;
use crate::claude::project_name;
use crate::claude::registry::RegistryEntry;
use crate::claude::selected::{SelectedModels, mismatch};
use crate::claude::transcript::{TranscriptIndex, TranscriptInfo, mtime};
use crate::model::{
    ActivitySnapshot, DailyTotals, DaySession, Harness, RecentSession, Session, SessionState, Usage,
};
use crate::opencode::store::{Record, Store};

const PERMISSION_NOTIFICATIONS: &[&str] = &["permission_prompt"];
const INPUT_NOTIFICATIONS: &[&str] = &[
    "idle_prompt",
    "elicitation_dialog",
    "elicitation_url_dialog",
    "agent_needs_input",
];
/// Tools that ask the user something: their permission prompt means "your turn", not PERMISSION.
const QUESTION_TOOLS: &[&str] = &["AskUserQuestion"];
/// Background tasks older than this are assumed finished (the notification may never come).
const BG_TASK_MAX_AGE: f64 = 12.0 * 3600.0;
/// Files about single sessions older than this belong to sessions that ended long ago.
const FILES_MAX_AGE: f64 = 7.0 * 24.0 * 3600.0;
/// Detail shown for a session that asks the user a question.
pub const QUESTION: &str = "question";
const RESUME_EVENTS: &[&str] = &[
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
];

/// State implied by one hook event, or `None` if the event says nothing about state.
pub fn state_from_event(ev: &HookEvent) -> Option<SessionState> {
    let nt = ev.notification_type.as_deref().unwrap_or("");
    match ev.event.as_str() {
        "PermissionRequest" => Some(SessionState::NeedsPermission),
        "Notification" if PERMISSION_NOTIFICATIONS.contains(&nt) => {
            Some(SessionState::NeedsPermission)
        }
        "Notification" if INPUT_NOTIFICATIONS.contains(&nt) => Some(SessionState::WaitingInput),
        "Stop" => Some(SessionState::WaitingInput),
        e if RESUME_EVENTS.contains(&e) => Some(SessionState::Working),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HookState {
    pub state: SessionState,
    pub ts: f64,
    pub detail: Option<String>,
}

#[derive(Debug, Clone)]
struct Track {
    state: SessionState,
    since: f64,
    seen_busy: bool,
    entry: Option<RegistryEntry>,
}

/// Merge the registry status and the latest hook signal into `(state, signal_ts, detail)`.
pub fn derive_state(
    entry: &RegistryEntry,
    hook: Option<&HookState>,
    seen_busy: bool,
) -> (SessionState, f64, Option<String>) {
    let reg_ts = entry.status_updated_at;
    let busy = entry.status.as_deref() == Some("busy");
    if let Some(h) = hook
        && h.ts >= reg_ts
    {
        return (h.state, h.ts, h.detail.clone());
    }
    // the registry is newer than the last hook signal (or there is none)
    if busy {
        return (SessionState::Working, reg_ts, None);
    }
    if let Some(h) = hook
        && h.state.attention()
    {
        // both agree the session waits; keep the more specific hook state
        return (h.state, h.ts, h.detail.clone());
    }
    if hook.is_some() || seen_busy {
        // a turn ended after work we observed: it's the user's turn
        return (SessionState::WaitingInput, reg_ts, None);
    }
    (SessionState::Idle, reg_ts, None)
}

/// Current time in epoch seconds.
pub fn wall_clock() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// Local calendar date of an epoch timestamp.
pub fn local_date(now: f64) -> NaiveDate {
    Local
        .timestamp_opt(now.floor() as i64, 0)
        .single()
        .map_or_else(|| Local::now().date_naive(), |d| d.date_naive())
}

/// Epoch seconds of the local midnight starting `day`.
pub fn day_start(day: NaiveDate) -> f64 {
    let midnight = day.and_hms_opt(0, 0, 0).expect("valid midnight");
    Local
        .from_local_datetime(&midnight)
        .earliest()
        .map_or(0.0, |d| d.timestamp() as f64)
}

pub fn local_midnight(now: f64) -> f64 {
    day_start(local_date(now))
}

pub type RegistryFn = Box<dyn FnMut(&Path) -> Vec<RegistryEntry>>;

pub struct Tracker {
    pub sessions_dir: PathBuf,
    pub idle_threshold: f64,
    /// Waiting (input or idle) longer than this -> dormant; 0 = off.
    pub dormant_after: f64,
    pub recent_max: usize,
    pub recent_window: f64,
    pub totals_interval: f64,
    read_registry: RegistryFn,
    limits: Option<LimitsReader>,
    models: Option<SelectedModels>,
    opencode: Option<Store>,
    hooks: HashMap<String, HookState>,
    tracks: HashMap<String, Track>,
    ended: HashMap<String, RecentSession>,
    end_hint: HashMap<String, f64>,
    index: TranscriptIndex,
    totals: Option<(DailyTotals, f64)>,
    history_loaded: bool,
}

impl Tracker {
    pub fn new(
        sessions_dir: impl Into<PathBuf>,
        projects_dir: impl Into<PathBuf>,
        read_registry: RegistryFn,
    ) -> Tracker {
        Tracker {
            sessions_dir: sessions_dir.into(),
            idle_threshold: 30.0 * 60.0,
            dormant_after: 60.0 * 60.0,
            recent_max: 5,
            recent_window: 24.0 * 3600.0,
            totals_interval: 5.0,
            read_registry,
            limits: None,
            models: None,
            opencode: None,
            hooks: HashMap::new(),
            tracks: HashMap::new(),
            ended: HashMap::new(),
            end_hint: HashMap::new(),
            index: TranscriptIndex::new(projects_dir),
            totals: None,
            history_loaded: false,
        }
    }

    pub fn with_limits(mut self, file: impl Into<PathBuf>) -> Tracker {
        self.limits = Some(LimitsReader::new(file));
        self
    }

    /// Read selected models from `dir` (`models/<sid>.json`) to detect model
    /// mismatches. Files of sessions that end are deleted.
    pub fn with_models(mut self, dir: impl Into<PathBuf>) -> Tracker {
        self.models = Some(SelectedModels::new(dir));
        self
    }

    /// Add the opencode sessions that its plugin records in `dir`.
    pub fn with_opencode(mut self, dir: impl Into<PathBuf>) -> Tracker {
        self.opencode = Some(Store::new(dir));
        self
    }

    /// opencode sessions changed since the last snapshot.
    pub fn has_new(&self) -> bool {
        self.opencode.as_ref().is_some_and(Store::has_new)
    }

    /// Delete files about single sessions (selected models, opencode) untouched for a week.
    pub fn sweep(&mut self, now: f64) {
        if let Some(m) = self.models.as_mut() {
            m.sweep(now, FILES_MAX_AGE);
        }
        if let Some(o) = self.opencode.as_mut() {
            o.sweep(now, FILES_MAX_AGE);
        }
    }

    pub fn apply_events(&mut self, events: &[HookEvent]) {
        for ev in events {
            if ev.event == "SessionEnd" {
                self.end_hint.insert(ev.session_id.clone(), ev.ts);
                self.hooks.remove(&ev.session_id);
                continue;
            }
            let Some(state) = state_from_event(ev) else {
                continue;
            };
            let prev = self.hooks.get(&ev.session_id);
            if prev.is_some_and(|p| p.ts > ev.ts) {
                continue; // out of order
            }
            let asking = ev.event == "PermissionRequest"
                && ev
                    .tool
                    .as_deref()
                    .is_some_and(|t| QUESTION_TOOLS.contains(&t));
            // the permission_prompt notification that follows a question keeps it a question
            let still_asking = state == SessionState::NeedsPermission
                && ev.event == "Notification"
                && prev.is_some_and(|p| {
                    p.state == SessionState::WaitingInput && p.detail.as_deref() == Some(QUESTION)
                });
            if still_asking {
                continue; // same question, keep its start time
            }
            if asking {
                self.hooks.insert(
                    ev.session_id.clone(),
                    HookState {
                        state: SessionState::WaitingInput,
                        ts: ev.ts,
                        detail: Some(QUESTION.into()),
                    },
                );
                continue;
            }
            let mut detail = if state == SessionState::NeedsPermission {
                ev.tool.clone()
            } else {
                None
            };
            if let Some(p) = prev
                && state == p.state
                && state == SessionState::NeedsPermission
                && detail.is_none()
            {
                detail = p.detail.clone(); // Notification after PermissionRequest: keep the tool name
            }
            self.hooks.insert(
                ev.session_id.clone(),
                HookState {
                    state,
                    ts: ev.ts,
                    detail,
                },
            );
        }
    }

    pub fn snapshot(&mut self, now: f64) -> ActivitySnapshot {
        let registry = (self.read_registry)(&self.sessions_dir);
        let mut entries: Vec<RegistryEntry> = Vec::with_capacity(registry.len());
        for e in registry {
            // last entry per session id wins, like a dict
            entries.retain(|x| x.session_id != e.session_id);
            entries.push(e);
        }
        let ids: HashSet<String> = entries.iter().map(|e| e.session_id.clone()).collect();
        let mut live = Vec::with_capacity(entries.len());
        let mut dormant = Vec::new();

        for entry in &entries {
            let sid = &entry.session_id;
            let prev_busy = self.tracks.get(sid).is_some_and(|t| t.seen_busy);
            let seen_busy = prev_busy || entry.status.as_deref() == Some("busy");
            let (mut state, sig_ts, mut detail) =
                derive_state(entry, self.hooks.get(sid), seen_busy);
            // a background task still running: Claude continues on its own when it ends
            let bg = self.running_bg_tasks(sid, now);
            if bg > 0 && state == SessionState::WaitingInput && detail.as_deref() != Some(QUESTION)
            {
                state = SessionState::Working;
                detail = Some(format!("{bg} bg task{}", if bg == 1 { "" } else { "s" }));
            }
            let track = self.tracks.entry(sid.clone()).or_insert(Track {
                state,
                since: sig_ts,
                seen_busy,
                entry: None,
            });
            if track.state != state {
                track.state = state;
                track.since = sig_ts.max(track.since);
            }
            track.seen_busy = seen_busy;
            track.entry = Some(entry.clone());
            let since = track.since;
            let (state, is_dormant) = self.after_waiting(state, now - since);
            let s = self.session(entry, state, since, detail);
            if is_dormant {
                dormant.push(s);
            } else {
                live.push(s);
            }
        }

        // sessions that disappeared from the registry -> recent history
        let gone: Vec<String> = self
            .tracks
            .keys()
            .filter(|s| !ids.contains(*s))
            .cloned()
            .collect();
        for sid in gone {
            let track = self.tracks.remove(&sid).expect("listed above");
            self.hooks.remove(&sid);
            if let Some(m) = self.models.as_mut() {
                m.remove(&sid);
            }
            if let Some(e) = track.entry {
                let ended = self.end_hint.remove(&sid).unwrap_or(now);
                let r = self.recent_from(&sid, Some(e.started_at), ended, Some(&e.cwd));
                self.ended.insert(sid, r);
            }
        }

        if !self.history_loaded {
            self.load_history(now, &ids);
            self.history_loaded = true;
        }

        let mut finished = Vec::new();
        if let Some(store) = self.opencode.as_mut() {
            store.read();
        }
        for r in self.records() {
            if !r.is_live() {
                // like transcripts, only sessions in which something happened
                finished.extend((!r.days.is_empty()).then(|| finished_opencode(r)));
                continue;
            }
            let (s, is_dormant) = self.opencode_session(r, now);
            if is_dormant {
                dormant.push(s);
            } else {
                live.push(s);
            }
        }

        let mut recent: Vec<RecentSession> = self
            .ended
            .values()
            .chain(&finished)
            .filter(|r| now - r.ended_at <= self.recent_window)
            .cloned()
            .collect();
        recent.sort_by(|a, b| b.ended_at.total_cmp(&a.ended_at));
        recent.truncate(self.recent_max);
        let last_ended_at = recent.first().map(|r| r.ended_at);
        let totals = self.daily_totals(now, &ids);
        let limits = self.limits.as_mut().and_then(|l| l.read(now));
        ActivitySnapshot::new(now, live, recent, totals, last_ended_at, limits)
            .with_dormant(dormant)
    }

    /// What a session in `state` counts as after `time` in it, and whether it is dormant.
    fn after_waiting(&self, mut state: SessionState, time: f64) -> (SessionState, bool) {
        if state == SessionState::WaitingInput && time > self.idle_threshold {
            state = SessionState::Idle;
        }
        let dormant = self.dormant_after > 0.0
            && matches!(state, SessionState::WaitingInput | SessionState::Idle)
            && time > self.dormant_after;
        (state, dormant)
    }

    /// The opencode sessions as of the last snapshot.
    fn records(&self) -> &[Record] {
        self.opencode.as_ref().map_or(&[], Store::records)
    }

    fn opencode_session(&self, r: &Record, now: f64) -> (Session, bool) {
        let lost = r.background_only && now - r.since > BG_TASK_MAX_AGE;
        let (state, detail) = match r.state {
            SessionState::Working if lost => (SessionState::WaitingInput, None),
            state => (state, r.detail.clone()),
        };
        let (state, dormant) = self.after_waiting(state, now - r.since);
        let project = project_name(&r.cwd);
        let session = Session {
            session_id: r.session_id.clone(),
            harness: Harness::OpenCode,
            pid: r.pid,
            title: r.title.clone().unwrap_or_else(|| project.clone()),
            project,
            cwd: r.cwd.clone(),
            state,
            started_at: r.started_at,
            state_since: r.since,
            last_activity: r.last_reply,
            model: r.model.clone(),
            detail,
            remote: false,
            experiment: false,
            model_mismatch: false,
            selected_model: None,
            usage: r.usage.clone(),
        };
        (session, dormant)
    }

    fn running_bg_tasks(&mut self, sid: &str, now: f64) -> usize {
        self.index.get(sid).map_or(0, |t| {
            t.bg_tasks
                .values()
                .filter(|started| now - **started < BG_TASK_MAX_AGE)
                .count()
        })
    }

    fn session(
        &mut self,
        e: &RegistryEntry,
        state: SessionState,
        since: f64,
        detail: Option<String>,
    ) -> Session {
        let selected = self.models.as_mut().and_then(|m| m.get(&e.session_id));
        let t = self.index.get(&e.session_id);
        let project = project_name(&e.cwd);
        let model_mismatch = mismatch(t.and_then(|t| t.last_model.as_ref()), selected.as_ref());
        Session {
            session_id: e.session_id.clone(),
            harness: Harness::ClaudeCode,
            pid: e.pid,
            title: title(e, t, &project),
            cwd: e.cwd.clone(),
            state,
            started_at: e.started_at,
            state_since: since,
            last_activity: t.and_then(|t| t.last_assistant_ts),
            model: t.and_then(|t| t.model.clone()),
            detail,
            remote: t.is_some_and(|t| t.remote),
            experiment: t.is_some_and(|t| t.experiment),
            model_mismatch,
            selected_model: selected.filter(|_| model_mismatch).map(|(m, _)| m),
            usage: t.map(usage).unwrap_or_default(),
            project,
        }
    }

    fn recent_from(
        &mut self,
        sid: &str,
        started: Option<f64>,
        ended: f64,
        cwd: Option<&str>,
    ) -> RecentSession {
        let t = self.index.get(sid);
        let cwd = cwd
            .map(str::to_string)
            .or_else(|| t.and_then(|t| t.cwd.clone()))
            .unwrap_or_default();
        let mut project = project_name(&cwd);
        if project.is_empty() {
            project = "?".into();
        }
        let title = t
            .and_then(|t| t.title())
            .map_or_else(|| project.clone(), str::to_string);
        let start = started
            .or_else(|| t.and_then(|t| t.first_ts))
            .unwrap_or(ended);
        RecentSession {
            session_id: sid.to_string(),
            harness: Harness::ClaudeCode,
            title,
            project,
            started_at: start,
            ended_at: ended,
            cost_usd: t.map_or(0.0, TranscriptInfo::cost),
        }
    }

    /// Seed recent history from transcripts of sessions that ended before we started.
    fn load_history(&mut self, now: f64, live: &HashSet<String>) {
        let candidates: Vec<(String, f64, f64, Option<String>)> = self
            .index
            .all_since(now - self.recent_window)
            .into_iter()
            .filter(|(sid, t)| !live.contains(sid) && t.last_ts.is_some() && t.first_ts.is_some())
            .filter(|(_, t)| t.cost_state.is_some() || !t.messages.is_empty())
            .map(|(sid, t)| {
                let (mut start, mut end) = (t.first_ts.unwrap(), t.last_ts.unwrap());
                if let Some(cs) = &t.cost_state
                    && let Some(st) = cs.start_time
                {
                    start = st;
                    if let Some(d) = cs.duration {
                        end = end.max(st + d);
                    }
                }
                (sid, start, end, t.cwd.clone())
            })
            .collect();
        for (sid, start, end, cwd) in candidates {
            if self.ended.contains_key(&sid) {
                continue;
            }
            let r = self.recent_from(&sid, Some(start), end, cwd.as_deref());
            self.ended.insert(sid, r);
        }
    }

    /// The sessions of `day`, latest activity first. For the day of `snap` they are the ones counted
    /// in its totals; an earlier day leaves out sessions that were active on that day as well.
    pub fn sessions_of(&mut self, day: NaiveDate, snap: &ActivitySnapshot) -> Vec<DaySession> {
        let start = |day: Option<NaiveDate>| day_start(day.expect("date in range"));
        let (from, to) = (start(Some(day)), start(day.succ_opt()));
        let today = local_date(snap.now);
        let (midnight, tomorrow) = (start(Some(today)), start(today.succ_opt()));
        let dormant = snap.dormant.iter().map(|s| (s, true));
        let live: HashMap<&str, (&Session, bool)> = snap
            .live
            .iter()
            .map(|s| (s, false))
            .chain(dormant)
            .map(|(s, dormant)| (s.session_id.as_str(), (s, dormant)))
            .collect();
        let mut sessions = Vec::new();
        for (sid, t) in self.index.all_since(from) {
            let live = live.get(sid.as_str());
            // like the totals, which count a live session if its transcript was written today
            let counted_today = || {
                let written = live.is_some() && mtime(&t.path).is_some_and(|m| m >= midnight);
                written || active(t, midnight, tomorrow)
            };
            let listed = if day == today {
                counted_today()
            } else {
                active(t, from, to) && !counted_today()
            };
            if !listed {
                continue;
            }
            let project = match (live, &t.cwd) {
                (Some((s, _)), _) => s.project.clone(),
                (None, Some(cwd)) => project_name(cwd),
                (None, None) => "?".into(),
            };
            let title = match live {
                Some((s, _)) => s.title.clone(),
                None => t.title().unwrap_or(&project).to_string(),
            };
            sessions.push(DaySession {
                title,
                project,
                resume_dir: t.resume_dir.clone(),
                state: live.map(|(s, _)| s.state),
                dormant: live.is_some_and(|(_, dormant)| *dormant),
                last_activity: t
                    .last_ts
                    .or(live.map(|(s, _)| s.started_at))
                    .unwrap_or(from),
                cost_usd: t.cost(),
                session_id: sid,
                harness: Harness::ClaudeCode,
            });
        }
        for r in self.records() {
            let on = |day| r.days.contains_key(&day);
            if !on(day) || (day != today && on(today)) {
                continue;
            }
            let live = live.get(r.session_id.as_str());
            let project = project_name(&r.cwd);
            sessions.push(DaySession {
                session_id: r.session_id.clone(),
                harness: Harness::OpenCode,
                title: r.title.clone().unwrap_or_else(|| project.clone()),
                project,
                resume_dir: Some(r.cwd.clone()).filter(|dir| !dir.is_empty()),
                state: live.map(|(s, _)| s.state),
                dormant: live.is_some_and(|(_, dormant)| *dormant),
                last_activity: r.last_reply.unwrap_or(r.updated_at),
                cost_usd: r.usage.cost_usd,
            });
        }
        sessions.sort_by(|a, b| b.last_activity.total_cmp(&a.last_activity));
        sessions
    }

    fn daily_totals(&mut self, now: f64, live: &HashSet<String>) -> DailyTotals {
        let today = local_date(now);
        if let Some((t, at)) = &self.totals
            && t.day == today
            && now - at < self.totals_interval
        {
            return t.clone();
        }
        let midnight = day_start(today);
        let tomorrow = day_start(today.succ_opt().expect("date in range"));
        let mut totals = DailyTotals::new(today);
        for (sid, t) in self.index.all_since(midnight) {
            totals.sessions += u64::from(live.contains(&sid) || active(t, midnight, tomorrow));
            let scale = t.cost_scale();
            for m in t
                .messages
                .values()
                .filter(|m| midnight <= m.ts && m.ts < tomorrow)
            {
                totals.input_tokens += m.input_tokens;
                totals.output_tokens += m.output_tokens;
                totals.cost_usd += m.cost_usd * scale;
            }
            for c in t
                .line_changes
                .iter()
                .filter(|c| midnight <= c.ts && c.ts < tomorrow)
            {
                totals.lines_added += c.added;
                totals.lines_removed += c.removed;
            }
        }
        for u in self.records().iter().filter_map(|r| r.days.get(&today)) {
            totals.sessions += 1;
            totals.input_tokens += u.input_tokens;
            totals.output_tokens += u.output_tokens;
            totals.cost_usd += u.cost_usd;
            totals.lines_added += u.lines_added;
            totals.lines_removed += u.lines_removed;
        }
        self.totals = Some((totals.clone(), now));
        totals
    }
}

fn finished_opencode(r: &Record) -> RecentSession {
    let project = project_name(&r.cwd);
    RecentSession {
        session_id: r.session_id.clone(),
        harness: Harness::OpenCode,
        title: r.title.clone().unwrap_or_else(|| project.clone()),
        project,
        started_at: r.started_at,
        ended_at: r.updated_at,
        cost_usd: r.usage.cost_usd,
    }
}

/// The session got a reply or changed lines from `from` on and before `to`.
fn active(t: &TranscriptInfo, from: f64, to: f64) -> bool {
    let replies = t.messages.values().map(|m| m.ts);
    let mut times = replies.chain(t.line_changes.iter().map(|c| c.ts));
    times.any(|ts| from <= ts && ts < to)
}

fn title(e: &RegistryEntry, t: Option<&TranscriptInfo>, project: &str) -> String {
    if let Some(ct) = t.and_then(|t| t.custom_title.as_deref()) {
        return ct.to_string();
    }
    let source = e.name_source.as_deref();
    if let Some(name) = &e.name
        && source.is_some_and(|s| s != "derived" && s != "auto")
    {
        return name.clone();
    }
    if let Some(ai) = t.and_then(|t| t.ai_title.as_deref()) {
        return ai.to_string();
    }
    // `auto` is a copy of the AI title
    if let Some(name) = &e.name
        && source == Some("auto")
    {
        return name.clone();
    }
    project.to_string()
}

fn usage(t: &TranscriptInfo) -> Usage {
    let (input_tokens, output_tokens) = t.tokens();
    let (lines_added, lines_removed) = t.lines();
    Usage {
        cost_usd: t.cost(),
        input_tokens,
        output_tokens,
        lines_added,
        lines_removed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SessionState as S;
    use serde_json::json;
    use std::cell::RefCell;
    use std::fs;
    use std::rc::Rc;

    fn t0() -> f64 {
        let dt = NaiveDate::from_ymd_opt(2026, 12, 10)
            .unwrap()
            .and_hms_opt(17, 0, 0)
            .unwrap();
        Local.from_local_datetime(&dt).unwrap().timestamp() as f64
    }

    fn entry(sid: &str, status: &str, status_ts: f64) -> RegistryEntry {
        RegistryEntry {
            pid: 1,
            session_id: sid.into(),
            cwd: "/home/u/projects/turzx".into(),
            name: None,
            name_source: None,
            status: Some(status.into()),
            started_at: t0() - 600.0,
            updated_at: status_ts,
            status_updated_at: status_ts,
            proc_start: None,
            kind: Some("interactive".into()),
        }
    }

    fn ev(event: &str, ts: f64, nt: Option<&str>, sid: &str, tool: Option<&str>) -> HookEvent {
        HookEvent {
            ts,
            session_id: sid.into(),
            event: event.into(),
            notification_type: nt.map(Into::into),
            tool: tool.map(Into::into),
        }
    }

    fn hs(state: S, ts: f64) -> HookState {
        HookState {
            state,
            ts,
            detail: None,
        }
    }

    #[test]
    fn derive_state_table() {
        let t = t0();
        let rows: &[(&str, Option<HookState>, bool, S)] = &[
            // busy session: registry busy, no newer attention event -> working
            ("busy", None, true, S::Working),
            (
                "busy",
                Some(hs(S::NeedsPermission, t - 5.0)),
                true,
                S::Working,
            ),
            // permission prompt newer than registry -> needs-permission
            (
                "busy",
                Some(hs(S::NeedsPermission, t + 1.0)),
                true,
                S::NeedsPermission,
            ),
            // registry later flips to idle while waiting: keep the specific hook state
            (
                "idle",
                Some(hs(S::NeedsPermission, t - 1.0)),
                true,
                S::NeedsPermission,
            ),
            // turn finished (Stop) -> waiting-input
            (
                "idle",
                Some(hs(S::WaitingInput, t + 1.0)),
                true,
                S::WaitingInput,
            ),
            // user replies -> working
            ("busy", Some(hs(S::Working, t + 1.0)), true, S::Working),
            // no hooks installed: busy -> idle still means it's the user's turn
            ("idle", None, true, S::WaitingInput),
            // fresh session never seen busy -> idle
            ("idle", None, false, S::Idle),
        ];
        for (status, hook, seen_busy, expected) in rows {
            let (state, _, _) = derive_state(&entry("s1", status, t), hook.as_ref(), *seen_busy);
            assert_eq!(state, *expected, "{status} {hook:?} {seen_busy}");
        }
    }

    #[test]
    fn state_from_event_table() {
        let rows: &[(&str, Option<&str>, Option<S>)] = &[
            ("PermissionRequest", None, Some(S::NeedsPermission)),
            (
                "Notification",
                Some("permission_prompt"),
                Some(S::NeedsPermission),
            ),
            ("Notification", Some("idle_prompt"), Some(S::WaitingInput)),
            (
                "Notification",
                Some("elicitation_dialog"),
                Some(S::WaitingInput),
            ),
            ("Notification", Some("auth_success"), None),
            ("Stop", None, Some(S::WaitingInput)),
            ("UserPromptSubmit", None, Some(S::Working)),
            ("PreToolUse", None, Some(S::Working)),
            ("SessionStart", None, None),
        ];
        for (event, nt, expected) in rows {
            assert_eq!(
                state_from_event(&ev(event, t0(), *nt, "s1", None)),
                *expected,
                "{event} {nt:?}"
            );
        }
    }

    struct Setup {
        tracker: Tracker,
        registry: Rc<RefCell<Vec<RegistryEntry>>>,
        projects: PathBuf,
        _dir: tempfile::TempDir,
    }

    fn setup() -> Setup {
        let dir = tempfile::tempdir().unwrap();
        let projects = dir.path().join("projects");
        fs::create_dir_all(projects.join("-home-u-projects-turzx")).unwrap();
        let registry: Rc<RefCell<Vec<RegistryEntry>>> = Rc::default();
        let r = registry.clone();
        let tracker = Tracker::new(
            dir.path().join("sessions"),
            &projects,
            Box::new(move |_| r.borrow().clone()),
        );
        Setup {
            tracker,
            registry,
            projects,
            _dir: dir,
        }
    }

    #[test]
    fn permission_then_approve_then_stop() {
        let t = t0();
        let mut s = setup();
        s.registry.borrow_mut().push(entry("s1", "busy", t - 10.0));
        assert_eq!(s.tracker.snapshot(t).live[0].state, S::Working);

        s.tracker
            .apply_events(&[ev("PermissionRequest", t + 0.5, None, "s1", Some("Bash"))]);
        let snap = s.tracker.snapshot(t + 1.0);
        let sess = &snap.live[0];
        assert_eq!(
            (sess.state, sess.detail.as_deref()),
            (S::NeedsPermission, Some("Bash"))
        );
        assert!((sess.elapsed(t + 1.0) - 0.5).abs() < 1e-9);

        s.tracker
            .apply_events(&[ev("PreToolUse", t + 4.0, None, "s1", None)]);
        let snap = s.tracker.snapshot(t + 5.0);
        assert_eq!(snap.live[0].state, S::Working);
        assert!(snap.attention().is_empty());

        s.tracker
            .apply_events(&[ev("Stop", t + 8.0, None, "s1", None)]);
        s.registry.borrow_mut()[0] = entry("s1", "idle", t + 8.1);
        let snap = s.tracker.snapshot(t + 9.0);
        assert_eq!(snap.live[0].state, S::WaitingInput);
        assert_eq!(snap.attention().len(), 1);

        s.tracker
            .apply_events(&[ev("UserPromptSubmit", t + 19.0, None, "s1", None)]);
        assert_eq!(s.tracker.snapshot(t + 20.0).live[0].state, S::Working);
    }

    #[test]
    fn long_wait_becomes_dormant_and_activity_wakes_it() {
        let t = t0();
        let h = 3600.0;
        let mut s = setup();
        s.registry.borrow_mut().extend([
            entry("idle", "busy", t - 10.0),
            entry("perm", "busy", t - 10.0),
        ]);
        s.tracker.snapshot(t);
        s.tracker.apply_events(&[
            ev("Stop", t, None, "idle", None),
            ev("PermissionRequest", t, None, "perm", Some("Bash")),
        ]);
        s.registry.borrow_mut()[0] = entry("idle", "idle", t + 0.1);

        // still within the threshold: a normal card
        let snap = s.tracker.snapshot(t + h - 1.0);
        assert_eq!(snap.live.len(), 2);
        assert!(snap.dormant.is_empty());

        // past it: only the waiting session goes dormant, out of the attention count
        let snap = s.tracker.snapshot(t + 4.0 * h);
        let ids = |v: &[crate::model::Session]| {
            v.iter().map(|x| x.session_id.clone()).collect::<Vec<_>>()
        };
        assert_eq!(ids(&snap.dormant), ["idle"]);
        assert_eq!(ids(&snap.live), ["perm"]);
        assert_eq!(snap.attention().len(), 1);

        // a new prompt brings it back
        s.tracker.apply_events(&[ev(
            "UserPromptSubmit",
            t + 4.0 * h + 1.0,
            None,
            "idle",
            None,
        )]);
        let snap = s.tracker.snapshot(t + 4.0 * h + 2.0);
        assert!(snap.dormant.is_empty());
        assert!(
            snap.live
                .iter()
                .any(|x| x.session_id == "idle" && x.state == S::Working)
        );

        // dormant again later, then its process exits -> recent history
        s.tracker
            .apply_events(&[ev("Stop", t + 4.0 * h + 3.0, None, "idle", None)]);
        let later = t + 6.0 * h;
        assert_eq!(ids(&s.tracker.snapshot(later).dormant), ["idle"]);
        s.registry.borrow_mut().remove(0);
        let snap = s.tracker.snapshot(later + 1.0);
        assert!(snap.dormant.is_empty());
        assert!(snap.recent.iter().any(|r| r.session_id == "idle"));
    }

    #[test]
    fn dormant_after_zero_disables() {
        let t = t0();
        let mut s = setup();
        s.tracker.dormant_after = 0.0;
        s.registry.borrow_mut().push(entry("s1", "idle", t));
        let snap = s.tracker.snapshot(t + 48.0 * 3600.0);
        assert!(snap.dormant.is_empty());
        assert_eq!(snap.live.len(), 1);
    }

    #[test]
    fn ask_user_question_is_your_turn() {
        let t = t0();
        let mut s = setup();
        s.registry.borrow_mut().push(entry("s1", "busy", t - 10.0));
        s.tracker.apply_events(&[
            ev("PreToolUse", t, None, "s1", Some("AskUserQuestion")),
            ev(
                "PermissionRequest",
                t + 0.1,
                None,
                "s1",
                Some("AskUserQuestion"),
            ),
            ev(
                "Notification",
                t + 6.0,
                Some("permission_prompt"),
                "s1",
                None,
            ),
        ]);
        s.registry.borrow_mut()[0] = entry("s1", "waiting", t + 0.2);
        let snap = s.tracker.snapshot(t + 7.0);
        let sess = &snap.live[0];
        assert_eq!(
            (sess.state, sess.detail.as_deref()),
            (S::WaitingInput, Some(QUESTION))
        );
        assert!((sess.elapsed(t + 7.0) - 6.9).abs() < 1e-6); // waiting since the question

        // a real permission prompt afterwards is PERMISSION again
        s.tracker.apply_events(&[
            ev("PreToolUse", t + 10.0, None, "s1", Some("Bash")),
            ev("PermissionRequest", t + 10.1, None, "s1", Some("Bash")),
            ev(
                "Notification",
                t + 16.0,
                Some("permission_prompt"),
                "s1",
                None,
            ),
        ]);
        let snap = s.tracker.snapshot(t + 17.0);
        assert_eq!(
            (snap.live[0].state, snap.live[0].detail.as_deref()),
            (S::NeedsPermission, Some("Bash"))
        );
    }

    #[test]
    fn remote_control_flag_reaches_live_session() {
        let t = t0();
        let mut s = setup();
        let bridge =
            json!({"type": "bridge-session", "bridgeSessionId": "cse_1", "sessionId": "s1"});
        fs::write(
            s.projects.join("-home-u-projects-turzx/s1.jsonl"),
            format!("{bridge}\n"),
        )
        .unwrap();
        s.registry.borrow_mut().extend([
            entry("s1", "busy", t),
            entry("s2", "busy", t), // no transcript
        ]);
        let snap = s.tracker.snapshot(t + 1.0);
        let remote = |sid: &str| {
            snap.live
                .iter()
                .find(|x| x.session_id == sid)
                .unwrap()
                .remote
        };
        assert!(remote("s1"));
        assert!(!remote("s2"));
    }

    #[test]
    fn experiment_and_model_mismatch_reach_live_session() {
        let t = t0();
        let mut s = setup();
        let models = s._dir.path().join("models");
        fs::create_dir_all(&models).unwrap();
        s.tracker = s.tracker.with_models(&models);
        let iso = |at: f64| {
            chrono::DateTime::from_timestamp(at as i64, 0)
                .unwrap()
                .to_rfc3339()
        };
        let reply = |sid: &str, model: &str| {
            let latch = json!({"type": "atis-latch", "atis": "SECRET0atis0id00", "sessionId": sid});
            let msg = json!({"type": "assistant", "timestamp": iso(t),
                             "message": {"id": sid, "model": model, "content": []}});
            fs::write(
                s.projects
                    .join(format!("-home-u-projects-turzx/{sid}.jsonl")),
                format!("{latch}\n{msg}\n"),
            )
            .unwrap();
        };
        reply("s1", "claude-sonnet-5-5");
        reply("s2", "claude-opus-5-5");
        let selected = format!(r#"{{"model":"claude-opus-5-5[1m]","since":{}}}"#, t - 60.0);
        fs::write(models.join("s1.json"), &selected).unwrap();
        fs::write(models.join("s2.json"), &selected).unwrap();
        s.registry.borrow_mut().extend([
            entry("s1", "busy", t),
            entry("s2", "busy", t),
            entry("s3", "busy", t), // no transcript, no model file
            entry("s4", "busy", t),
        ]);
        // s4 switched models after its newest reply
        reply("s4", "claude-sonnet-5-5");
        let switched = format!(r#"{{"model":"claude-opus-5-5","since":{}}}"#, t + 0.5);
        fs::write(models.join("s4.json"), switched).unwrap();
        let snap = s.tracker.snapshot(t + 1.0);
        let flags = |sid: &str| {
            let x = snap.live.iter().find(|x| x.session_id == sid).unwrap();
            (x.experiment, x.model_mismatch, x.selected_model.as_deref())
        };
        assert_eq!(flags("s1"), (true, true, Some("claude-opus-5-5[1m]")));
        assert_eq!(flags("s2"), (true, false, None));
        assert_eq!(flags("s3"), (false, false, None));
        assert_eq!(flags("s4"), (true, false, None));
        let s1 = snap.live.iter().find(|x| x.session_id == "s1").unwrap();
        assert_eq!(s1.model.as_deref(), Some("claude-sonnet-5-5"));
        let dump = serde_json::to_string(&snap).unwrap();
        assert!(!dump.contains("SECRET0atis0id00"));

        // s1 ends: its model file goes; an old orphan is swept
        s.registry.borrow_mut().retain(|e| e.session_id != "s1");
        s.tracker.snapshot(t + 2.0);
        assert!(!models.join("s1.json").exists() && models.join("s2.json").exists());
        s.tracker.sweep(wall_clock() + 8.0 * 24.0 * 3600.0);
        assert!(!models.join("s2.json").exists());
    }

    #[test]
    fn running_background_task_keeps_session_working() {
        use std::io::Write;
        let t = t0();
        let mut s = setup();
        let path = s.projects.join("-home-u-projects-turzx/s1.jsonl");
        let ts = chrono::DateTime::from_timestamp(t as i64, 0)
            .unwrap()
            .to_rfc3339();
        let started = json!({"type": "user", "timestamp": ts, "toolUseResult": {"stdout": "", "backgroundTaskId": "b1"}});
        fs::write(&path, format!("{started}\n")).unwrap();
        s.registry.borrow_mut().push(entry("s1", "idle", t + 2.0));
        s.tracker
            .apply_events(&[ev("Stop", t + 2.0, None, "s1", None)]);
        let snap = s.tracker.snapshot(t + 3.0);
        assert_eq!(
            (snap.live[0].state, snap.live[0].detail.as_deref()),
            (S::Working, Some("1 bg task"))
        );
        assert!(snap.attention().is_empty());

        let done = json!({"type": "user", "timestamp": ts,
                          "message": {"content": "<task-notification>\n<task-id>b1</task-id>\n<status>completed</status>\n</task-notification>"}});
        fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(format!("{done}\n").as_bytes())
            .unwrap();
        let snap = s.tracker.snapshot(t + 4.0);
        assert_eq!(
            (snap.live[0].state, snap.live[0].detail.as_deref()),
            (S::WaitingInput, None)
        );
        // a task whose notification never came stops counting after BG_TASK_MAX_AGE
        let mut s2 = setup();
        s2.tracker.dormant_after = 0.0;
        fs::write(
            s2.projects.join("-home-u-projects-turzx/s1.jsonl"),
            format!("{started}\n"),
        )
        .unwrap();
        s2.registry.borrow_mut().push(entry("s1", "idle", t + 2.0));
        s2.tracker
            .apply_events(&[ev("Stop", t + 2.0, None, "s1", None)]);
        assert_eq!(
            s2.tracker.snapshot(t + BG_TASK_MAX_AGE + 1.0).live[0].detail,
            None
        );
    }

    #[test]
    fn long_wait_becomes_idle() {
        let t = t0();
        let mut s = setup();
        s.registry.borrow_mut().push(entry("s1", "idle", t));
        s.tracker.apply_events(&[ev("Stop", t, None, "s1", None)]);
        assert_eq!(s.tracker.snapshot(t).live[0].state, S::WaitingInput);
        let snap = s.tracker.snapshot(t + 31.0 * 60.0);
        assert_eq!(snap.live[0].state, S::Idle);
        assert!(snap.attention().is_empty());
    }

    #[test]
    fn two_blocked_sessions_ordered() {
        let t = t0();
        let mut s = setup();
        s.registry
            .borrow_mut()
            .extend([entry("a", "idle", t - 1.0), entry("b", "busy", t - 1.0)]);
        s.tracker.apply_events(&[
            ev("Stop", t, None, "a", None),
            ev("Notification", t, Some("permission_prompt"), "b", None),
        ]);
        let snap = s.tracker.snapshot(t);
        let got: Vec<(&str, S)> = snap
            .live
            .iter()
            .map(|x| (x.session_id.as_str(), x.state))
            .collect();
        assert_eq!(got, [("b", S::NeedsPermission), ("a", S::WaitingInput)]);
        assert_eq!(snap.attention().len(), 2);
    }

    #[test]
    fn ended_session_moves_to_recent_with_title_and_cost() {
        let t = t0();
        let mut s = setup();
        fs::write(
            s.projects.join("-home-u-projects-turzx/s1.jsonl"),
            format!(
                "{}\n{}\n",
                json!({"type": "ai-title", "aiTitle": "Checkout API refactor"}),
                json!({"type": "cost-state", "totalCostUSD": 0.97, "totalLinesAdded": 2, "totalLinesRemoved": 0})
            ),
        )
        .unwrap();
        s.registry.borrow_mut().push(entry("s1", "busy", t));
        let snap = s.tracker.snapshot(t);
        assert_eq!(snap.live[0].title, "Checkout API refactor");
        assert_eq!(snap.live[0].project, "turzx");

        s.registry.borrow_mut().clear();
        let snap = s.tracker.snapshot(t + 60.0);
        assert!(snap.live.is_empty());
        let r = &snap.recent[0];
        assert_eq!(
            (r.title.as_str(), r.cost_usd, r.ended_at),
            ("Checkout API refactor", 0.97, t + 60.0)
        );
        assert!((r.duration() - 660.0).abs() < 1e-6);
    }

    #[test]
    fn title_preference() {
        let t = t0();
        let mut s = setup();
        let mut e = entry("s1", "busy", t);
        e.name = Some("turzx-88".into());
        e.name_source = Some("derived".into());
        s.registry.borrow_mut().push(e.clone());
        assert_eq!(s.tracker.snapshot(t).live[0].title, "turzx"); // placeholder name -> project
        e.name = Some("My custom name".into());
        e.name_source = Some("user".into());
        s.registry.borrow_mut()[0] = e.clone();
        assert_eq!(s.tracker.snapshot(t).live[0].title, "My custom name");
        e.name = Some("Old AI title".into());
        e.name_source = Some("auto".into());
        s.registry.borrow_mut()[0] = e;
        assert_eq!(s.tracker.snapshot(t).live[0].title, "Old AI title");
        let ai = json!({"type": "ai-title", "aiTitle": "New AI title"});
        fs::write(
            s.projects.join("-home-u-projects-turzx/s1.jsonl"),
            format!("{ai}\n"),
        )
        .unwrap();
        assert_eq!(s.tracker.snapshot(t).live[0].title, "New AI title");
    }

    fn assistant(mid: &str, ts: &str, out: u64, cwd: &str) -> String {
        format!(
            "{}\n",
            json!({"type": "assistant", "timestamp": ts, "cwd": cwd,
                   "message": {"id": mid, "model": "claude-opus-5-5",
                               "usage": {"input_tokens": 100, "output_tokens": out}}})
        )
    }

    fn local_iso(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> (String, f64) {
        let dt = Local
            .from_local_datetime(
                &NaiveDate::from_ymd_opt(y, mo, d)
                    .unwrap()
                    .and_hms_opt(h, mi, 0)
                    .unwrap(),
            )
            .unwrap();
        (dt.to_rfc3339(), dt.timestamp() as f64)
    }

    #[test]
    fn daily_totals_and_midnight_rollover() {
        let mut s = setup();
        let (day1, day1_ts) = local_iso(2026, 12, 10, 23, 50);
        let (day2, day2_ts) = local_iso(2026, 12, 11, 0, 5);
        let p = s.projects.join("-home-u-projects-turzx/s9.jsonl");
        let cwd = "/home/u/projects/turzx";
        fs::write(
            &p,
            [
                assistant("m1", &day1, 1000, cwd),
                assistant("m2", &day2, 10, cwd),
                format!(
                    "{}\n",
                    json!({"type": "user", "timestamp": day1,
                           "toolUseResult": {"type": "update", "structuredPatch": [{"lines": ["+a", "+b", "-c"]}]}})
                ),
            ]
            .concat(),
        )
        .unwrap();
        let t = s.tracker.snapshot(day1_ts + 60.0).totals;
        assert_eq!(
            (
                t.day.to_string().as_str(),
                t.sessions,
                t.input_tokens,
                t.output_tokens
            ),
            ("2026-12-10", 1, 100, 1000)
        );
        assert_eq!((t.lines_added, t.lines_removed), (2, 1));
        assert!((t.cost_usd - (100.0 * 4.0 + 1000.0 * 20.0) / 1e6).abs() < 1e-12);

        // the file was appended to after midnight
        let ft = std::time::UNIX_EPOCH + std::time::Duration::from_secs_f64(day2_ts);
        fs::File::options()
            .write(true)
            .open(&p)
            .unwrap()
            .set_modified(ft)
            .unwrap();
        let t = s.tracker.snapshot(day2_ts + 60.0).totals;
        assert_eq!(
            (
                t.day.to_string().as_str(),
                t.sessions,
                t.output_tokens,
                t.lines_added
            ),
            ("2026-12-11", 1, 10, 0)
        );
    }

    #[test]
    fn sessions_of_a_day_match_the_totals() {
        let mut s = setup();
        let write = |sid: &str, times: &[(u32, u32, u32)]| {
            let mut last = 0.0;
            let lines = times.iter().map(|(d, h, mi)| {
                let (iso, ts) = local_iso(2026, 12, *d, *h, *mi);
                last = ts;
                assistant(&iso, &iso, 1, "/home/u/projects/turzx")
            });
            let lines: String = lines.collect();
            let p = s
                .projects
                .join(format!("-home-u-projects-turzx/{sid}.jsonl"));
            fs::write(&p, lines).unwrap();
            let modified = std::time::UNIX_EPOCH + std::time::Duration::from_secs_f64(last);
            let f = fs::File::options().write(true).open(&p).unwrap();
            f.set_modified(modified).unwrap();
        };
        write("done", &[(11, 9, 0)]);
        write("late", &[(10, 23, 50), (11, 0, 10)]);
        write("busy", &[(11, 11, 0)]);
        write("sleepy", &[(11, 8, 0)]);
        write("before", &[(10, 15, 0)]);
        write("asleep-since-before", &[(10, 14, 0)]);
        write("long-ago", &[(9, 12, 0)]);
        let (_, now) = local_iso(2026, 12, 11, 12, 0);
        s.registry.borrow_mut().extend([
            entry("busy", "busy", now - 60.0),
            entry("sleepy", "idle", now - 4.0 * 3600.0),
            entry("asleep-since-before", "idle", now - 22.0 * 3600.0),
        ]);
        let snap = s.tracker.snapshot(now);
        let today = local_date(now);
        let list = s.tracker.sessions_of(today, &snap);
        let rows: Vec<_> = list
            .iter()
            .map(|r| (r.session_id.as_str(), r.state, r.dormant))
            .collect();
        assert_eq!(
            rows,
            [
                ("busy", Some(S::Working), false),
                ("done", None, false),
                ("sleepy", Some(S::Idle), true),
                ("late", None, false),
            ]
        );
        assert_eq!(snap.totals.sessions, 4);
        assert_eq!(list[1].project, "turzx");
        let dir = list[1].resume_dir.as_deref();
        assert_eq!(dir, Some("/home/u/projects/turzx"));

        let yesterday = s.tracker.sessions_of(today.pred_opt().unwrap(), &snap);
        let rows: Vec<_> = yesterday
            .iter()
            .map(|r| (r.session_id.as_str(), r.state))
            .collect();
        assert_eq!(
            rows,
            [("before", None), ("asleep-since-before", Some(S::Idle))]
        );
    }

    #[test]
    fn history_seeded_from_transcripts_on_start() {
        let t = t0();
        let mut s = setup();
        let ts = Local
            .timestamp_opt((t - 3600.0) as i64, 0)
            .unwrap()
            .to_rfc3339();
        fs::write(
            s.projects.join("-home-u-projects-turzx/old.jsonl"),
            assistant("m1", &ts, 5, "/home/u/projects/ops"),
        )
        .unwrap();
        let snap = s.tracker.snapshot(t);
        let got: Vec<(&str, &str)> = snap
            .recent
            .iter()
            .map(|r| (r.session_id.as_str(), r.project.as_str()))
            .collect();
        assert_eq!(got, [("old", "ops")]);
    }

    #[test]
    fn history_uses_cost_state_times() {
        let t = t0();
        let mut s = setup();
        let ts = Local
            .timestamp_opt((t - 3600.0) as i64, 0)
            .unwrap()
            .to_rfc3339();
        let start_ms = ((t - 3700.0) * 1000.0) as i64;
        fs::write(
            s.projects.join("-home-u-projects-turzx/old.jsonl"),
            assistant("m1", &ts, 5, "/home/u/projects/turzx")
                + &format!("{}\n", json!({"type": "cost-state", "totalCostUSD": 0.2, "startTime": start_ms, "totalDuration": 136_000})),
        )
        .unwrap();
        let r = &s.tracker.snapshot(t).recent[0];
        assert!((r.started_at - (t - 3700.0)).abs() < 1e-6);
        assert!((r.duration() - 136.0).abs() <= 1.0);
        // today's totals use the exact cost too
        let totals = s.tracker.snapshot(t).totals;
        assert!((totals.cost_usd - 0.2).abs() < 1e-9);
    }

    mod opencode {
        use super::*;
        use crate::opencode::store::tests::{file, save};
        use serde_json::Value;

        fn with_opencode() -> (Setup, PathBuf) {
            let mut s = setup();
            let dir = s._dir.path().join("opencode");
            s.tracker = s.tracker.with_opencode(&dir);
            (s, dir)
        }

        fn used(cost: f64) -> Value {
            json!({"cost_usd": cost, "input_tokens": 100, "output_tokens": 10,
                   "lines_added": 3, "lines_removed": 1})
        }

        #[test]
        fn joins_claude_code_sessions_and_attention_comes_first() {
            let t = t0();
            let (mut s, dir) = with_opencode();
            s.registry.borrow_mut().push(entry("s1", "busy", t - 10.0));
            assert_eq!(s.tracker.snapshot(t).live.len(), 1);
            let mut v = file("ses_1", "needs-permission", t - 60.0);
            v["detail"] = json!("shell");
            save(&dir, &v);
            assert!(s.tracker.has_new());
            let snap = s.tracker.snapshot(t);
            let first = &snap.live[0];
            assert_eq!(
                (first.harness, first.state),
                (Harness::OpenCode, S::NeedsPermission)
            );
            assert_eq!(
                (first.project.as_str(), first.detail.as_deref()),
                ("shop", Some("shell"))
            );
            assert_eq!(snap.live[1].harness, Harness::ClaudeCode);
            assert_eq!(snap.attention().len(), 1);
        }

        #[test]
        fn waiting_becomes_idle_then_dormant_but_a_prompt_never_does() {
            let t = t0();
            let (mut s, dir) = with_opencode();
            save(&dir, &file("ses_wait", "waiting-input", t));
            save(&dir, &file("ses_perm", "needs-permission", t));
            let mut state = |minutes: f64| {
                let snap = s.tracker.snapshot(t + minutes * 60.0);
                let all = snap.live.iter().chain(&snap.dormant);
                let wait = all
                    .clone()
                    .find(|s| s.session_id == "ses_wait")
                    .unwrap()
                    .state;
                (snap.live.len(), wait)
            };
            assert_eq!(state(1.0), (2, S::WaitingInput));
            assert_eq!(state(31.0), (2, S::Idle));
            assert_eq!(state(61.0), (1, S::Idle));
        }

        #[test]
        fn background_tasks_count_for_twelve_hours() {
            let t = t0();
            let (mut s, dir) = with_opencode();
            s.tracker.dormant_after = 0.0;
            let mut v = file("ses_1", "working", t);
            v["background_only"] = json!(true);
            v["detail"] = json!("1 bg task");
            save(&dir, &v);
            assert_eq!(s.tracker.snapshot(t + 3600.0).live[0].state, S::Working);
            let lost = &s.tracker.snapshot(t + 13.0 * 3600.0).live[0];
            assert_eq!((lost.state, &lost.detail), (S::Idle, &None));
        }

        #[test]
        fn a_dead_server_or_an_archived_session_is_finished() {
            let t = t0();
            let (mut s, dir) = with_opencode();
            let day = local_date(t).to_string();
            for (id, key, value) in [
                ("ses_dead", "pid", json!(i32::MAX)),
                ("ses_archived", "ended", json!(true)),
            ] {
                let mut v = file(id, "working", t - 60.0);
                v[key] = value;
                v["days"][&day] = used(0.5);
                save(&dir, &v);
            }
            // nothing ever happened in this one
            let mut v = file("ses_empty", "idle", t - 60.0);
            v["ended"] = json!(true);
            save(&dir, &v);
            let snap = s.tracker.snapshot(t);
            assert!(snap.live.is_empty() && snap.dormant.is_empty());
            assert_eq!(snap.recent.len(), 2);
            assert_eq!(snap.last_ended_at, Some(t - 60.0));
            assert_eq!(snap.totals.sessions, 2);
        }

        #[test]
        fn totals_and_days_include_both_and_split_by_day() {
            let t = t0();
            let (mut s, dir) = with_opencode();
            let (iso, _) = local_iso(2026, 12, 10, 16, 0);
            let transcript = s.projects.join("-home-u-projects-turzx/s1.jsonl");
            fs::write(
                transcript,
                assistant("m1", &iso, 7, "/home/u/projects/turzx"),
            )
            .unwrap();
            let (today, yesterday) = (local_date(t), local_date(t).pred_opt().unwrap());
            let mut v = file("ses_both", "waiting-input", t - 60.0);
            v["usage"] = used(2.1);
            v["days"] = json!({today.to_string(): used(0.1), yesterday.to_string(): used(1.0)});
            save(&dir, &v);
            let mut v = file("ses_before", "waiting-input", t - 90_000.0);
            v["ended"] = json!(true);
            v["days"] = json!({yesterday.to_string(): used(1.0)});
            save(&dir, &v);

            let snap = s.tracker.snapshot(t);
            let session = snap.live.iter().find(|s| s.session_id == "ses_both");
            assert_eq!(session.unwrap().usage.cost_usd, 2.1);
            assert_eq!((snap.totals.sessions, snap.totals.lines_added), (2, 3));
            assert_eq!(snap.totals.output_tokens, 7 + 10);

            let mut ids = |day| -> Vec<String> {
                let list = s.tracker.sessions_of(day, &snap);
                list.into_iter().map(|s| s.session_id).collect()
            };
            assert_eq!(ids(today), ["ses_both", "s1"]);
            assert_eq!(ids(yesterday), ["ses_before"]);
            let list = s.tracker.sessions_of(today, &snap);
            assert_eq!(list[0].harness, Harness::OpenCode);
            assert_eq!(list[0].resume_dir.as_deref(), Some("/home/u/shop"));
            assert_eq!(list[0].state, Some(S::WaitingInput));
        }
    }
}
