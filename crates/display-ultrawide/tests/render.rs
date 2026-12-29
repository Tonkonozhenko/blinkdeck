//! Compares drawn screens with the images in `golden/`, always on software Vulkan (lavapipe).
//!
//! After an intended change run with `UPDATE_GOLDEN=1` and look at the new images. A failing run
//! leaves what it drew in the target directory.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use claude_activity::model::{ActivitySnapshot, DaySession, Harness, SessionState};
use display_config::Config;
use display_ultrawide::engine::Action;
use display_ultrawide::offscreen::Offscreen;
use display_ultrawide_core::demo;
use display_ultrawide_core::view::{Days, Interaction, Stop, View};

/// Make this process draw with lavapipe, and in one time zone: the shift of the
/// idle screen depends on absolute time. Every test calls it first.
fn fix_environment() {
    static DONE: LazyLock<()> = LazyLock::new(|| {
        // SAFETY: tests wait here until it is done, so none reads the environment meanwhile
        unsafe {
            std::env::set_var("VK_DRIVER_FILES", lavapipe());
            std::env::set_var("TZ", "UTC");
        }
    });
    LazyLock::force(&DONE);
}

/// The driver file of lavapipe; its name can contain the architecture.
fn lavapipe() -> PathBuf {
    let dir = Path::new("/usr/share/vulkan/icd.d");
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut files = files.map(|e| e.path()).filter(|p| {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        name.starts_with("lvp_icd") && !name.contains("i686")
    });
    files
        .next()
        .expect("lavapipe is not installed (package mesa-vulkan-drivers)")
}

fn view(snap: &ActivitySnapshot, cfg: &Config) -> View {
    View::new(snap, snap.now, None, cfg)
}

fn list(days: &Days) -> View {
    let snap = demo::snapshot("sessions");
    let interaction = Interaction {
        days: Some(days.clone()),
        ..Interaction::default()
    };
    View::with(&snap, &interaction, snap.now, None, &Config::default())
}

/// A screen on which the sessions at these places are being stopped.
fn stopping(screen: &str, stops: &[(usize, Stop)]) -> View {
    let snap = demo::snapshot(screen);
    let id = |i: usize| snap.live[i].session_id.clone();
    let interaction = Interaction {
        stops: stops.iter().map(|(i, stop)| (id(*i), *stop)).collect(),
        ..Interaction::default()
    };
    View::with(&snap, &interaction, snap.now, None, &Config::default())
}

/// The reference screens, and what they do not cover.
fn cases() -> Vec<(&'static str, View)> {
    let cfg = Config::default();
    let mut cases: Vec<(&str, View)> = demo::SCREENS
        .into_iter()
        .map(|screen| (screen, demo::view(screen, &cfg)))
        .collect();

    let snap = demo::snapshot("attention");
    let dark_phase = View::new(&snap, snap.now + 0.5, None, &cfg);
    cases.push(("attention-dark-phase", dark_phase));

    // without permission prompts the frame is amber; grey picture
    let mut snap = demo::snapshot("attention");
    snap.live.remove(0);
    let mut grey = cfg.clone();
    grey.ultrawide.saturation = 0.0;
    cases.push(("your-turn", view(&snap, &cfg)));
    cases.push(("your-turn-grey", view(&snap, &grey)));

    let mut snap = demo::snapshot("calm");
    snap.limits = None;
    let hidden = Config {
        show_cost: false,
        privacy: true,
        ..cfg.clone()
    };
    cases.push(("no-limits", view(&snap, &cfg)));
    cases.push(("no-limits-no-cost-private", view(&snap, &hidden)));

    for (name, screen) in [("long-wide", "attention"), ("long-narrow", "many")] {
        cases.push((name, view(&stretch(demo::snapshot(screen)), &cfg)));
    }
    let all = [Stop::Asking, Stop::Asking, Stop::Stopping, Stop::Asking];
    let all: Vec<_> = all.into_iter().chain([Stop::Failed]).enumerate().collect();
    cases.push(("stop-wide", stopping("attention", &all)));
    cases.push(("stop-narrow", stopping("many", &all)));
    cases.push(("sessions-none", list(&Days::default())));
    let mut days = demo::days(true);
    days.today.truncate(3);
    cases.push(("sessions-yesterday", list(&days)));
    for (i, s) in days.today.iter_mut().enumerate() {
        s.title =
            "Проверка длинных заголовков и ещё немного text that never fits, whatever is done"
                .into();
        s.project = "a-repository-with-a-remarkably-long-name".into();
        s.cost_usd = 1234.56;
        s.state = [SessionState::NeedsPermission, SessionState::WaitingInput]
            .get(i)
            .copied();
    }
    cases.push(("sessions-long", list(&days)));

    for (name, screen) in [("opencode-wide", "attention"), ("opencode-narrow", "many")] {
        let mut snap = demo::snapshot(screen);
        for s in snap.live.iter_mut().step_by(2) {
            s.harness = Harness::OpenCode;
            // Claude Code only
            (s.remote, s.experiment, s.model_mismatch) = (false, false, false);
            s.model = Some("qwen3.8-flash-next-custom-sc117-iq3-s".into());
        }
        cases.push((name, view(&snap, &cfg)));
    }
    cases.push(("sessions-opencode", list(&opencode_days())));
    cases
}

/// The first of today's sessions is one of opencode.
fn opencode_days() -> Days {
    let mut days = demo::days(true);
    let first: &mut DaySession = &mut days.today[0];
    first.harness = Harness::OpenCode;
    first.session_id = "ses_7f3c".into();
    days
}

/// Everything at once: long texts, all markers, long times, a mismatch in every other tile.
fn stretch(mut snap: ActivitySnapshot) -> ActivitySnapshot {
    for (i, s) in snap.live.iter_mut().enumerate() {
        s.title = "Проверка длинных заголовков и ещё немного text that never fits".into();
        s.project = "a-repository-with-a-remarkably-long-name".into();
        s.remote = true;
        s.experiment = true;
        s.model_mismatch = i % 2 == 0;
        s.selected_model = Some("claude-sonnet-4-5".into());
        s.usage.input_tokens = 123_400_000;
        s.usage.cost_usd = 1234.56;
        (s.usage.lines_added, s.usage.lines_removed) = (98_700, 45_600);
        s.state_since -= 3.0 * 3600.0 + 1500.0;
        s.started_at -= 99_000.0;
        if s.state == SessionState::NeedsPermission {
            s.detail = Some("mcp__issue-tracker__create_issue_with_attachments".into());
        }
    }
    let limits = snap.limits.as_mut().unwrap();
    limits.session.as_mut().unwrap().used = 100.0;
    let week = limits.week.as_mut().unwrap();
    (week.used, week.resets_at) = (100.0, Some(snap.now + 86_000.0));
    snap.totals.sessions = 128;
    snap.totals.cost_usd = 1234.56;
    snap.totals.input_tokens = 123_400_000;
    (snap.totals.lines_added, snap.totals.lines_removed) = (98_700, 45_600);
    snap
}

/// Pixels that differ visibly. Other versions of lavapipe may round differently.
fn different_pixels(a: &Path, b: &Path) -> usize {
    let open = |p: &Path| image::open(p).map(|i| i.into_rgb8());
    let (a, b) = (open(a).unwrap(), open(b).unwrap());
    assert_eq!(a.dimensions(), (1920, 480));
    assert_eq!(a.dimensions(), b.dimensions());
    let far = |(p, q): &(&image::Rgb<u8>, &image::Rgb<u8>)| {
        p.0.iter().zip(q.0).any(|(x, y)| x.abs_diff(y) > 16)
    };
    a.pixels().zip(b.pixels()).filter(far).count()
}

#[test]
fn screens_match_the_golden_images() {
    fix_environment();
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let out = if update {
        golden.clone()
    } else {
        Path::new(env!("CARGO_TARGET_TMPDIR")).join("render")
    };
    std::fs::create_dir_all(&out).unwrap();

    let mut offscreen = Offscreen::new(cases().remove(0).1).unwrap();
    let mut failures = Vec::new();
    for (name, view) in cases() {
        let drawn = out.join(format!("{name}.png"));
        offscreen.show(view).unwrap();
        offscreen.save_png(&drawn).unwrap();
        let expected = golden.join(format!("{name}.png"));
        let n = different_pixels(&drawn, &expected);
        if n > 100 {
            failures.push(format!("{name}: {n} pixels, see {}", drawn.display()));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn few_pixels_are_vivid_while_nothing_needs_attention() {
    let calm = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/calm.png");
    let image = image::open(calm).unwrap().into_rgb8();
    let vivid = |p: &&image::Rgb<u8>| p.0.iter().max().unwrap() - p.0.iter().min().unwrap() > 90;
    let share = image.pixels().filter(vivid).count() as f32 / image.pixels().len() as f32;
    assert!((0.005..0.05).contains(&share), "{share}");
}

/// On "9 sessions" in the rail.
const TOTAL: (f32, f32) = (1600.0, 374.0);

#[test]
fn clicks_ask_for_the_list_and_copy_the_command() {
    fix_environment();
    let cfg = Config::default();
    let dir = tempfile::tempdir().unwrap();
    let mut screen = Offscreen::new(demo::view("calm", &cfg)).unwrap();
    // a tile does nothing outside of its button
    screen.click(300.0, 80.0).unwrap();
    screen.click(64.0, 60.0).unwrap();
    assert_eq!(screen.actions(), []);
    screen.click(TOTAL.0, TOTAL.1).unwrap();
    assert_eq!(screen.actions(), [Action::ToggleList]);

    let days = demo::days(true);
    screen.show(list(&days)).unwrap();
    let picture = |screen: &mut Offscreen, name: &str| {
        let file = dir.path().join(name);
        screen.save_png(&file).unwrap();
        std::fs::read(file).unwrap()
    };
    // away from everything clickable
    screen.move_pointer(1506.0, 5.0).unwrap();
    assert_eq!(screen.actions(), [Action::Touched]);
    let before = picture(&mut screen, "before.png");
    screen.move_pointer(300.0, 90.0).unwrap();
    assert_ne!(picture(&mut screen, "hover.png"), before);
    screen.click(300.0, 90.0).unwrap();
    let command = |i: usize| {
        let s = days
            .today
            .iter()
            .chain(days.yesterday.iter().flatten())
            .nth(i);
        let s = s.unwrap();
        let dir = s.resume_dir.as_ref().unwrap();
        format!("cd {dir} && claude --resume {}", s.session_id)
    };
    assert_eq!(screen.clipboard(), Some(command(0)));
    screen.move_pointer(1506.0, 5.0).unwrap();
    assert_ne!(picture(&mut screen, "copied.png"), before);
    // a new view of the same list keeps "Copied"; it goes away by itself
    screen.show(list(&days)).unwrap();
    assert_ne!(picture(&mut screen, "still.png"), before);
    screen.wait(Duration::from_secs(3));
    assert_eq!(picture(&mut screen, "after.png"), before);

    // the last row is one of yesterday's sessions
    screen.scroll(300.0, 300.0, -5000.0).unwrap();
    screen.click(300.0, 440.0).unwrap();
    let last = days.today.len() + days.yesterday.as_ref().unwrap().len() - 1;
    assert_eq!(screen.clipboard(), Some(command(last)));

    screen.actions();
    screen.click(1478.0, 38.0).unwrap();
    assert_eq!(screen.actions(), [Action::CloseList]);
}

#[test]
fn opencode_sessions_resume_with_opencode_and_have_no_stop_button() {
    fix_environment();
    let days = opencode_days();
    let mut screen = Offscreen::new(list(&days)).unwrap();
    screen.click(300.0, 90.0).unwrap();
    let dir = days.today[0].resume_dir.as_ref().unwrap();
    let command = format!("cd {dir} && opencode --session ses_7f3c");
    assert_eq!(screen.clipboard(), Some(command));

    let mut snap = demo::snapshot("attention");
    snap.live[1].harness = Harness::OpenCode;
    let cfg = Config::default();
    screen.show(view(&snap, &cfg)).unwrap();
    screen.actions();
    // where the second tile has its button otherwise
    screen.click(812.0, 140.0).unwrap();
    assert_eq!(screen.actions(), []);
}

#[test]
fn yesterday_is_offered_after_the_last_session_and_keeps_the_scroll_position() {
    fix_environment();
    let mut screen = Offscreen::new(list(&demo::days(false))).unwrap();
    screen.scroll(300.0, 300.0, -5000.0).unwrap();
    screen.actions();
    screen.click(300.0, 440.0).unwrap();
    assert_eq!(screen.actions(), [Action::ShowYesterday]);
    // the last of today's sessions stays right above the place of the button
    let days = demo::days(true);
    screen.show(list(&days)).unwrap();
    screen.click(300.0, 385.0).unwrap();
    let id = &days.today.last().unwrap().session_id;
    assert!(screen.clipboard().unwrap().ends_with(id.as_str()));
}

#[test]
fn list_opens_from_the_idle_screen() {
    fix_environment();
    let mut screen = Offscreen::new(demo::view("idle", &Config::default())).unwrap();
    screen.click(1420.0, 237.0).unwrap();
    assert_eq!(screen.actions(), [Action::ToggleList]);
}

#[test]
fn tile_button_and_question_stop_that_session() {
    fix_environment();
    let snap = demo::snapshot("attention");
    let id = |i: usize| snap.live[i].session_id.clone();
    let mut screen = Offscreen::new(stopping("attention", &[])).unwrap();
    screen.click(812.0, 140.0).unwrap();
    assert_eq!(screen.actions(), [Action::Stop(id(1))]);
    screen
        .show(stopping("attention", &[(1, Stop::Asking)]))
        .unwrap();
    // the button is gone while the question is open
    screen.click(812.0, 140.0).unwrap();
    assert_eq!(screen.actions(), []);
    screen.click(900.0, 122.0).unwrap();
    assert_eq!(screen.actions(), [Action::ConfirmStop(id(1))]);
    screen.click(1030.0, 122.0).unwrap();
    assert_eq!(screen.actions(), [Action::KeepSession]);
}
