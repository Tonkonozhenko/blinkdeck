//! Texts for the screen.

use chrono::{DateTime, Local, TimeZone};
use claude_activity::model::Harness;

/// `U+2212`, as wide as the plus sign.
const MINUS: char = '\u{2212}';

/// A duration as one or two numbers with their unit: `42 s`, `18 min`, `1 h 4 min`, `2 d 3 h`.
pub fn duration_parts(seconds: f64) -> Vec<(u64, &'static str)> {
    let s = seconds.max(0.0) as u64;
    let (minutes, hours, days) = (s / 60, s / 3600, s / 86400);
    let (first, second) = if s < 60 {
        return vec![(s, "s")];
    } else if minutes < 60 {
        return vec![(minutes, "min")];
    } else if hours < 24 {
        ((hours, "h"), (minutes % 60, "min"))
    } else {
        ((days, "d"), (hours % 24, "h"))
    };
    let mut parts = vec![first];
    parts.extend(Some(second).filter(|(n, _)| *n > 0));
    parts
}

pub fn duration(seconds: f64) -> String {
    let parts = duration_parts(seconds);
    let parts: Vec<String> = parts
        .iter()
        .map(|(n, unit)| format!("{n} {unit}"))
        .collect();
    parts.join(" ")
}

/// `840`, `8.4k`, `312k`, `1.4M`, `124M`.
pub fn compact(n: u64) -> String {
    let f = n as f64;
    match n {
        0..1000 => n.to_string(),
        1000..9950 => format!("{:.1}k", f / 1e3),
        9950..999_500 => format!("{:.0}k", f / 1e3),
        999_500..9_950_000 => format!("{:.1}M", f / 1e6),
        _ => format!("{:.0}M", f / 1e6),
    }
}

pub fn cost(usd: f64) -> String {
    format!("${usd:.2}")
}

pub fn added(lines: u64) -> String {
    format!("+{}", compact(lines))
}

pub fn removed(lines: u64) -> String {
    format!("{MINUS}{}", compact(lines))
}

/// The shell command that continues a session in the directory where its harness finds it.
pub fn resume_command(harness: Harness, dir: Option<&str>, session_id: &str) -> String {
    let quote = |s| shlex::try_quote(s).ok();
    let id = quote(session_id).unwrap_or_default();
    let resume = match harness {
        Harness::ClaudeCode => format!("claude --resume {id}"),
        Harness::OpenCode => format!("opencode --session {id}"),
    };
    match dir.and_then(quote) {
        Some(dir) => format!("cd {dir} && {resume}"),
        None => resume,
    }
}

/// `1 session`, `9 sessions`.
pub fn count(n: u64, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

/// `resets in 2 h 10 min`, never less than a minute.
pub fn resets_in(resets_at: f64, now: f64) -> String {
    format!("resets in {}", duration((resets_at - now).max(60.0)))
}

/// `resets Mon 09:00`.
pub fn resets_on(resets_at: f64) -> String {
    format!("resets {}", local(resets_at, "%a %H:%M"))
}

/// Local time of an epoch timestamp in a `strftime` format.
pub fn local(ts: f64, format: &str) -> String {
    let time: Option<DateTime<Local>> = Local.timestamp_opt(ts.floor() as i64, 0).single();
    time.map(|t| t.format(format).to_string())
        .unwrap_or_default()
}

/// Model family, for its icon and colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    Opus,
    Sonnet,
    Haiku,
    Fable,
    Other,
}

const FAMILIES: [(&str, &str, Family); 4] = [
    ("opus", "Opus", Family::Opus),
    ("sonnet", "Sonnet", Family::Sonnet),
    ("haiku", "Haiku", Family::Haiku),
    ("fable", "Fable", Family::Fable),
];

/// Family and short name of a model id: `claude-opus-5-5[1m]` is `Opus 5.5`. An unknown family
/// keeps its id without `claude-`.
pub fn model(id: &str) -> (Family, String) {
    let id = id.split('[').next().unwrap_or_default().to_lowercase();
    let id = id.rsplit('/').next().unwrap_or_default();
    let Some((key, name, family)) = FAMILIES.into_iter().find(|(key, ..)| id.contains(key)) else {
        let rest = id.strip_prefix("claude-").unwrap_or(id);
        return (Family::Other, rest.to_string());
    };
    // the version is one or two short numbers, after the family or, in old ids, before it;
    // a longer number is a date
    let (before, after) = id.split_once(key).unwrap_or_default();
    let version = |s: &str| -> Vec<String> {
        s.split('-')
            .filter(|p| !p.is_empty())
            .skip_while(|p| *p == "claude")
            .take_while(|p| p.len() <= 2 && p.bytes().all(|b| b.is_ascii_digit()))
            .map(str::to_string)
            .collect()
    };
    let numbers = Some(version(after))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| version(before));
    (
        family,
        format!("{name} {}", numbers.join(".")).trim().into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_command_quotes_the_directory() {
        let claude = Harness::ClaudeCode;
        let words = |dir| shlex::split(&resume_command(claude, Some(dir), "7f3c")).unwrap();
        for dir in ["/home/u/shop", "/home/u/my shop", "/home/u/it's $HOME"] {
            assert_eq!(words(dir), ["cd", dir, "&&", "claude", "--resume", "7f3c"]);
        }
        assert_eq!(
            resume_command(claude, Some("/home/u/shop"), "7f3c"),
            "cd /home/u/shop && claude --resume 7f3c"
        );
        assert_eq!(resume_command(claude, None, "7f3c"), "claude --resume 7f3c");
        assert_eq!(
            resume_command(Harness::OpenCode, Some("/home/u/shop"), "ses_7f3c"),
            "cd /home/u/shop && opencode --session ses_7f3c"
        );
    }

    #[test]
    fn durations() {
        for (seconds, text) in [
            (-5.0, "0 s"),
            (42.9, "42 s"),
            (18.0 * 60.0 + 5.0, "18 min"),
            (3600.0, "1 h"),
            (3840.0, "1 h 4 min"),
            (2.0 * 86400.0 + 3.0 * 3600.0 + 60.0, "2 d 3 h"),
        ] {
            assert_eq!(duration(seconds), text);
        }
    }

    #[test]
    fn numbers() {
        for (n, text) in [
            (840, "840"),
            (8_400, "8.4k"),
            (9_960, "10k"),
            (312_400, "312k"),
            (999_600, "1.0M"),
            (1_400_000, "1.4M"),
            (123_800_000, "124M"),
        ] {
            assert_eq!(compact(n), text);
        }
        assert_eq!((added(1234), removed(530)), ("+1.2k".into(), "−530".into()));
        assert_eq!(count(1, "session"), "1 session");
    }

    #[test]
    fn resets() {
        assert_eq!(resets_in(7800.0, 0.0), "resets in 2 h 10 min");
        assert_eq!(resets_in(20.0, 0.0), "resets in 1 min");
        let at = Local.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap();
        assert_eq!(resets_on(at.timestamp() as f64), "resets Mon 09:00");
    }

    #[test]
    fn models() {
        for (id, family, name) in [
            ("claude-opus-5-5", Family::Opus, "Opus 5.5"),
            ("claude-opus-5-5[1m]", Family::Opus, "Opus 5.5"),
            ("claude-haiku-4-5-20251001", Family::Haiku, "Haiku 4.5"),
            ("claude-3-5-sonnet-20241022", Family::Sonnet, "Sonnet 3.5"),
            ("claude-fable-5", Family::Fable, "Fable 5"),
            ("sonnet", Family::Sonnet, "Sonnet"),
            ("claude-next-1", Family::Other, "next-1"),
        ] {
            assert_eq!(model(id), (family, name.to_string()));
        }
    }
}
