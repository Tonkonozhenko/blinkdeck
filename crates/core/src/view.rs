//! What the monitor shows: snapshot, time, input time and configuration become a [`View`] with
//! positions, sizes and finished texts. The user interface only draws it.

use std::collections::HashMap;

use claude_activity::blink::{BlinkController, BlinkSettings, Mode};
use claude_activity::model::{
    ActivitySnapshot, DaySession, LimitWindow, Session, SessionState, Usage,
};

use crate::config::Config;
use crate::format::{self, Family};

/// Logical pixels.
pub const WIDTH: f32 = 1920.0;
pub const HEIGHT: f32 = 480.0;
pub const PADDING: f32 = 16.0;
pub const GAP: f32 = 12.0;
pub const RAIL_WIDTH: f32 = 392.0;
const ROWS: usize = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub screen: Screen,
    /// Brightness of the picture in percent.
    pub brightness: u8,
    /// Colour saturation of the picture, 1.0 = unchanged.
    pub saturation: f32,
    /// Attention frame around the picture, in the colour of this state.
    pub frame: Option<SessionState>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    Dashboard(Dashboard),
    Idle(Idle),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dashboard {
    pub area: Area,
    pub status: Status,
}

/// What is left of the rail.
#[derive(Debug, Clone, PartialEq)]
pub enum Area {
    /// Row by row; tile `i` is at `grid.position(i)`.
    Tiles(Grid, Vec<Tile>),
    List(SessionList),
}

/// The sessions behind an open list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Days {
    pub today: Vec<DaySession>,
    /// `None` until the user asks for them.
    pub yesterday: Option<Vec<DaySession>>,
}

/// What the user has opened or started with the mouse.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Interaction {
    /// Given while the list is open; it then replaces the tiles or the idle screen.
    pub days: Option<Days>,
    /// The session being stopped, by id.
    pub stops: HashMap<String, Stop>,
}

/// How far stopping a session has come.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Stop {
    /// Its tile has a button.
    #[default]
    Offered,
    /// The user has to confirm it.
    Asking,
    Stopping,
    /// The process is still there.
    Failed,
}

/// Today's sessions, and yesterday's if loaded.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionList {
    /// `9 sessions`, next to the heading `Today`.
    pub count: String,
    pub items: Vec<ListItem>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ListItem {
    Session(SessionRow),
    Heading(&'static str),
    /// Stands where sessions would be.
    Empty(&'static str),
    ShowYesterday,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionRow {
    pub session_id: String,
    pub state: RowState,
    pub label: &'static str,
    pub title: String,
    pub project: String,
    pub cost: Option<String>,
    /// Time of the last activity.
    pub time: String,
    /// Goes to the clipboard on a click.
    pub command: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowState {
    Live(SessionState),
    Dormant,
    Finished,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Idle {
    pub status: Status,
    /// `Last session ended 21:58`.
    pub last_ended: Option<String>,
    pub last_title: Option<String>,
    /// Offset in pixels against burn-in.
    pub shift: (i32, i32),
}

/// Columns of the session area. All tiles have one size, on whole pixels; the remainder goes to
/// the gaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grid {
    TwoColumns,
    ThreeColumns,
}

impl Grid {
    pub fn columns(self) -> usize {
        match self {
            Grid::TwoColumns => 2,
            Grid::ThreeColumns => 3,
        }
    }

    pub fn capacity(self) -> usize {
        self.columns() * ROWS
    }

    /// Exact share of the session area, before rounding.
    fn cell(self) -> (f32, f32) {
        let share = |total: f32, n: usize| (total - GAP * (n - 1) as f32) / n as f32;
        let area = WIDTH - 2.0 * PADDING - GAP - RAIL_WIDTH;
        (
            share(area, self.columns()),
            share(HEIGHT - 2.0 * PADDING, ROWS),
        )
    }

    pub fn tile_size(self) -> (f32, f32) {
        let (w, h) = self.cell();
        (w.floor(), h.floor())
    }

    /// Top left corner of tile `i` on the screen.
    pub fn position(self, i: usize) -> (f32, f32) {
        let (w, h) = self.cell();
        let at = |n: usize, size: f32| PADDING + (n as f32 * (size + GAP)).round();
        (at(i % self.columns(), w), at(i / self.columns(), h))
    }
}

#[derive(Debug, Clone, PartialEq)]
// nearly every tile is a session, and there are nine at most
#[allow(clippy::large_enum_variant)]
pub enum Tile {
    Session(SessionTile),
    /// `No live sessions`, with the time since the last one ended.
    NoSessions(Option<String>),
    /// `+3 more`: live sessions without a tile.
    More(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionTile {
    pub session_id: String,
    pub state: SessionState,
    pub stop: Stop,
    pub icon: StateIcon,
    pub label: &'static str,
    pub detail: Option<String>,
    pub remote: bool,
    pub experiment: bool,
    pub title: String,
    pub elapsed: Vec<(u64, &'static str)>,
    pub project: String,
    pub model: Option<ModelName>,
    pub tokens: Option<String>,
    pub cost: Option<String>,
    /// Added and removed.
    pub lines: Option<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StateIcon {
    Permission,
    YourTurn,
    Question,
    Working,
    BackgroundTasks,
    Idle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelName {
    pub family: Family,
    /// On a mismatch the served model and, if there is room, the selected one.
    pub text: String,
    pub mismatch: bool,
}

/// Clock, plan usage and today's totals.
#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub clock: String,
    pub weekday: String,
    pub date: String,
    pub session_limit: Option<Limit>,
    pub week_limit: Option<Limit>,
    pub totals: Totals,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Limit {
    /// `42%`.
    pub percent: String,
    /// Filled part of the bar, 0.0 to 1.0.
    pub fraction: f32,
    pub level: Level,
    pub reset: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Level {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Totals {
    pub sessions: String,
    pub tokens: String,
    pub cost: Option<String>,
    /// Added and removed.
    pub lines: (String, String),
}

impl Config {
    pub fn blink_settings(&self) -> BlinkSettings {
        BlinkSettings {
            brightness: self.brightness,
            brightness_dim: self.brightness_dim,
            blink_high: self.blink_high,
            blink_low: self.blink_low,
            idle_timeout: self.idle_timeout,
            blink_limit: self.blink_limit,
            blink_resume_idle: self.blink_resume_idle,
        }
    }
}

impl View {
    /// `last_input` is the time of the last keyboard or mouse input, `None` if unknown.
    pub fn new(snap: &ActivitySnapshot, now: f64, last_input: Option<f64>, cfg: &Config) -> View {
        View::with(snap, &Interaction::default(), now, last_input, cfg)
    }

    pub fn with(
        snap: &ActivitySnapshot,
        interaction: &Interaction,
        now: f64,
        last_input: Option<f64>,
        cfg: &Config,
    ) -> View {
        let frame = BlinkController::new(cfg.blink_settings()).frame(snap, now, last_input);
        let status = Status::new(snap, now, cfg);
        let mut brightness = frame.brightness;
        let screen = match (&interaction.days, frame.mode) {
            (Some(days), mode) => {
                if mode == Mode::Idle {
                    brightness = cfg.brightness;
                }
                let area = Area::List(SessionList::new(days, cfg));
                Screen::Dashboard(Dashboard { area, status })
            }
            (None, Mode::Dashboard) => {
                let area = tiles(snap, &interaction.stops, now, cfg);
                Screen::Dashboard(Dashboard { area, status })
            }
            (None, Mode::Idle) => Screen::Idle(Idle {
                status,
                last_ended: snap
                    .last_ended_at
                    .map(|t| format!("Last session ended {}", format::local(t, "%H:%M"))),
                last_title: snap
                    .recent
                    .first()
                    .map(|r| title(&r.title, &r.project, cfg)),
                shift: frame.shift,
            }),
        };
        View {
            screen,
            brightness,
            saturation: cfg.saturation,
            // the most urgent session comes first
            frame: snap
                .live
                .first()
                .filter(|_| frame.outer)
                .map(|session| session.state),
        }
    }
}

fn title(title: &str, project: &str, cfg: &Config) -> String {
    if cfg.privacy { project } else { title }.to_string()
}

fn cost(usd: f64, cfg: &Config) -> Option<String> {
    cfg.show_cost.then(|| format::cost(usd))
}

/// The layout rules: live sessions decide the number of columns, and the last tile counts those that
/// have no tile of their own.
fn tiles(snap: &ActivitySnapshot, stops: &HashMap<String, Stop>, now: f64, cfg: &Config) -> Area {
    let live = snap.live.len();
    if live == 0 {
        let ago = |t| format!("Last one ended {} ago", format::duration(now - t));
        let tile = Tile::NoSessions(snap.last_ended_at.map(ago));
        return Area::Tiles(Grid::TwoColumns, vec![tile]);
    }
    let grid = if live <= Grid::TwoColumns.capacity() {
        Grid::TwoColumns
    } else {
        Grid::ThreeColumns
    };
    let shown = if live <= grid.capacity() {
        live
    } else {
        grid.capacity() - 1
    };
    let tile = |s: &Session| {
        let stop = stops.get(&s.session_id).copied().unwrap_or_default();
        Tile::Session(SessionTile::new(s, stop, now, grid, cfg))
    };
    let mut tiles: Vec<Tile> = snap.live[..shown].iter().map(tile).collect();
    if shown < live {
        tiles.push(Tile::More(format!("+{} more", live - shown)));
    }
    Area::Tiles(grid, tiles)
}

impl SessionList {
    fn new(days: &Days, cfg: &Config) -> SessionList {
        let rows = |sessions: &[DaySession], empty| {
            if sessions.is_empty() {
                return vec![ListItem::Empty(empty)];
            }
            let row = |s| ListItem::Session(SessionRow::new(s, cfg));
            sessions.iter().map(row).collect()
        };
        let mut items = rows(&days.today, "No sessions today");
        match &days.yesterday {
            None => items.push(ListItem::ShowYesterday),
            Some(yesterday) => {
                items.push(ListItem::Heading("Yesterday"));
                items.extend(rows(yesterday, "No sessions yesterday"));
            }
        }
        SessionList {
            count: format::count(days.today.len() as u64, "session"),
            items,
        }
    }
}

impl SessionRow {
    fn new(s: &DaySession, cfg: &Config) -> SessionRow {
        let (state, label) = match s.state {
            _ if s.dormant => (RowState::Dormant, "Dormant"),
            Some(state) => (RowState::Live(state), label(state)),
            None => (RowState::Finished, "Finished"),
        };
        SessionRow {
            session_id: s.session_id.clone(),
            state,
            label,
            title: title(&s.title, &s.project, cfg),
            project: s.project.clone(),
            cost: cost(s.cost_usd, cfg),
            time: format::local(s.last_activity, "%H:%M"),
            command: format::resume_command(s.resume_dir.as_deref(), &s.session_id),
        }
    }
}

fn label(state: SessionState) -> &'static str {
    match state {
        SessionState::NeedsPermission => "Needs permission",
        SessionState::WaitingInput => "Your turn",
        SessionState::Working => "Working",
        SessionState::Idle => "Idle",
    }
}

impl SessionTile {
    fn new(s: &Session, stop: Stop, now: f64, grid: Grid, cfg: &Config) -> SessionTile {
        let detail = s.detail.as_deref();
        let icon = match s.state {
            SessionState::NeedsPermission => StateIcon::Permission,
            SessionState::WaitingInput if detail.is_some() => StateIcon::Question,
            SessionState::WaitingInput => StateIcon::YourTurn,
            // the only detail of a working session is its background tasks
            SessionState::Working if detail.is_some() => StateIcon::BackgroundTasks,
            SessionState::Working => StateIcon::Working,
            SessionState::Idle => StateIcon::Idle,
        };
        let detail = detail.map(|d| match s.state {
            SessionState::NeedsPermission => format!("to run {d}"),
            _ => d.to_string(),
        });
        let wide = grid == Grid::TwoColumns;
        let Usage {
            cost_usd,
            lines_added,
            lines_removed,
            ..
        } = s.usage;
        let tokens = s.usage.input_tokens + s.usage.output_tokens;
        let lines = (format::added(lines_added), format::removed(lines_removed));
        SessionTile {
            state: s.state,
            icon,
            label: match stop {
                Stop::Offered => label(s.state),
                Stop::Asking => "Stop this session?",
                Stop::Stopping => "Stopping…",
                Stop::Failed => "Could not stop",
            },
            detail: detail.filter(|_| stop == Stop::Offered),
            session_id: s.session_id.clone(),
            stop,
            remote: s.remote,
            experiment: s.experiment,
            title: title(&s.title, &s.project, cfg),
            elapsed: format::duration_parts(s.elapsed(now)),
            project: s.project.clone(),
            model: ModelName::new(s, wide),
            tokens: wide.then(|| format::compact(tokens)),
            cost: cost(cost_usd, cfg).filter(|_| wide),
            // both model names of a mismatch need that room
            lines: (wide && !s.model_mismatch && lines_added + lines_removed > 0).then_some(lines),
        }
    }
}

impl ModelName {
    fn new(s: &Session, wide: bool) -> Option<ModelName> {
        let (family, mut text) = format::model(s.model.as_deref()?);
        let selected = s.selected_model.as_deref().filter(|_| wide);
        if let Some(selected) = selected.filter(|_| s.model_mismatch) {
            text = format!("{text}, not {}", format::model(selected).1);
        }
        Some(ModelName {
            family,
            text,
            mismatch: s.model_mismatch,
        })
    }
}

impl Status {
    fn new(snap: &ActivitySnapshot, now: f64, cfg: &Config) -> Status {
        let limits = snap.limits.as_ref();
        let t = &snap.totals;
        Status {
            clock: format::local(now, "%H:%M"),
            weekday: format::local(now, "%A"),
            date: format::local(now, "%-d %B"),
            session_limit: limits
                .and_then(|l| l.session.as_ref())
                .map(|w| Limit::new(w, |at| format::resets_in(at, now))),
            week_limit: limits
                .and_then(|l| l.week.as_ref())
                .map(|w| Limit::new(w, format::resets_on)),
            totals: Totals {
                sessions: format::count(t.sessions, "session"),
                tokens: format!("{} tokens", format::compact(t.tokens())),
                cost: cost(t.cost_usd, cfg),
                lines: (
                    format::added(t.lines_added),
                    format::removed(t.lines_removed),
                ),
            },
        }
    }
}

impl Limit {
    fn new(w: &LimitWindow, reset: impl Fn(f64) -> String) -> Limit {
        // the colour follows the number that is shown
        let used = w.used.max(0.0).round();
        Limit {
            percent: format!("{used}%"),
            fraction: (used / 100.0).min(1.0) as f32,
            level: match used {
                ..50.0 => Level::Low,
                ..80.0 => Level::Medium,
                _ => Level::High,
            },
            reset: w.resets_at.map(reset),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;
    use claude_activity::model::RecentSession;

    const NOW: f64 = 1_800_000_000.0;

    /// `live` sessions, the first `attention` of which need permission, plus finished and dormant
    /// ones.
    fn snap(live: usize, attention: usize, finished: usize, dormant: usize) -> ActivitySnapshot {
        let mut snap = demo::snapshot("permission");
        let sample = snap.live.last().unwrap().clone();
        let session = |i: usize| Session {
            session_id: i.to_string(),
            title: format!("live {i}"),
            state: if i < attention {
                SessionState::NeedsPermission
            } else {
                SessionState::Working
            },
            // display order: the longest wait and the latest start come first
            state_since: NOW - 100.0 + i as f64,
            started_at: NOW - 100.0 - i as f64,
            ..sample.clone()
        };
        let sample = demo::snapshot("empty").recent[0].clone();
        snap.recent = (0..finished)
            .map(|i| RecentSession {
                title: format!("finished {i}"),
                ended_at: NOW - 180.0 - i as f64,
                ..sample.clone()
            })
            .collect();
        snap.last_ended_at = snap.recent.first().map(|r| r.ended_at);
        let asleep = (0..dormant).map(session).collect();
        let live = (0..live).map(session).collect();
        let last = snap.last_ended_at;
        ActivitySnapshot::new(NOW, live, snap.recent, snap.totals, last, snap.limits)
            .with_dormant(asleep)
    }

    fn view(snap: &ActivitySnapshot, cfg: &Config) -> View {
        View::new(snap, snap.now, None, cfg)
    }

    fn dashboard(snap: &ActivitySnapshot, cfg: &Config) -> Dashboard {
        match view(snap, cfg).screen {
            Screen::Dashboard(d) => d,
            Screen::Idle(_) => panic!("idle screen"),
        }
    }

    fn tiles_of(d: Dashboard) -> (Grid, Vec<Tile>) {
        match d.area {
            Area::Tiles(grid, tiles) => (grid, tiles),
            Area::List(_) => panic!("list"),
        }
    }

    /// Number of columns and one word per tile: a title, `none`, or the count of the others.
    fn layout(live: usize, attention: usize, finished: usize, dormant: usize) -> (usize, String) {
        let snap = snap(live, attention, finished, dormant);
        let (grid, tiles) = tiles_of(dashboard(&snap, &Config::default()));
        assert!(tiles.len() <= grid.capacity());
        let word = |t: &Tile| match t {
            Tile::Session(s) => s.title.replace("live ", ""),
            Tile::NoSessions(_) => "none".into(),
            Tile::More(text) => format!("[{text}]"),
        };
        let words: Vec<String> = tiles.iter().map(word).collect();
        (grid.columns(), words.join(" "))
    }

    #[test]
    fn live_sessions_decide_the_columns() {
        for (live, columns, tiles) in [
            (1, 2, "0"),
            (3, 2, "0 1 2"),
            (6, 2, "0 1 2 3 4 5"),
            (7, 3, "0 1 2 3 4 5 6"),
            (9, 3, "0 1 2 3 4 5 6 7 8"),
            (10, 3, "0 1 2 3 4 5 6 7 [+2 more]"),
        ] {
            assert_eq!(layout(live, 0, 0, 0), (columns, tiles.into()), "{live}");
        }
    }

    #[test]
    fn finished_and_dormant_sessions_have_no_tile() {
        assert_eq!(layout(2, 0, 3, 2), (2, "0 1".into()));
        assert_eq!(layout(6, 0, 0, 2), (2, "0 1 2 3 4 5".into()));
        assert_eq!(layout(0, 0, 1, 2), (2, "none".into()));
        // only dormant ones
        let screen = view(&snap(0, 0, 0, 2), &Config::default()).screen;
        assert!(matches!(screen, Screen::Idle(_)));
    }

    #[test]
    fn sessions_beyond_the_tiles_are_counted_even_if_they_wait() {
        let expected = "0 1 2 3 4 5 6 7 [+4 more]";
        assert_eq!(layout(12, 12, 0, 0), (3, expected.into()));
    }

    #[test]
    fn without_live_sessions_the_only_tile_says_so() {
        let (_, tiles) = tiles_of(dashboard(&snap(0, 0, 2, 0), &Config::default()));
        let ago = Some("Last one ended 3 min ago".to_string());
        assert_eq!(tiles, [Tile::NoSessions(ago)]);
    }

    fn open(days: &Days) -> Interaction {
        Interaction {
            days: Some(days.clone()),
            ..Interaction::default()
        }
    }

    #[test]
    fn tile_says_how_far_stopping_has_come() {
        let snap = demo::snapshot("attention");
        for (stop, label, detail) in [
            (Stop::Offered, "Needs permission", Some("to run Bash")),
            (Stop::Asking, "Stop this session?", None),
            (Stop::Stopping, "Stopping…", None),
            (Stop::Failed, "Could not stop", None),
        ] {
            let interaction = Interaction {
                stops: HashMap::from([(snap.live[0].session_id.clone(), stop)]),
                ..Interaction::default()
            };
            let view = View::with(&snap, &interaction, snap.now, None, &Config::default());
            let Screen::Dashboard(d) = view.screen else {
                panic!("idle screen")
            };
            let (_, tiles) = tiles_of(d);
            let (Tile::Session(first), Tile::Session(second)) = (&tiles[0], &tiles[1]) else {
                panic!("no sessions")
            };
            assert_eq!((first.stop, first.label), (stop, label));
            assert_eq!(first.detail.as_deref(), detail);
            assert_eq!(second.stop, Stop::Offered);
        }
    }

    /// The items of a list opened on `screen`, one line each.
    fn list(screen: &str, days: &Days, cfg: &Config) -> (View, Vec<String>) {
        let snap = demo::snapshot(screen);
        let view = View::with(&snap, &open(days), snap.now, None, cfg);
        let Screen::Dashboard(d) = &view.screen else {
            panic!("idle screen")
        };
        let Area::List(list) = &d.area else {
            panic!("tiles")
        };
        let line = |item: &ListItem| match item {
            ListItem::Session(r) => {
                let cost = r.cost.as_deref().unwrap_or("-");
                format!("{}|{}|{}|{}|{cost}", r.label, r.title, r.project, r.time)
            }
            ListItem::Heading(text) => format!("# {text}"),
            ListItem::Empty(text) => text.to_string(),
            ListItem::ShowYesterday => "[show yesterday]".into(),
        };
        let lines = list.items.iter().map(line).collect();
        (view, lines)
    }

    #[test]
    fn list_shows_today_and_offers_yesterday() {
        let days = demo::days(false);
        let (view, lines) = list("sessions", &days, &Config::default());
        assert_eq!(lines.len(), 10);
        assert_eq!(
            lines[0],
            "Working|Draft the release notes|docs-site|14:32|$0.40"
        );
        let count = |label: &str| lines.iter().filter(|l| l.starts_with(label)).count();
        assert_eq!((count("Finished|"), count("Dormant|")), (5, 2));
        assert_eq!(lines[9], "[show yesterday]");
        let Screen::Dashboard(Dashboard {
            area: Area::List(l),
            status,
        }) = view.screen
        else {
            panic!("no list")
        };
        assert_eq!(l.count, "9 sessions");
        assert_eq!(status.totals.sessions, l.count);
        let ListItem::Session(row) = &l.items[0] else {
            panic!("no session")
        };
        assert!(row.command.starts_with("cd /home/u/projects/docs-site && "));
    }

    #[test]
    fn list_shows_yesterday_once_loaded_and_says_when_there_is_nothing() {
        let days = demo::days(true);
        let (_, lines) = list("sessions", &days, &Config::default());
        assert_eq!(lines[9], "# Yesterday");
        assert_eq!(lines.len(), 10 + days.yesterday.unwrap().len());

        let mut none = Days::default();
        let (_, lines) = list("sessions", &none, &Config::default());
        assert_eq!(lines, ["No sessions today", "[show yesterday]"]);
        none.yesterday = Some(Vec::new());
        let (_, lines) = list("sessions", &none, &Config::default());
        let expected = ["No sessions today", "# Yesterday", "No sessions yesterday"];
        assert_eq!(lines, expected);
    }

    #[test]
    fn list_respects_privacy_and_hidden_cost() {
        let cfg = Config {
            privacy: true,
            show_cost: false,
            ..Config::default()
        };
        let (view, lines) = list("sessions", &demo::days(true), &cfg);
        assert_eq!(lines[0], "Working|docs-site|docs-site|14:32|-");
        assert!(!format!("{view:?}").contains("release notes"));
    }

    #[test]
    fn open_list_keeps_blinking_and_lights_up_the_idle_screen() {
        let cfg = Config::default();
        let days = demo::days(false);
        let (waiting, _) = list("attention", &days, &cfg);
        assert_eq!(waiting.frame, Some(SessionState::NeedsPermission));
        let snap = demo::snapshot("attention");
        let off = View::with(&snap, &open(&days), snap.now + 0.5, None, &cfg);
        assert_eq!((off.brightness, off.frame), (35, None));
        assert_eq!(list("idle", &days, &cfg).0.brightness, 100);
    }

    #[test]
    fn tiles_have_one_size_and_stay_in_their_area() {
        for grid in [Grid::TwoColumns, Grid::ThreeColumns] {
            let (w, h) = grid.tile_size();
            assert!(w > h);
            for i in 0..grid.capacity() {
                let (x, y) = grid.position(i);
                assert!(x >= PADDING && x + w <= WIDTH - PADDING - RAIL_WIDTH - GAP);
                assert!(y >= PADDING && y + h <= HEIGHT - PADDING);
                assert_eq!((x.fract(), y.fract()), (0.0, 0.0));
                for j in 0..i {
                    let (u, v) = grid.position(j);
                    let apart = |a: f32, b: f32, size: f32| (a - b).abs() >= size + GAP;
                    assert!(apart(x, u, w) || apart(y, v, h), "{grid:?}: {i} and {j}");
                }
            }
        }
        assert_eq!(Grid::TwoColumns.tile_size(), (736.0, 141.0));
        assert_eq!(Grid::ThreeColumns.tile_size(), (486.0, 141.0));
    }

    /// The tile of the session whose title contains `title`.
    fn tile(screen: &str, title: &str) -> SessionTile {
        let d = dashboard(&demo::snapshot(screen), &Config::default());
        let found = tiles_of(d).1.into_iter().find_map(|t| match t {
            Tile::Session(s) if s.title.contains(title) => Some(s),
            _ => None,
        });
        found.expect(title)
    }

    #[test]
    fn session_tile_texts() {
        let t = tile("attention", "upload");
        assert_eq!(
            (t.label, t.icon),
            ("Needs permission", StateIcon::Permission)
        );
        assert_eq!(t.detail.as_deref(), Some("to run Bash"));
        assert_eq!(t.elapsed, [(2, "min")]);
        assert_eq!(t.tokens.as_deref(), Some("312k"));
        assert_eq!(t.cost.as_deref(), Some("$4.85"));
        assert_eq!(t.lines, Some(("+348".into(), "−91".into())));
        assert_eq!(tile("attention", "cache").icon, StateIcon::Question);
        let tasks = tile("attention", "integration");
        assert_eq!(tasks.icon, StateIcon::BackgroundTasks);
        assert_eq!(tasks.detail.as_deref(), Some("2 bg tasks"));
    }

    #[test]
    fn three_columns_leave_out_numbers_and_the_selected_model() {
        let wide = tile("attention", "login").model.unwrap();
        assert!(wide.mismatch);
        assert_eq!(wide.text, "Sonnet 5.5, not Opus 5.5");
        let narrow = tile("many", "login");
        assert_eq!(
            (narrow.tokens, narrow.cost, narrow.lines),
            (None, None, None)
        );
        let model = narrow.model.unwrap();
        assert!(model.mismatch);
        assert_eq!(model.text, "Sonnet 5.5");
    }

    #[test]
    fn privacy_replaces_titles_everywhere() {
        let cfg = Config {
            privacy: true,
            ..Config::default()
        };
        for screen in demo::SCREENS {
            let snap = demo::snapshot(screen);
            let text = format!("{:?}", view(&snap, &cfg));
            let live = snap.live.iter().map(|s| &s.title);
            for title in live.chain(snap.recent.iter().map(|r| &r.title)) {
                assert!(!text.contains(title.as_str()), "{screen}: {title}");
            }
        }
        // markers stay
        let (_, tiles) = tiles_of(dashboard(&demo::snapshot("permission"), &cfg));
        assert!(matches!(&tiles[0], Tile::Session(s) if s.remote && s.title == "media-sync"));
    }

    #[test]
    fn hidden_cost_appears_nowhere() {
        let cfg = Config {
            show_cost: false,
            ..Config::default()
        };
        for screen in demo::SCREENS {
            let snap = demo::snapshot(screen);
            assert!(
                !format!("{:?}", view(&snap, &cfg)).contains('$'),
                "{screen}"
            );
            assert!(format!("{:?}", view(&snap, &Config::default())).contains('$'));
        }
    }

    #[test]
    fn plan_usage_levels_and_resets() {
        let mut snap = demo::snapshot("attention");
        let status = |snap: &ActivitySnapshot| dashboard(snap, &Config::default()).status;
        let s = status(&snap);
        assert_eq!((s.clock.as_str(), s.weekday.as_str()), ("14:32", "Friday"));
        let (five_hours, week) = (s.session_limit.unwrap(), s.week_limit.unwrap());
        assert_eq!(five_hours.percent, "71%");
        assert_eq!(five_hours.reset.as_deref(), Some("resets in 2 h 10 min"));
        assert_eq!(week.reset.as_deref(), Some("resets Mon 09:00"));

        for (used, level) in [
            (49.4, Level::Low),
            (50.0, Level::Medium),
            (79.4, Level::Medium),
            (79.6, Level::High), // shown as 80%
            (120.0, Level::High),
        ] {
            let window = snap.limits.as_mut().unwrap().session.as_mut().unwrap();
            window.used = used;
            let limit = status(&snap).session_limit.unwrap();
            assert_eq!(limit.level, level, "{used}");
            assert!(limit.fraction <= 1.0);
        }
        snap.limits = None;
        let s = status(&snap);
        assert_eq!((s.session_limit, s.week_limit), (None, None));
    }

    #[test]
    fn brightness_frame_and_idle_screen() {
        let cfg = Config::default();
        let snap = demo::snapshot("attention");
        let on = View::new(&snap, snap.now, None, &cfg);
        assert_eq!(on.frame, Some(SessionState::NeedsPermission));
        let off = View::new(&snap, snap.now + 0.5, None, &cfg);
        assert_eq!((on.brightness, off.brightness), (100, 35));
        assert_eq!(off.frame, None);

        let idle = view(&demo::snapshot("idle"), &cfg);
        assert_eq!((idle.brightness, idle.frame), (35, None));
        let Screen::Idle(idle) = idle.screen else {
            panic!("dashboard")
        };
        assert_eq!(idle.last_ended.as_deref(), Some("Last session ended 21:58"));
        assert_eq!(idle.last_title.as_deref(), Some("Fix flaky date parsing"));
    }
}
