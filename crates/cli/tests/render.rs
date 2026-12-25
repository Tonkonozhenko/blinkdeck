//! `render` as a subprocess, for each display.

use std::path::Path;
use std::process::Command;

/// Render twice without a display server; returns the names of the files, which must be the same.
fn render(display: &str, size: (u32, u32), environment: &[(&str, &Path)]) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    for out in ["a", "new/b"] {
        let run = Command::new(env!("CARGO_BIN_EXE_claude-external-display"))
            .args(["render", display, "--demo", "-o", out])
            .args(["--config", "none.toml"])
            .current_dir(&dir)
            .env("TZ", "UTC")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY")
            .envs(environment.iter().copied())
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&run.stderr).into_owned();
        assert!(run.status.success(), "{errors}");
    }
    let files = std::fs::read_dir(dir.path().join("a")).unwrap();
    let names = files.map(|f| f.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<String> = names.collect();
    names.sort();
    for name in &names {
        let path = |out: &str| dir.path().join(out).join(name);
        let image = image::open(path("a")).unwrap();
        assert_eq!((image.width(), image.height()), size, "{name}");
        let read = |out| std::fs::read(path(out)).unwrap();
        assert_eq!(read("a"), read("new/b"), "{name}");
    }
    names
}

#[test]
fn turzx_screens_need_no_hardware_and_are_reproducible() {
    let names = render("turzx", (480, 320), &[]);
    assert!(names.contains(&"attention.png".into()), "{names:?}");
}

/// Always on software Vulkan (lavapipe), whose driver file can have the architecture in its name.
#[cfg(target_os = "linux")]
#[test]
fn ultrawide_screens_need_no_display_server_and_are_reproducible() {
    let files = std::fs::read_dir("/usr/share/vulkan/icd.d");
    let mut files = files.into_iter().flatten().flatten().map(|e| e.path());
    let lavapipe = files
        .find(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("lvp_icd") && !name.contains("i686")
        })
        .expect("lavapipe is not installed (package mesa-vulkan-drivers)");
    let names = render("ultrawide", (1920, 480), &[("VK_DRIVER_FILES", &lavapipe)]);
    assert_eq!(names.len(), display_ultrawide_core::demo::SCREENS.len());
}
