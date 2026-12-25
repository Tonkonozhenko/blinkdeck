//! Colours, sizes and typefaces (design decisions 6 and 9).

use claude_activity::model::SessionState;
use claude_ultrawide_core::format::Family;
use claude_ultrawide_core::view::Level;
use gpui::{FontWeight, Hsla, Rgba};

/// `0xRRGGBB`.
pub type Color = u32;

pub const BACKGROUND: Color = 0x05070D;
pub const CARD: Color = 0x141821;
pub const CLOCK_CARD: Color = 0x1E1B33;
pub const TRACK: Color = 0x2A3040;
pub const TEXT: Color = 0xE8ECF5;
pub const MUTED: Color = 0xA3AEC4;
pub const WHITE: Color = 0xFFFFFF;

// icons and small texts
pub const NEUTRAL: Color = 0x8E99B3;
pub const PROJECT: Color = 0xC9AB6E;
pub const BLUE: Color = 0x8FAEE6;
pub const VIOLET: Color = 0xB3A0D6;
pub const TEAL: Color = 0x7DB7C4;
pub const OLIVE: Color = 0xA5BC7C;
pub const PINK: Color = 0xCC97B1;
pub const GREEN: Color = 0x7DB89E;
pub const ROSE: Color = 0xD08F89;
pub const GREY: Color = 0xA6A3B5;

const RED_SIGNAL: Color = 0xC9493F;
pub const AMBER_SIGNAL: Color = 0xD9A03A;
const GREEN_SIGNAL: Color = 0x5FA98A;
pub const ON_AMBER: Color = 0x1F1300;

pub const TEXT_FAMILY: &str = "Sofia Sans Semi Condensed";
pub const NUMBER_FAMILY: &str = "Sofia Sans Extra Condensed";
pub const MEDIUM: FontWeight = FontWeight(500.0);
pub const SEMIBOLD: FontWeight = FontWeight(600.0);
pub const BOLD: FontWeight = FontWeight(700.0);

pub const TILE_RADIUS: f32 = 16.0;
pub const FRAME_WIDTH: f32 = 8.0;

/// Sizes that differ between the two tile sizes.
pub struct TileSizes {
    pub block: f32,
    pub state_icon: f32,
    pub padding_y: f32,
    pub padding_left: f32,
    pub padding_right: f32,
    pub label_gap: f32,
    pub title: f32,
    pub number: f32,
    pub unit: f32,
    pub details_gap: f32,
}

pub const WIDE: TileSizes = TileSizes {
    block: 96.0,
    state_icon: 60.0,
    padding_y: 14.0,
    padding_left: 16.0,
    padding_right: 18.0,
    label_gap: 10.0,
    title: 34.0,
    number: 62.0,
    unit: 31.0,
    details_gap: 13.0,
};

pub const NARROW: TileSizes = TileSizes {
    block: 76.0,
    state_icon: 44.0,
    padding_y: 12.0,
    padding_left: 14.0,
    padding_right: 14.0,
    label_gap: 6.0,
    title: 27.0,
    number: 40.0,
    unit: 20.0,
    details_gap: 14.0,
};

pub struct TileColors {
    pub tile: Color,
    pub block: Color,
    pub icon: Color,
    pub label: Color,
    pub title: Color,
    pub details: Color,
    /// The tile is filled with its state colour: everything in it has the text colour.
    pub filled: bool,
}

impl TileColors {
    /// Colour of a small icon or text that has its own colour in dark tiles.
    pub fn accent(&self, color: Color) -> Color {
        if self.filled { self.details } else { color }
    }
}

pub fn state(state: SessionState) -> TileColors {
    let filled = |tile, block, text| TileColors {
        tile,
        block,
        icon: text,
        label: text,
        title: text,
        details: text,
        filled: true,
    };
    match state {
        SessionState::NeedsPermission => filled(0xB8382F, 0x8F2820, WHITE),
        SessionState::WaitingInput => filled(AMBER_SIGNAL, 0xB57F22, ON_AMBER),
        SessionState::Working => TileColors {
            tile: 0x151D2E,
            block: 0x263C66,
            icon: 0xA9C3F2,
            label: BLUE,
            title: TEXT,
            details: 0xB4BED2,
            filled: false,
        },
        SessionState::Idle => TileColors {
            tile: 0x19191F,
            block: 0x2E2D38,
            icon: GREY,
            label: GREY,
            title: 0xC9C7D1,
            details: 0xA09EAC,
            filled: false,
        },
    }
}

pub const FINISHED: TileColors = TileColors {
    tile: 0x131E1B,
    block: 0x1E4236,
    icon: 0x8CCBB0,
    label: GREEN,
    title: 0xC8D6D0,
    details: 0x9DB0A8,
    filled: false,
};

pub fn frame(state: SessionState) -> Color {
    match state {
        SessionState::NeedsPermission => RED_SIGNAL,
        _ => AMBER_SIGNAL,
    }
}

pub fn level(level: Level) -> Color {
    match level {
        Level::Low => GREEN_SIGNAL,
        Level::Medium => AMBER_SIGNAL,
        Level::High => RED_SIGNAL,
    }
}

pub fn family(family: Family) -> Color {
    match family {
        Family::Opus => VIOLET,
        Family::Sonnet => TEAL,
        Family::Haiku => OLIVE,
        Family::Fable => PINK,
        Family::Other => NEUTRAL,
    }
}

/// Brightness and saturation of the picture. Every colour goes through it, because the backlight
/// cannot be controlled.
#[derive(Debug, Clone, Copy)]
pub struct Picture {
    /// Percent.
    pub brightness: u8,
    /// 1.0 = unchanged.
    pub saturation: f32,
}

impl Picture {
    pub fn color(self, color: Color) -> Hsla {
        let [_, r, g, b] = color.to_be_bytes().map(|c| f32::from(c) / 255.0);
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let brightness = f32::from(self.brightness) / 100.0;
        let adjust = |c: f32| (luma + (c - luma) * self.saturation).clamp(0.0, 1.0) * brightness;
        let (r, g, b) = (adjust(r), adjust(g), adjust(b));
        Rgba { r, g, b, a: 1.0 }.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adjusted(brightness: u8, saturation: f32, color: Color) -> [u8; 3] {
        let picture = Picture {
            brightness,
            saturation,
        };
        let c = Rgba::from(picture.color(color));
        [c.r, c.g, c.b].map(|c| (c * 255.0).round() as u8)
    }

    #[test]
    fn picture_adjusts_brightness_and_saturation() {
        assert_eq!(adjusted(100, 1.0, 0xC9493F), [0xC9, 0x49, 0x3F]);
        assert_eq!(adjusted(50, 1.0, 0xC86432), [100, 50, 25]);
        assert_eq!(adjusted(0, 1.0, 0xFFFFFF), [0, 0, 0]);
        let [r, g, b] = adjusted(100, 0.0, 0xC86432);
        assert!(r == g && g == b);
        let [r, _, b] = adjusted(100, 2.0, 0xA08070);
        assert!(r > 0xA0 && b < 0x70);
    }
}
