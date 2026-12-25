//! Compares drawn screens with the images in `golden/`, always on software Vulkan (lavapipe).
//!
//! After an intended change run with `UPDATE_GOLDEN=1` and look at the new images. A failing run
//! leaves what it drew in the target directory.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

use claude_activity::model::{ActivitySnapshot, SessionState};
use claude_ultrawide::offscreen::Offscreen;
use claude_ultrawide_core::config::Config;
use claude_ultrawide_core::demo;
use claude_ultrawide_core::view::View;

/// Make this process and its children draw with lavapipe, and in one time zone: the shift of the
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

/// The reference screens, and what they do not cover.
fn cases() -> Vec<(&'static str, View)> {
    let cfg = Config::default();
    let mut cases: Vec<(&str, View)> = demo::SCREENS
        .into_iter()
        .map(|screen| (screen, view(&demo::snapshot(screen), &cfg)))
        .collect();

    let snap = demo::snapshot("attention");
    let dark_phase = View::new(&snap, snap.now + 0.5, None, &cfg);
    cases.push(("attention-dark-phase", dark_phase));

    // without permission prompts the frame is amber; grey picture
    let mut snap = demo::snapshot("attention");
    snap.live.remove(0);
    let grey = Config {
        saturation: 0.0,
        ..cfg.clone()
    };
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
    cases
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
fn render_demo_needs_no_display_server_and_is_reproducible() {
    fix_environment();
    let dir = tempfile::tempdir().unwrap();
    let render = |out: &str| {
        let run = Command::new(env!("CARGO_BIN_EXE_claude-ultrawide"))
            .args(["render", "--demo", "-o", out, "--config", "none.toml"])
            .current_dir(&dir)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY")
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&run.stderr).into_owned();
        assert!(run.status.success(), "{errors}");
    };
    render("a");
    render("new/b");
    for screen in demo::SCREENS {
        let read = |out: &str| std::fs::read(dir.path().join(out).join(format!("{screen}.png")));
        assert_eq!(read("a").unwrap(), read("new/b").unwrap(), "{screen}");
    }
}
