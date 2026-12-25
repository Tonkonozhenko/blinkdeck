//! Bundled typefaces and icons, unmodified from their releases (see `NOTICE`).

use std::borrow::Cow;

use claude_ultrawide_core::format::Family;
use claude_ultrawide_core::view::{StateIcon, SummaryKind};

macro_rules! font {
    ($name:literal) => {
        Cow::Borrowed(include_bytes!(concat!("../../assets/fonts/", $name, ".ttf")).as_slice())
    };
}

pub fn fonts() -> Vec<Cow<'static, [u8]>> {
    vec![
        font!("SofiaSansSemiCondensed-Medium"),
        font!("SofiaSansSemiCondensed-SemiBold"),
        font!("SofiaSansSemiCondensed-Bold"),
        font!("SofiaSansExtraCondensed-SemiBold"),
        font!("SofiaSansExtraCondensed-Bold"),
    ]
}

/// The bytes of an SVG file. They are passed to GPUI directly: with a path, a missing file would
/// draw nothing and report no error.
pub type Icon = &'static [u8];

macro_rules! icons {
    ($($name:ident = $file:literal;)*) => {
        $(pub const $name: Icon = include_bytes!(concat!("../../assets/icons/", $file, ".svg"));)*
    };
}

icons! {
    PERMISSION = "shield-exclamation-point";
    YOUR_TURN = "message-square-reply";
    QUESTION = "message-circle-question-mark";
    WORKING = "activity";
    LAYERS = "layers";
    MOON = "moon";
    FINISHED = "circle-check-big";
    PROJECT = "folder-git-2";
    OPUS = "gem";
    SONNET = "feather";
    HAIKU = "wind";
    FABLE = "sparkles";
    OTHER_MODEL = "cpu";
    TOKENS = "coins";
    COST = "circle-dollar-sign";
    LINES = "file-diff";
    DURATION = "timer";
    DATE = "calendar-days";
    WEEK = "calendar-range";
    GAUGE = "gauge";
    RESET = "rotate-ccw";
    SESSIONS = "terminal";
    REMOTE = "smartphone";
    EXPERIMENT = "flask-conical";
    WARNING = "triangle-exclamation-point";
}

pub fn state(icon: StateIcon) -> Icon {
    match icon {
        StateIcon::Permission => PERMISSION,
        StateIcon::YourTurn => YOUR_TURN,
        StateIcon::Question => QUESTION,
        StateIcon::Working => WORKING,
        StateIcon::BackgroundTasks => LAYERS,
        StateIcon::Idle => MOON,
    }
}

pub fn family(family: Family) -> Icon {
    match family {
        Family::Opus => OPUS,
        Family::Sonnet => SONNET,
        Family::Haiku => HAIKU,
        Family::Fable => FABLE,
        Family::Other => OTHER_MODEL,
    }
}

pub fn summary(kind: SummaryKind) -> Icon {
    match kind {
        SummaryKind::MoreSessions => LAYERS,
        SummaryKind::MoreFinished => FINISHED,
        SummaryKind::Dormant => MOON,
    }
}
