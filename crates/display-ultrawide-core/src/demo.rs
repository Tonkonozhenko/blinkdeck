//! Sample activity for the reference screens: `render --demo` and the image tests.

use chrono::{Local, NaiveDate, TimeZone};
use claude_activity::model::{
    ActivitySnapshot, DailyTotals, DaySession, Harness, LimitWindow, PlanLimits, RecentSession,
    Session, SessionState, Usage,
};

use crate::view::{Days, Interaction, View};
use display_config::Config;

const MIN: f64 = 60.0;
const HOUR: f64 = 3600.0;

const OPUS: &str = "claude-opus-5-6";
const SONNET: &str = "claude-sonnet-5-6";
const HAIKU: &str = "claude-haiku-5-5";
const FABLE: &str = "claude-fable-5-2";

/// Names of the reference screens.
pub const SCREENS: [&str; 7] = [
    "permission",
    "attention",
    "calm",
    "many",
    "empty",
    "idle",
    "sessions",
];

/// Local time on Friday, 25 December 2026.
fn at(hour: u32, minute: u32) -> f64 {
    let day = NaiveDate::from_ymd_opt(2026, 12, 25).expect("valid date");
    let time = day.and_hms_opt(hour, minute, 0).expect("valid time");
    let time = Local.from_local_datetime(&time).earliest();
    time.expect("no clock change on this day").timestamp() as f64
}

/// Tokens, cost, lines added, lines removed.
type Used = (u64, f64, u64, u64);

/// `minutes` is what the tile shows: waiting time, or running time for a working session.
fn session(
    now: f64,
    state: SessionState,
    title: &str,
    project: &str,
    model: &str,
    minutes: f64,
    (tokens, cost_usd, lines_added, lines_removed): Used,
) -> Session {
    let since = now - minutes * MIN;
    let working = state == SessionState::Working;
    Session {
        // unique, and without the title, which privacy mode hides
        session_id: format!("{project}-{}", title.len()),
        harness: Harness::ClaudeCode,
        pid: 1,
        title: title.into(),
        project: project.into(),
        cwd: format!("/home/u/projects/{project}"),
        state,
        started_at: if working { since } else { since - HOUR },
        state_since: since,
        last_activity: None,
        model: Some(model.into()),
        detail: None,
        remote: false,
        experiment: false,
        model_mismatch: false,
        selected_model: None,
        usage: Usage {
            cost_usd,
            input_tokens: tokens,
            output_tokens: 0,
            lines_added,
            lines_removed,
        },
    }
}

fn finished(title: &str, project: &str, ended_at: f64, minutes: f64, cost: f64) -> RecentSession {
    RecentSession {
        session_id: title.into(),
        harness: Harness::ClaudeCode,
        title: title.into(),
        project: project.into(),
        started_at: ended_at - minutes * MIN,
        ended_at,
        cost_usd: cost,
    }
}

/// The sessions behind the screen `sessions`.
pub fn days(with_yesterday: bool) -> Days {
    let day = |title: &str, project: &str, last_activity, cost_usd| DaySession {
        session_id: "7f3c2a10-5b7e-4c55-9d0e-3f1f6a2b9c84".into(),
        harness: Harness::ClaudeCode,
        title: title.into(),
        project: project.into(),
        resume_dir: Some(format!("/home/u/projects/{project}")),
        state: None,
        dormant: false,
        last_activity,
        cost_usd,
    };
    let snap = snapshot("sessions");
    let live = snap.live.iter().map(|s| (s, false));
    let live = live.chain(snap.dormant.iter().map(|s| (s, true)));
    let mut today: Vec<DaySession> = live
        .map(|(s, dormant)| DaySession {
            state: Some(s.state),
            dormant,
            ..day(
                &s.title,
                &s.project,
                if dormant { s.state_since } else { snap.now },
                s.usage.cost_usd,
            )
        })
        .collect();
    today.extend([
        day("Rename the API clients", "billing-api", at(14, 10), 1.90),
        day("Update the colour tokens", "web-shop", at(13, 22), 0.55),
        day("Investigate slow start-up", "media-sync", at(12, 48), 3.20),
        day("Pin the base image", "report-tool", at(11, 30), 0.21),
        day("Sort the changelog", "docs-site", at(10, 5), 0.12),
    ]);
    today.sort_by(|a, b| b.last_activity.total_cmp(&a.last_activity));
    let before = |hour, minute| at(hour, minute) - 24.0 * HOUR;
    let yesterday = vec![
        day("Cache the search results", "web-shop", before(18, 40), 2.75),
        day("Explain the billing job", "etl-jobs", before(16, 5), 0.34),
        day("Add a health check", "auth-portal", before(11, 52), 1.12),
    ];
    let mut days = Days {
        today,
        yesterday: with_yesterday.then_some(yesterday),
    };
    // sessions are told apart by their id
    let all = days
        .today
        .iter_mut()
        .chain(days.yesterday.iter_mut().flatten());
    for (i, s) in all.enumerate() {
        s.session_id.replace_range(..2, &format!("{i:02}"));
    }
    days
}

/// One of [`SCREENS`] as a view.
pub fn view(screen: &str, cfg: &Config) -> View {
    let snap = snapshot(screen);
    let interaction = Interaction {
        days: (screen == "sessions").then(|| days(false)),
        ..Interaction::default()
    };
    View::with(&snap, &interaction, snap.now, None, cfg)
}

/// The live sessions of the screens, in display order.
fn sessions(now: f64) -> Vec<Session> {
    use SessionState::*;
    let s = |state, title, project, model, minutes, used| {
        session(now, state, title, project, model, minutes, used)
    };
    let mut all = vec![
        s(
            NeedsPermission,
            "Add retry to the upload queue",
            "media-sync",
            OPUS,
            2.0,
            (312_000, 4.85, 348, 91),
        ),
        s(
            WaitingInput,
            "Review the invoice export",
            "billing-api",
            SONNET,
            6.0,
            (96_000, 0.72, 57, 12),
        ),
        s(
            WaitingInput,
            "Choose a cache strategy",
            "web-shop",
            FABLE,
            1.0,
            (140_000, 3.10, 0, 0),
        ),
        s(
            Working,
            "Draft the release notes",
            "docs-site",
            FABLE,
            3.0,
            (22_000, 0.40, 31, 4),
        ),
        s(
            Working,
            "Fix flaky date parsing",
            "report-tool",
            OPUS,
            8.0,
            (51_000, 0.90, 12, 3),
        ),
        s(
            Working,
            "Migrate the login form",
            "auth-portal",
            "claude-sonnet-5-5",
            12.0,
            (118_000, 1.08, 140, 62),
        ),
        s(
            Working,
            "Split the settings page into tabs",
            "web-shop",
            OPUS,
            24.0,
            (428_000, 6.12, 506, 233),
        ),
        s(
            Working,
            "Speed up the integration tests",
            "billing-api",
            HAIKU,
            41.0,
            (77_000, 0.31, 64, 80),
        ),
        s(
            Idle,
            "Tidy up the build scripts",
            "media-sync",
            SONNET,
            18.0,
            (60_000, 0.44, 20, 75),
        ),
    ];
    all[0].detail = Some("Bash".into());
    all[0].remote = true;
    all[2].detail = Some("question".into());
    all[5].model_mismatch = true;
    all[5].selected_model = Some("claude-opus-5-5".into());
    all[5].remote = true;
    all[6].experiment = true;
    all[7].detail = Some("2 bg tasks".into());
    all
}

/// The sample snapshot of one of [`SCREENS`].
pub fn snapshot(screen: &str) -> ActivitySnapshot {
    let now = if screen == "idle" {
        at(22, 47)
    } else {
        at(14, 32)
    };
    let mut live = sessions(now);
    let mut keep = |titles: &[&str]| live.retain(|s| titles.iter().any(|t| s.title.contains(t)));
    let mut recent = Vec::new();
    // percent used and minutes to the reset of the 5-hour window, percent of the week
    let (mut five_hours, mut week) = ((42.0, 130.0), 63.0);
    let mut dormant = 0;
    match screen {
        "permission" => {
            keep(&["upload", "settings", "integration", "build"]);
        }
        "attention" => {
            keep(&["upload", "invoice", "cache", "login", "settings", "integ"]);
            (five_hours, week) = ((71.0, 130.0), 85.0);
        }
        "calm" | "sessions" => {
            keep(&["release", "settings"]);
            five_hours = (18.0, 245.0);
            dormant = 2;
        }
        "many" => {
            // eleven sessions, two of them waiting
            keep(&[
                "upload", "invoice", "release", "flaky", "login", "settings", "integ", "build",
            ]);
            for (title, minutes) in [("Bump the linters", 19.0), ("Trim the logs", 21.0)] {
                let used = (9_000, 0.05, 2, 2);
                let state = SessionState::Idle;
                let s = session(now, state, title, "report-tool", HAIKU, minutes, used);
                live.push(s);
            }
            let (title, used) = ("Compare the parsers", (15_000, 0.12, 0, 0));
            let state = SessionState::Idle;
            live.push(session(now, state, title, "report-tool", HAIKU, 25.0, used));
            (five_hours, week) = ((88.0, 35.0), 85.0);
            dormant = 2;
        }
        "empty" => {
            live.clear();
            recent = vec![finished(
                "Fix flaky date parsing",
                "report-tool",
                now - 3.0 * MIN,
                22.0,
                0.90,
            )];
        }
        "idle" => {
            live.clear();
            recent = vec![finished(
                "Fix flaky date parsing",
                "report-tool",
                at(21, 58),
                22.0,
                0.90,
            )];
            (five_hours, week) = ((12.0, 200.0), 64.0);
        }
        other => panic!("unknown screen {other}"),
    }

    let window = |used, resets_at| {
        Some(LimitWindow {
            used,
            resets_at: Some(resets_at),
        })
    };
    let limits = PlanLimits {
        session: window(five_hours.0, now + five_hours.1 * MIN),
        // Monday 09:00
        week: window(week, at(9, 0) + 72.0 * HOUR),
        updated_at: now,
    };
    let day = NaiveDate::from_ymd_opt(2026, 12, 25).expect("valid date");
    let mut totals = DailyTotals {
        day,
        sessions: 9,
        input_tokens: 1_000_000,
        output_tokens: 400_000,
        cost_usd: 18.60,
        lines_added: 1200,
        lines_removed: 530,
    };
    match screen {
        "many" => totals.sessions = 14,
        "idle" => {
            totals.sessions = 14;
            totals.input_tokens = 1_700_000;
            totals.cost_usd = 27.40;
            (totals.lines_added, totals.lines_removed) = (1_900, 744);
        }
        _ => {}
    }
    let last_ended_at = recent.first().map(|r| r.ended_at);
    let asleep = ["Nightly data sync", "Docker release config"];
    let asleep = asleep.iter().take(dormant).map(|title| {
        let state = SessionState::Idle;
        session(now, state, title, "etl-jobs", OPUS, 240.0, (0, 0.0, 0, 0))
    });
    ActivitySnapshot::new(now, live, recent, totals, last_ended_at, Some(limits))
        .with_dormant(asleep.collect())
}
