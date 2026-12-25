//! User configuration (`~/.config/claude-ultrawide/config.toml`); every key is optional.

use std::path::{Path, PathBuf};

use crate::paths;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    // monitor
    /// Output name such as `HDMI-A-1`; `None` finds the monitor by model or size.
    pub output: Option<String>,
    /// Colour saturation of the picture; 1.0 = unchanged.
    pub saturation: f32,
    // brightness of the picture, percent (the backlight cannot be controlled)
    pub brightness: u8,
    pub brightness_dim: u8,
    pub blink_high: u8,
    pub blink_low: u8,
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
            output: None,
            saturation: 1.0,
            brightness: 100,
            brightness_dim: 35,
            blink_high: 100,
            blink_low: 35,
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
    /// Selected models saved by `claude-ultrawide statusline`: `models/` next to `limits_file`, which
    /// by default is `paths::models_dir()`.
    pub fn models_dir(&self) -> PathBuf {
        self.limits_file
            .parent()
            .map_or_else(crate::paths::models_dir, |d| d.join("models"))
    }
    pub fn sessions_dir(&self) -> PathBuf {
        self.claude_dir.join("sessions")
    }
    pub fn projects_dir(&self) -> PathBuf {
        self.claude_dir.join("projects")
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

fn apply(cfg: &mut Config, text: &str) -> Result<(), ConfigError> {
    let table: toml::Table = text.parse()?;
    let bad = |key: &str, what: &str| ConfigError::Invalid(format!("{key} must be {what}"));
    for (key, value) in &table {
        let k = key.as_str();
        let num = || match value {
            toml::Value::Integer(i) => Ok(*i as f64),
            toml::Value::Float(f) => Ok(*f),
            _ => Err(bad(k, "a number")),
        };
        let boolean = || value.as_bool().ok_or_else(|| bad(k, "true/false"));
        let string = || {
            value
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| bad(k, "a string"))
        };
        let percent = || {
            let v = num()?;
            if (0.0..=100.0).contains(&v) {
                Ok(v as u8)
            } else {
                Err(bad(k, "0..100"))
            }
        };
        match k {
            "output" => cfg.output = Some(string()?),
            "saturation" => {
                let v = num()?;
                if !(0.0..=4.0).contains(&v) {
                    return Err(bad(k, "0.0..4.0"));
                }
                cfg.saturation = v as f32;
            }
            "brightness" => cfg.brightness = percent()?,
            "brightness_dim" => cfg.brightness_dim = percent()?,
            "blink_high" => cfg.blink_high = percent()?,
            "blink_low" => cfg.blink_low = percent()?,
            "idle_timeout" => cfg.idle_timeout = num()?,
            "blink_limit" => cfg.blink_limit = num()?,
            "blink_resume_idle" => cfg.blink_resume_idle = num()?,
            "session_idle_threshold" => cfg.session_idle_threshold = num()?,
            "dormant_after" => cfg.dormant_after = num()?.max(0.0),
            "recent_max" => cfg.recent_max = num()?.max(0.0) as usize,
            "show_cost" => cfg.show_cost = boolean()?,
            "privacy" => cfg.privacy = boolean()?,
            "claude_dir" => cfg.claude_dir = paths::expand_user(&string()?),
            "events_file" => cfg.events_file = paths::expand_user(&string()?),
            "limits_file" => cfg.limits_file = paths::expand_user(&string()?),
            _ => tracing::warn!("config: unknown key {k:?} ignored"),
        }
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
            "show_cost = false\nbrightness = 80\nidle_timeout = 60\nunknown = 1\n",
        )
        .unwrap();
        assert!(!cfg.show_cost);
        assert_eq!(cfg.brightness, 80);
        assert_eq!(cfg.idle_timeout, 60.0);
        assert_eq!(cfg.blink_low, 35);
        assert_eq!(cfg.recent_max, 5);
        assert_eq!((cfg.brightness_dim, cfg.blink_high), (35, 100));
        assert_eq!(cfg.output, None);
        assert_eq!(cfg.saturation, 1.0);
        apply(&mut cfg, "output = \"HDMI-A-1\"\nsaturation = 2.4").unwrap();
        assert_eq!(cfg.output.as_deref(), Some("HDMI-A-1"));
        assert_eq!(cfg.saturation, 2.4);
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
        assert!(apply(&mut cfg, "show_cost = 1").is_err());
        assert!(apply(&mut cfg, "output = 3").is_err());
        assert!(apply(&mut cfg, "saturation = 4.5").is_err());
        for key in ["brightness", "brightness_dim", "blink_high", "blink_low"] {
            let e = apply(&mut cfg, &format!("{key} = 120")).unwrap_err();
            assert_eq!(e.to_string(), format!("config: {key} must be 0..100"));
        }
    }

    #[test]
    fn readme_example_shows_the_defaults() {
        let readme = include_str!("../../../README.md");
        let example = readme.split("```toml\n").nth(1).unwrap();
        let example = example.split("```").next().unwrap();
        // start from other values, so that a key missing in the example is noticed
        let mut cfg = Config {
            saturation: 9.0,
            brightness: 1,
            brightness_dim: 1,
            blink_high: 1,
            blink_low: 1,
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
        assert_eq!(cfg.brightness, 100);
        let p = dir.path().join("c.toml");
        std::fs::write(&p, "claude_dir = \"/tmp/x\"").unwrap();
        assert_eq!(
            load(Some(&p)).unwrap().sessions_dir(),
            PathBuf::from("/tmp/x/sessions")
        );
    }
}
