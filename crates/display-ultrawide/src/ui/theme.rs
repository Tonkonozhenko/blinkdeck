//! Colours, sizes and typefaces. Surfaces are dark and nearly neutral; only small parts such as icons
//! are vivid, and tiles of sessions that need attention.

use claude_activity::model::SessionState;
use display_ultrawide_core::format::Family;
use display_ultrawide_core::view::Level;
use gpui::{FontWeight, Hsla, Rgba};

/// `0xRRGGBB`.
pub type Color = u32;

pub const BACKGROUND: Color = 0x05070D;
pub const CARD: Color = 0x10141C;
/// Background of something clickable below the pointer.
pub const HOVER: Color = 0x232C3D;
/// Background of the button whose list is open.
pub const ACTIVE: Color = 0x1B2A48;
pub const TRACK: Color = 0x232936;
pub const TEXT: Color = 0xE8ECF5;
pub const MUTED: Color = 0xA3AEC4;
pub const WHITE: Color = 0xFFFFFF;

// icons and small texts
pub const NEUTRAL: Color = 0x8E99B3;
pub const PROJECT: Color = 0xFFC24A;
pub const BLUE: Color = 0x5C9DFF;
pub const VIOLET: Color = 0xB18CFF;
pub const TEAL: Color = 0x2FD0E6;
pub const LIME: Color = 0x9BE04A;
pub const PINK: Color = 0xFF7AB8;
pub const GREEN: Color = 0x3DDC84;
pub const RED: Color = 0xFF6B6B;
pub const ORANGE: Color = 0xFF9F5A;
pub const GREY: Color = 0xA6A3B5;

pub const RED_SIGNAL: Color = 0xC9493F;
pub const AMBER_SIGNAL: Color = 0xD9A03A;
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
    /// The line of details.
    pub details: f32,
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
    details: 24.0,
    details_gap: 10.0,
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
    details: 25.0,
    details_gap: 12.0,
};

pub struct TileColors {
    pub tile: Color,
    pub block: Color,
    /// Background of a button in the tile below the pointer.
    pub hover: Color,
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
    let filled = |tile, block, hover, text| TileColors {
        tile,
        block,
        hover,
        icon: text,
        label: text,
        title: text,
        details: text,
        filled: true,
    };
    match state {
        SessionState::NeedsPermission => filled(0xB8382F, 0x8F2820, 0x6B1D17, WHITE),
        SessionState::WaitingInput => filled(AMBER_SIGNAL, 0xB57F22, 0x93651A, ON_AMBER),
        SessionState::Working => TileColors {
            tile: 0x10151F,
            block: 0x16233D,
            hover: 0x2A4170,
            icon: BLUE,
            label: BLUE,
            title: TEXT,
            details: 0xB4BED2,
            filled: false,
        },
        SessionState::Idle => TileColors {
            tile: 0x121217,
            block: 0x1D1C25,
            hover: 0x3A3849,
            icon: GREY,
            label: GREY,
            title: 0xC9C7D1,
            details: 0xA09EAC,
            filled: false,
        },
    }
}

pub fn frame(state: SessionState) -> Color {
    match state {
        SessionState::NeedsPermission => RED_SIGNAL,
        _ => AMBER_SIGNAL,
    }
}

pub fn level(level: Level) -> Color {
    match level {
        Level::Low => GREEN,
        Level::Medium => AMBER_SIGNAL,
        Level::High => RED_SIGNAL,
    }
}

pub fn family(family: Family) -> Color {
    match family {
        Family::Opus => VIOLET,
        Family::Sonnet => BLUE,
        Family::Haiku => LIME,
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
