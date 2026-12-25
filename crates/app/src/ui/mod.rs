//! Draws a [`View`] with GPUI. All rules about what is shown where are in the core crate.

mod assets;
mod status;
mod theme;
mod tiles;

use claude_ultrawide_core::view::{GAP, HEIGHT, PADDING, RAIL_WIDTH, Screen, View, WIDTH};
use gpui::{
    App, Context, Div, FontWeight, IntoElement, ParentElement, Render, SharedString, Styled, Svg,
    TextRenderingMode, Window, div, px, svg,
};

use assets::Icon;
use theme::{Color, Picture};

/// Load the typefaces; call once before the first window opens.
pub fn init(cx: &mut App) {
    if let Err(e) = cx.text_system().add_fonts(assets::fonts()) {
        tracing::error!("cannot load the bundled fonts: {e}");
    }
    // the panel is mounted rotated, so its subpixels are not side by side
    cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
}

/// The root element of the dashboard window.
pub struct DashboardUi {
    pub view: View,
}

impl Render for DashboardUi {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let view = &self.view;
        let paint = Paint(Picture {
            brightness: view.brightness,
            saturation: view.saturation,
        });
        let root = div()
            .relative()
            .flex_none()
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .overflow_hidden()
            .bg(paint.color(theme::BACKGROUND))
            .font_family(theme::TEXT_FAMILY)
            .font_weight(theme::MEDIUM);
        let root = match &view.screen {
            Screen::Dashboard(d) => {
                let (w, h) = d.grid.tile_size();
                let tiles = d.tiles.iter().enumerate().map(|(i, tile)| {
                    let (x, y) = d.grid.position(i);
                    let tile = paint.tile(tile, d.grid).w(px(w)).h(px(h));
                    tile.absolute().left(px(x)).top(px(y))
                });
                let rail = paint.rail(&d.status).absolute();
                root.children(tiles).child(
                    rail.top(px(PADDING))
                        .right(px(PADDING))
                        .w(px(RAIL_WIDTH))
                        .h(px(HEIGHT - 2.0 * PADDING))
                        .gap(px(GAP)),
                )
            }
            Screen::Idle(idle) => root.child(paint.idle(idle)),
        };
        let frame = view.frame.map(|state| {
            div()
                .absolute()
                .inset_0()
                .border(px(theme::FRAME_WIDTH))
                .border_color(paint.color(theme::frame(state)))
        });
        // a configured output can have another size
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(paint.color(theme::BACKGROUND))
            .child(root.children(frame))
    }
}

/// Builds elements in the colours of the current picture.
#[derive(Clone, Copy)]
struct Paint(Picture);

impl Paint {
    fn color(self, color: Color) -> gpui::Hsla {
        self.0.color(color)
    }

    fn icon(self, icon: Icon, size: f32, color: Color) -> Svg {
        svg()
            .data(icon)
            .flex_none()
            .size(px(size))
            .text_color(self.color(color))
    }

    /// Text on one line, never cut.
    fn text(self, text: impl Into<SharedString>, color: Color) -> Div {
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_color(self.color(color))
            .child(text.into())
    }

    /// Text that gives way to its neighbours and ends with an ellipsis if it does not fit.
    fn cut_text(self, text: impl Into<SharedString>, color: Color) -> Div {
        div()
            .min_w_0()
            .truncate()
            .text_color(self.color(color))
            .child(text.into())
    }

    /// Narrow numerals; `line_height` is relative to the size.
    fn number(
        self,
        text: impl Into<SharedString>,
        color: Color,
        size: f32,
        line_height: f32,
        weight: FontWeight,
    ) -> Div {
        self.text(text, color)
            .font_family(theme::NUMBER_FAMILY)
            .font_weight(weight)
            .text_size(px(size))
            .line_height(px(size * line_height))
    }
}

/// A row with vertically centred children.
fn row(gap: f32) -> Div {
    div().flex().items_center().gap(px(gap))
}
