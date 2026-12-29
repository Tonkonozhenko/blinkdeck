//! User configuration (`~/.config/claude-external-display/config.toml`); every key is optional.
//! What concerns one display only is in the table `[turzx]` or `[ultrawide]`.

pub mod paths;

use std::path::{Path, PathBuf};

use claude_activity::blink::BlinkSettings;
use claude_activity::claude::events::EventTail;
use claude_activity::claude::registry::read_registry;
use claude_activity::model::ActivitySnapshot;
use claude_activity::tracker::Tracker;
use toml::Value;

/// Brightness levels in percent.
#[derive(Debug, Clone, PartialEq)]
pub struct Brightness {
    pub normal: u8,
    /// Idle screen.
    pub dim: u8,
    pub blink_high: u8,
    pub blink_low: u8,
}

/// The TURZX 3.5" USB screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Turzx {
    /// `"AUTO"`, `"/dev/turzx"`, `"/dev/ttyACM0"`, ...
    pub port: String,
    /// Rotate 180 degrees (reverse landscape), depending on how the screen is mounted.
    pub flip: bool,
    /// Saturation boost for uploaded pixels (the panel shows colour paler than a monitor); 1.0 = off.
    pub saturation: f32,
    /// Of the backlight.
    pub brightness: Brightness,
}

/// The 1920x480 monitor.
#[derive(Debug, Clone, PartialEq)]
pub struct Ultrawide {
    /// Output name such as `HDMI-A-1`; `None` finds the monitor by model or size.
    pub output: Option<String>,
    /// Colour saturation of the picture; 1.0 = unchanged.
    pub saturation: f32,
    /// Of the picture (the backlight cannot be controlled).
    pub brightness: Brightness,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub turzx: Turzx,
    pub ultrawide: Ultrawide,
    // timings, seconds
    /// No live session for this long -> idle screen.
    pub idle_timeout: f64,
    /// Stop pulsing brightness after this long.
    pub blink_limit: f64,
    /// Blinking stops on keyboard/mouse input; it resumes after this long without input.
    pub blink_resume_idle: f64,
    /// Waiting-input longer than this -> idle.
    pub session_idle_threshold: f64,
    /// Waiting (input or idle) longer than this -> dormant: no card, no attention; 0 = off.
    pub dormant_after: f64,
    // content
    pub recent_max: usize,
    pub show_cost: bool,
    /// Show project names instead of session titles.
    pub privacy: bool,
    // paths
    pub claude_dir: PathBuf,
    pub events_file: PathBuf,
    pub limits_file: PathBuf,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            turzx: Turzx {
                port: "AUTO".into(),
                flip: false,
                saturation: 1.0,
                brightness: Brightness {
                    normal: 60,
                    dim: 10,
                    blink_high: 100,
                    blink_low: 35,
                },
            },
            ultrawide: Ultrawide {
                output: None,
                saturation: 1.0,
                brightness: Brightness {
                    normal: 100,
                    dim: 35,
                    blink_high: 100,
                    blink_low: 35,
                },
            },
            idle_timeout: 15.0 * 60.0,
            blink_limit: 10.0 * 60.0,
            blink_resume_idle: 60.0,
            session_idle_threshold: 30.0 * 60.0,
            dormant_after: 60.0 * 60.0,
            recent_max: 5,
            show_cost: true,
            privacy: false,
            claude_dir: paths::claude_dir(),
            events_file: paths::events_file(),
            limits_file: paths::limits_file(),
        }
    }
}

impl Config {
    /// Selected models saved by the `statusline` command: `models/` next to `limits_file`, which
    /// by default is `paths::models_dir()`.
    pub fn models_dir(&self) -> PathBuf {
        self.limits_file
            .parent()
            .map_or_else(paths::models_dir, |d| d.join("models"))
    }
    /// Sessions recorded by the plugin for opencode: `opencode/` next to `limits_file`, which by
    /// default is `paths::opencode_sessions_dir()`.
    pub fn opencode_sessions_dir(&self) -> PathBuf {
        self.limits_file
            .parent()
            .map_or_else(paths::opencode_sessions_dir, |d| d.join("opencode"))
    }
    pub fn sessions_dir(&self) -> PathBuf {
        self.claude_dir.join("sessions")
    }
    pub fn projects_dir(&self) -> PathBuf {
        self.claude_dir.join("projects")
    }

    /// Blinking of a display with these brightness levels.
    pub fn blink_settings(&self, brightness: &Brightness) -> BlinkSettings {
        BlinkSettings {
            brightness: brightness.normal,
            brightness_dim: brightness.dim,
            blink_high: brightness.blink_high,
            blink_low: brightness.blink_low,
            idle_timeout: self.idle_timeout,
            blink_limit: self.blink_limit,
            blink_resume_idle: self.blink_resume_idle,
        }
    }

    /// A tracker that reads the files named here.
    pub fn tracker(&self) -> Tracker {
        let mut tracker = Tracker::new(
            self.sessions_dir(),
            self.projects_dir(),
            Box::new(read_registry),
        )
        .with_limits(&self.limits_file)
        .with_models(self.models_dir())
        .with_opencode(self.opencode_sessions_dir());
        tracker.idle_threshold = self.session_idle_threshold;
        tracker.dormant_after = self.dormant_after;
        tracker.recent_max = self.recent_max;
        tracker
    }

    /// One snapshot of the current activity, from the same files the displays read.
    pub fn snapshot(&self, now: f64) -> ActivitySnapshot {
        let mut tracker = self.tracker();
        tracker.apply_events(&EventTail::new(&self.events_file, true).read());
        tracker.snapshot(now)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("config: cannot read {0}: {1}")]
    Read(PathBuf, std::io::Error),
    #[error("config: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("config: {0}")]
    Invalid(String),
}

/// Load `path` (default location when `None`); a missing file gives the defaults.
pub fn load(path: Option<&Path>) -> Result<Config, ConfigError> {
    let path = path
        .map(Path::to_path_buf)
        .unwrap_or_else(paths::config_file);
    let mut cfg = Config::default();
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(cfg),
        Err(e) => return Err(ConfigError::Read(path, e)),
    };
    apply(&mut cfg, &text)?;
    Ok(cfg)
}

/// One key with its value; `name` includes the table.
struct Entry<'a> {
    name: String,
    value: &'a Value,
}

impl Entry<'_> {
    fn bad(&self, what: &str) -> ConfigError {
        ConfigError::Invalid(format!("{} must be {what}", self.name))
    }

    fn num(&self) -> Result<f64, ConfigError> {
        match self.value {
            Value::Integer(i) => Ok(*i as f64),
            Value::Float(f) => Ok(*f),
            _ => Err(self.bad("a number")),
        }
    }

    fn boolean(&self) -> Result<bool, ConfigError> {
        self.value.as_bool().ok_or_else(|| self.bad("true/false"))
    }

    fn string(&self) -> Result<String, ConfigError> {
        let s = self.value.as_str().map(str::to_string);
        s.ok_or_else(|| self.bad("a string"))
    }

    fn path(&self) -> Result<PathBuf, ConfigError> {
        Ok(paths::expand_user(&self.string()?))
    }

    fn percent(&self) -> Result<u8, ConfigError> {
        let v = self.num()?;
        if (0.0..=100.0).contains(&v) {
            Ok(v as u8)
        } else {
            Err(self.bad("0..100"))
        }
    }

    fn saturation(&self) -> Result<f32, ConfigError> {
        let v = self.num()?;
        if (0.0..=4.0).contains(&v) {
            Ok(v as f32)
        } else {
            Err(self.bad("0.0..4.0"))
        }
    }

    fn ignored(&self) {
        tracing::warn!("config: unknown key {:?} ignored", self.name);
    }
}

fn apply(cfg: &mut Config, text: &str) -> Result<(), ConfigError> {
    let table: toml::Table = text.parse()?;
    for (key, value) in &table {
        let e = Entry {
            name: key.clone(),
            value,
        };
        match key.as_str() {
            "turzx" => apply_table(&e, |key, e| {
                let display = &mut cfg.turzx;
                match key {
                    "port" => display.port = e.string()?,
                    "flip" => display.flip = e.boolean()?,
                    "saturation" => display.saturation = e.saturation()?,
                    _ => apply_brightness(&mut display.brightness, key, e)?,
                }
                Ok(())
            })?,
            "ultrawide" => apply_table(&e, |key, e| {
                let display = &mut cfg.ultrawide;
                match key {
                    "output" => display.output = Some(e.string()?),
                    "saturation" => display.saturation = e.saturation()?,
                    _ => apply_brightness(&mut display.brightness, key, e)?,
                }
                Ok(())
            })?,
            "idle_timeout" => cfg.idle_timeout = e.num()?,
            "blink_limit" => cfg.blink_limit = e.num()?,
            "blink_resume_idle" => cfg.blink_resume_idle = e.num()?,
            "session_idle_threshold" => cfg.session_idle_threshold = e.num()?,
            "dormant_after" => cfg.dormant_after = e.num()?.max(0.0),
            "recent_max" => cfg.recent_max = e.num()?.max(0.0) as usize,
            "show_cost" => cfg.show_cost = e.boolean()?,
            "privacy" => cfg.privacy = e.boolean()?,
            "claude_dir" => cfg.claude_dir = e.path()?,
            "events_file" => cfg.events_file = e.path()?,
            "limits_file" => cfg.limits_file = e.path()?,
            // as in the files of claude-turzx and claude-ultrawide; ignoring them would go unnoticed
            "port" | "flip" | "panel_saturation" | "output" | "saturation" | "brightness"
            | "brightness_dim" | "blink_high" | "blink_low" => {
                return Err(ConfigError::Invalid(format!(
                    "{key} belongs in the table [turzx] or [ultrawide]"
                )));
            }
            _ => e.ignored(),
        }
    }
    Ok(())
}

fn apply_table(
    table: &Entry,
    mut set: impl FnMut(&str, &Entry) -> Result<(), ConfigError>,
) -> Result<(), ConfigError> {
    let entries = table.value.as_table().ok_or_else(|| table.bad("a table"))?;
    for (key, value) in entries {
        let name = format!("{}.{key}", table.name);
        set(key, &Entry { name, value })?;
    }
    Ok(())
}

fn apply_brightness(levels: &mut Brightness, key: &str, e: &Entry) -> Result<(), ConfigError> {
    match key {
        "brightness" => levels.normal = e.percent()?,
        "brightness_dim" => levels.dim = e.percent()?,
        "blink_high" => levels.blink_high = e.percent()?,
        "blink_low" => levels.blink_low = e.percent()?,
        _ => e.ignored(),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_keys_use_defaults_and_show_cost_can_be_disabled() {
        let mut cfg = Config::default();
        apply(
            &mut cfg,
            "show_cost = false\nidle_timeout = 60\nunknown = 1\n",
        )
        .unwrap();
        assert!(!cfg.show_cost);
        assert_eq!(cfg.idle_timeout, 60.0);
        assert_eq!(cfg.recent_max, 5);
        assert_eq!(cfg.turzx, Config::default().turzx);
        assert_eq!(cfg.ultrawide, Config::default().ultrawide);
    }

    #[test]
    fn each_display_has_its_own_table() {
        let mut cfg = Config::default();
        let text = "[turzx]\nflip = true\nsaturation = 2.4\nbrightness = 30\nunknown = 1\n\
                    [ultrawide]\noutput = \"HDMI-A-1\"\nblink_low = 50";
        apply(&mut cfg, text).unwrap();
        assert!(cfg.turzx.flip);
        assert_eq!((cfg.turzx.saturation, cfg.ultrawide.saturation), (2.4, 1.0));
        let (turzx, ultrawide) = (&cfg.turzx.brightness, &cfg.ultrawide.brightness);
        assert_eq!((turzx.normal, ultrawide.normal), (30, 100));
        assert_eq!((turzx.blink_low, ultrawide.blink_low), (35, 50));
        assert_eq!(cfg.ultrawide.output.as_deref(), Some("HDMI-A-1"));
        assert_eq!(cfg.blink_settings(&cfg.turzx.brightness).brightness, 30);
    }

    #[test]
    fn dormant_after_default_custom_and_off() {
        let mut cfg = Config::default();
        assert_eq!(cfg.dormant_after, 3600.0);
        apply(&mut cfg, "dormant_after = 7200").unwrap();
        assert_eq!(cfg.dormant_after, 7200.0);
        apply(&mut cfg, "dormant_after = 0").unwrap();
        assert_eq!(cfg.dormant_after, 0.0);
        assert!(apply(&mut cfg, "dormant_after = \"1h\"").is_err());
    }

    #[test]
    fn rejects_wrong_types_and_ranges() {
        let mut cfg = Config::default();
        let mut error = |text: &str| apply(&mut cfg, text).unwrap_err().to_string();
        assert_eq!(
            error("show_cost = 1"),
            "config: show_cost must be true/false"
        );
        assert_eq!(error("turzx = 1"), "config: turzx must be a table");
        assert_eq!(
            error("[turzx]\nport = 3"),
            "config: turzx.port must be a string"
        );
        assert_eq!(
            error("[ultrawide]\noutput = 3"),
            "config: ultrawide.output must be a string"
        );
        for display in ["turzx", "ultrawide"] {
            for key in ["brightness", "brightness_dim", "blink_high", "blink_low"] {
                let e = error(&format!("[{display}]\n{key} = 120"));
                assert_eq!(e, format!("config: {display}.{key} must be 0..100"));
            }
            let e = error(&format!("[{display}]\nsaturation = 4.5"));
            assert_eq!(e, format!("config: {display}.saturation must be 0.0..4.0"));
        }
    }

    #[test]
    fn rejects_the_layout_of_the_former_programs() {
        for line in ["flip = true", "panel_saturation = 2.4", "brightness = 30"] {
            let e = apply(&mut Config::default(), line).unwrap_err().to_string();
            assert!(e.contains("belongs in the table [turzx]"), "{e}");
        }
    }

    #[test]
    fn readme_example_shows_the_defaults() {
        let readme = include_str!("../../../README.md");
        let example = readme.split("```toml\n").nth(1).unwrap();
        let example = example.split("```").next().unwrap();
        // start from other values, so that a key missing in the example is noticed
        let levels = Brightness {
            normal: 1,
            dim: 1,
            blink_high: 1,
            blink_low: 1,
        };
        let mut cfg = Config {
            turzx: Turzx {
                port: "x".into(),
                flip: true,
                saturation: 9.0,
                brightness: levels.clone(),
            },
            ultrawide: Ultrawide {
                output: None, // commented out there
                saturation: 9.0,
                brightness: levels,
            },
            idle_timeout: 1.0,
            blink_limit: 1.0,
            blink_resume_idle: 1.0,
            session_idle_threshold: 1.0,
            dormant_after: 1.0,
            recent_max: 1,
            show_cost: false,
            privacy: true,
            ..Config::default()
        };
        apply(&mut cfg, example).unwrap();
        assert_eq!(cfg, Config::default());
    }

    #[test]
    fn missing_file_is_default() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = load(Some(&dir.path().join("nope.toml"))).unwrap();
        assert_eq!(cfg, Config::default());
        let p = dir.path().join("c.toml");
        std::fs::write(&p, "claude_dir = \"/tmp/x\"").unwrap();
        assert_eq!(
            load(Some(&p)).unwrap().sessions_dir(),
            PathBuf::from("/tmp/x/sessions")
        );
    }
}
