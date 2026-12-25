//! Decides what to show and at which brightness: dashboard or idle, and the blink phase.

use crate::model::ActivitySnapshot;

pub const BURN_IN_SHIFTS: [(i32, i32); 8] = [
    (0, 0),
    (4, -3),
    (-4, 3),
    (3, 4),
    (-3, -4),
    (5, 0),
    (-5, 0),
    (0, 5),
];
pub const BURN_IN_PERIOD: f64 = 300.0;

/// Brightness levels in percent, times in seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct BlinkSettings {
    pub brightness: u8,
    pub brightness_dim: u8,
    pub blink_high: u8,
    pub blink_low: u8,
    /// No live session for this long -> idle screen.
    pub idle_timeout: f64,
    /// A session that has waited longer than this no longer pulses.
    pub blink_limit: f64,
    /// After input, pulsing resumes once there was none for this long.
    pub blink_resume_idle: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dashboard,
    Idle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub mode: Mode,
    /// Highlight on sessions that need attention.
    pub borders: bool,
    /// Outer attention frame.
    pub outer: bool,
    pub brightness: u8,
    pub shift: (i32, i32),
}

/// A pure function of (snapshot, now, last input time) plus settings.
///
/// A session that needs attention makes the screen pulse at once. As soon as the user touches
/// keyboard or mouse after that, pulsing stops (the session keeps a steady highlight). If the user
/// then stays away for `blink_resume_idle` while the session still waits, pulsing resumes.
/// Pulsing stops for good after `blink_limit`. Without input times (`last_input` is `None`) it
/// simply pulses.
#[derive(Debug, Clone)]
pub struct BlinkController {
    pub settings: BlinkSettings,
}

impl BlinkController {
    pub fn new(settings: BlinkSettings) -> BlinkController {
        BlinkController { settings }
    }

    pub fn is_idle(&self, snap: &ActivitySnapshot, now: f64) -> bool {
        snap.live.is_empty()
            && snap
                .last_ended_at
                .is_none_or(|t| now - t > self.settings.idle_timeout)
    }

    pub fn should_pulse(&self, snap: &ActivitySnapshot, now: f64, last_input: Option<f64>) -> bool {
        let waiting: Vec<f64> = snap
            .attention()
            .iter()
            .map(|s| s.state_since)
            .filter(|since| now - since <= self.settings.blink_limit)
            .collect();
        if waiting.is_empty() {
            return false;
        }
        let Some(last_input) = last_input else {
            return true;
        };
        if now - last_input >= self.settings.blink_resume_idle {
            return true;
        }
        // no input since the session started waiting -> the user hasn't reacted yet
        waiting.iter().any(|since| last_input <= *since)
    }

    pub fn frame(&self, snap: &ActivitySnapshot, now: f64, last_input: Option<f64>) -> Frame {
        let cfg = &self.settings;
        if self.is_idle(snap, now) {
            let shift =
                BURN_IN_SHIFTS[(now / BURN_IN_PERIOD).floor() as usize % BURN_IN_SHIFTS.len()];
            return Frame {
                mode: Mode::Idle,
                borders: true,
                outer: false,
                brightness: cfg.brightness_dim,
                shift,
            };
        }
        if !self.should_pulse(snap, now, last_input) {
            return Frame {
                mode: Mode::Dashboard,
                borders: true,
                outer: false,
                brightness: cfg.brightness,
                shift: (0, 0),
            };
        }
        let on = (now * 2.0).floor() as i64 % 2 == 0; // toggles every 0.5 s -> 1 Hz blink
        Frame {
            mode: Mode::Dashboard,
            borders: on,
            outer: on,
            brightness: if on { cfg.blink_high } else { cfg.blink_low },
            shift: (0, 0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::mk;
    use crate::model::{DailyTotals, Session, SessionState};
    use chrono::NaiveDate;

    const NOW: f64 = 1_000_000.0;

    fn controller() -> BlinkController {
        BlinkController::new(BlinkSettings {
            brightness: 90,
            brightness_dim: 35,
            blink_high: 100,
            blink_low: 30,
            idle_timeout: 900.0,
            blink_limit: 600.0,
            blink_resume_idle: 60.0,
        })
    }

    fn snap(live: Vec<Session>, last_ended_at: Option<f64>) -> ActivitySnapshot {
        let day = NaiveDate::from_ymd_opt(2026, 12, 10).unwrap();
        ActivitySnapshot::new(
            NOW,
            live,
            vec![],
            DailyTotals::new(day),
            last_ended_at,
            None,
        )
    }

    /// One session needs permission for 42 s, one has waited for input for 185 s, one works.
    fn attention() -> ActivitySnapshot {
        snap(
            vec![
                mk("b", SessionState::NeedsPermission, NOW - 600.0, NOW - 42.0),
                mk("a", SessionState::WaitingInput, NOW - 900.0, NOW - 185.0),
                mk("c", SessionState::Working, NOW - 70.0, NOW - 70.0),
            ],
            None,
        )
    }

    #[test]
    fn pulses_at_1hz_and_stops_after_limit() {
        let bc = controller(); // no input times -> plain blinking
        let snap = attention();
        let phases: Vec<Frame> = (0..8)
            .map(|i| bc.frame(&snap, NOW + f64::from(i) * 0.25, None))
            .collect();
        let pattern = [true, true, false, false, true, true, false, false];
        assert_eq!(phases.iter().map(|f| f.outer).collect::<Vec<_>>(), pattern);
        assert_eq!(
            phases.iter().map(|f| f.borders).collect::<Vec<_>>(),
            pattern
        );
        let levels: std::collections::BTreeSet<u8> = phases.iter().map(|f| f.brightness).collect();
        assert_eq!(levels, [30, 100].into());

        let f = bc.frame(&snap, NOW - 42.0 + 600.0 + 1.0, None);
        assert!(f.borders && !f.outer && f.brightness == 90); // steady highlight
    }

    #[test]
    fn input_stops_blinking_and_idle_resumes_it() {
        let snap = attention();
        let bc = controller();
        // the user has been away since before the sessions started waiting
        assert!(bc.should_pulse(&snap, NOW, Some(NOW - 300.0)));

        let f = bc.frame(&snap, NOW, Some(NOW)); // starts typing
        assert!(f.borders && !f.outer && f.brightness == 90);

        // stopped typing 3 s later, still not answered
        assert!(!bc.should_pulse(&snap, NOW + 30.0, Some(NOW + 3.0)));
        assert!(bc.should_pulse(&snap, NOW + 63.0, Some(NOW + 3.0)));
    }

    #[test]
    fn idle_mode_after_timeout_and_wake() {
        let bc = controller();
        let empty = snap(vec![], Some(NOW - 180.0));
        assert_eq!(bc.frame(&empty, NOW, None).mode, Mode::Dashboard); // ended 3 min ago
        let idle = bc.frame(&empty, NOW - 180.0 + 901.0, None);
        assert_eq!((idle.mode, idle.brightness), (Mode::Idle, 35));
        assert_eq!(
            bc.frame(&attention(), NOW + 10_000.0, None).mode,
            Mode::Dashboard
        );
    }

    #[test]
    fn only_dormant_sessions_is_idle() {
        let mut snap = attention();
        snap.dormant = std::mem::take(&mut snap.live);
        assert_eq!(controller().frame(&snap, NOW, None).mode, Mode::Idle);
    }

    #[test]
    fn idle_picture_moves_every_five_minutes() {
        let (bc, snap) = (controller(), snap(vec![], None));
        let shift = |t: f64| bc.frame(&snap, t, None).shift;
        for i in 0..8 {
            let t = f64::from(i) * BURN_IN_PERIOD;
            assert_ne!(shift(t), shift(t + BURN_IN_PERIOD));
        }
    }
}
