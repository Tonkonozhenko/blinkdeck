//! The tiles of the session area.

use display_ultrawide_core::format::Family;
use display_ultrawide_core::view::{Grid, ModelName, SessionTile, Stop, Tile};
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Div, ParentElement, SharedString, Styled, div, px, relative};

use super::assets::{self, Icon};
use super::theme::{self, Color, TileColors, TileSizes};
use super::{Click, OnClick, Paint, row};

/// The button below the state icon.
const STOP_HEIGHT: f32 = 44.0;
/// Icons in the line of details.
const DETAIL_ICON: f32 = 24.0;
/// Between such an icon and its text.
const DETAIL_GAP: f32 = 5.0;
/// Of a model name that can be cut, with its icon.
const MODEL_MIN: f32 = 110.0;
/// Line height of the large numbers, relative to their size.
const NUMBER_LINE: f32 = 0.9;
/// Distance from the bottom of such a line to its baseline, relative to the size: ascent 0.9 and
/// descent 0.3 of both typefaces, centred in the line.
const NUMBER_BASELINE: f32 = 0.3 - (1.2 - NUMBER_LINE) / 2.0;

impl Paint {
    pub fn tile(self, tile: &Tile, grid: Grid, on_click: &OnClick) -> Div {
        let sizes = match grid {
            Grid::TwoColumns => &theme::WIDE,
            Grid::ThreeColumns => &theme::NARROW,
        };
        match tile {
            Tile::Session(s) => self.session(s, grid, sizes, on_click),
            Tile::NoSessions(ago) => self.no_sessions(ago.as_deref(), sizes),
            Tile::More(text) => self.more(text),
        }
    }

    fn session(self, s: &SessionTile, grid: Grid, sizes: &TileSizes, on_click: &OnClick) -> Div {
        let colors = theme::state(s.state);
        let accent = |color| colors.accent(color);
        let label = self
            .label(s.label, colors.label, sizes)
            .children(s.detail.as_ref().map(|d| {
                self.cut_text(d.clone(), colors.details)
                    .font_weight(theme::MEDIUM)
            }))
            .children(
                s.remote
                    .then(|| self.icon(assets::REMOTE, 24.0, accent(theme::PINK))),
            )
            .children(s.experiment.then(|| {
                let color = accent(theme::LIME);
                row(4.0)
                    .flex_none()
                    .child(self.icon(assets::EXPERIMENT, 23.0, color))
                    .child(self.text("EXP", color))
            }))
            .children(s.harness.map(|h| {
                self.text(h, colors.details)
                    .flex_none()
                    .font_weight(theme::MEDIUM)
            }));
        let parts = s.elapsed.iter().map(|(n, unit)| {
            let number = self.number(
                n.to_string(),
                colors.title,
                sizes.number,
                NUMBER_LINE,
                theme::BOLD,
            );
            let unit = self
                .number(
                    *unit,
                    colors.title,
                    sizes.unit,
                    NUMBER_LINE,
                    theme::SEMIBOLD,
                )
                .mb(px(NUMBER_BASELINE * (sizes.number - sizes.unit)));
            div()
                .flex()
                .items_end()
                .gap(px(4.0))
                .child(number)
                .child(unit)
        });
        let elapsed = div().flex().flex_none().gap(px(6.0)).children(parts);

        let detail = |icon, color, text: &String| {
            self.detail(icon, accent(color), text.clone(), colors.details)
        };
        let lines = s.lines.as_ref().map(|(added, removed)| {
            row(DETAIL_GAP)
                .flex_none()
                .child(self.icon(assets::LINES, DETAIL_ICON, accent(theme::ORANGE)))
                .child(self.text(added.clone(), accent(theme::GREEN)))
                .child(self.text(removed.clone(), accent(theme::RED)))
        });
        let details = self
            .details(&s.project, &colors, sizes)
            .children(s.model.as_ref().map(|m| self.model(m, &colors)))
            .children(
                s.tokens
                    .as_ref()
                    .map(|t| detail(assets::TOKENS, theme::TEAL, t)),
            )
            .children(
                s.cost
                    .as_ref()
                    .map(|c| detail(assets::COST, theme::GREEN, c)),
            )
            .children(lines);
        let details = if s.stop == Stop::Asking {
            self.stop_question(s, &colors, on_click)
        } else {
            details
        };
        let offered = s.can_stop && matches!(s.stop, Stop::Offered | Stop::Failed);
        let stop = offered.then(|| {
            let button = div()
                .flex()
                .w_full()
                .h(px(STOP_HEIGHT))
                .items_center()
                .justify_center()
                .rounded_bl(px(theme::TILE_RADIUS))
                .child(self.icon(assets::CLOSE, 26.0, colors.details));
            let id = SharedString::from(format!("stop-{}", s.session_id));
            let click = Click::Stop(s.session_id.clone());
            self.clickable_in(colors.hover, id, button, click, on_click)
        });
        let icon = assets::state(s.icon);
        self.frame_tile(icon, &colors, sizes, stop)
            .child(self.body(grid, sizes, label, &s.title, &colors, elapsed, details))
    }

    fn no_sessions(self, ago: Option<&str>, sizes: &TileSizes) -> Div {
        let colors = theme::state(claude_activity::model::SessionState::Idle);
        let ago = ago.map(|t| {
            self.cut_text(t.to_string(), colors.details)
                .text_size(px(25.0))
        });
        self.frame_tile(assets::SESSIONS, &colors, sizes, None)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .justify_center()
                    .gap(px(8.0))
                    .px(px(sizes.padding_left))
                    .child(self.title("No live sessions", &colors, sizes))
                    .children(ago),
            )
    }

    fn more(self, text: &str) -> Div {
        row(14.0)
            .px(px(24.0))
            .rounded(px(theme::TILE_RADIUS))
            .bg(self.color(theme::CARD))
            .text_size(px(28.0))
            .line_height(px(34.0))
            .font_weight(theme::BOLD)
            .child(self.icon(assets::LAYERS, 34.0, theme::BLUE))
            .child(self.text(text.to_string(), theme::TEXT))
    }

    /// Takes the place of the details.
    fn stop_question(self, s: &SessionTile, colors: &TileColors, on_click: &OnClick) -> Div {
        // the signal colour does not stand out on a filled tile
        let (stop, stop_text, stop_hover) = if colors.filled {
            (colors.details, colors.tile, colors.hover)
        } else {
            (theme::RED_SIGNAL, theme::WHITE, theme::RED)
        };
        let button = |text: &'static str, background, color| {
            row(0.0)
                .h(px(40.0))
                .px(px(26.0))
                .rounded(px(10.0))
                .bg(self.color(background))
                .child(self.text(text, color))
        };
        let confirm = Click::ConfirmStop(s.session_id.clone());
        let keep = button("Cancel", colors.block, colors.title);
        row(12.0)
            .text_size(px(24.0))
            .line_height(px(30.0))
            .font_weight(theme::BOLD)
            .child(self.clickable_in(
                stop_hover,
                "confirm-stop",
                button("Stop", stop, stop_text),
                confirm,
                on_click,
            ))
            .child(self.clickable_in(
                colors.hover,
                "keep-session",
                keep,
                Click::KeepSession,
                on_click,
            ))
    }

    /// The tile with its icon block; the caller adds the body.
    fn frame_tile(
        self,
        icon: Icon,
        colors: &TileColors,
        sizes: &TileSizes,
        button: Option<AnyElement>,
    ) -> Div {
        let icon = div()
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            // the button has room above its cross already
            .when(button.is_some(), |d| d.pt(px(8.0)))
            .child(self.icon(icon, sizes.state_icon, colors.icon));
        let block = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(sizes.block))
            .h_full()
            .rounded_l(px(theme::TILE_RADIUS))
            .bg(self.color(colors.block))
            .child(icon)
            .children(button);
        div()
            .flex()
            .overflow_hidden()
            .rounded(px(theme::TILE_RADIUS))
            .bg(self.color(colors.tile))
            .child(block)
    }

    /// State line, title and details. In two columns the title shares the height of the large
    /// number; in three it has the whole width below it.
    #[allow(clippy::too_many_arguments)]
    fn body(
        self,
        grid: Grid,
        sizes: &TileSizes,
        label: Div,
        title: &str,
        colors: &TileColors,
        number: Div,
        details: Div,
    ) -> Div {
        let title = self.title(title.to_string(), colors, sizes);
        let top = div().flex().items_start().gap(px(14.0));
        let body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .justify_between()
            .py(px(sizes.padding_y))
            .pl(px(sizes.padding_left))
            .pr(px(sizes.padding_right));
        match grid {
            Grid::TwoColumns => {
                let left = div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(7.0))
                    .child(label)
                    .child(title);
                body.child(top.child(left).child(number))
            }
            Grid::ThreeColumns => body
                .child(top.child(label.flex_1()).child(number))
                .child(title),
        }
        .child(details)
    }

    fn label(self, text: &'static str, color: Color, sizes: &TileSizes) -> Div {
        row(sizes.label_gap)
            .min_w_0()
            .text_size(px(23.0))
            .line_height(px(26.0))
            .font_weight(theme::BOLD)
            .child(self.text(text, color))
    }

    fn title(self, title: impl Into<SharedString>, colors: &TileColors, sizes: &TileSizes) -> Div {
        self.cut_text(title, colors.title)
            .text_size(px(sizes.title))
            .line_height(relative(1.12))
            .font_weight(theme::BOLD)
    }

    /// The line of details, starting with the project. Only that and the name of a model of an
    /// unknown family, which can be any text, may be cut.
    fn details(self, project: &str, colors: &TileColors, sizes: &TileSizes) -> Div {
        row(sizes.details_gap)
            .min_w_0()
            .text_size(px(sizes.details))
            .line_height(px(30.0))
            .child(
                row(DETAIL_GAP)
                    .min_w_0()
                    .child(self.icon(assets::PROJECT, DETAIL_ICON, colors.accent(theme::PROJECT)))
                    .child(self.cut_text(project.to_string(), colors.details)),
            )
    }

    fn detail(self, icon: Icon, icon_color: Color, text: String, color: Color) -> Div {
        row(DETAIL_GAP)
            .flex_none()
            .child(self.icon(icon, DETAIL_ICON, icon_color))
            .child(self.text(text, color))
    }

    fn model(self, model: &ModelName, colors: &TileColors) -> Div {
        if !model.mismatch {
            let color = colors.accent(theme::family(model.family));
            let icon = assets::family(model.family);
            if model.family == Family::Other {
                let mut detail = row(DETAIL_GAP)
                    .min_w(px(MODEL_MIN))
                    .child(self.icon(icon, DETAIL_ICON, color))
                    .child(self.cut_text(model.text.clone(), colors.details));
                // gives way long before the project does
                detail.style().flex_shrink = Some(100.0);
                return detail;
            }
            return self.detail(icon, color, model.text.clone(), colors.details);
        }
        // a chip that also stands out on a tile filled with amber
        let (chip, text) = if colors.tile == theme::AMBER_SIGNAL {
            (theme::ON_AMBER, theme::AMBER_SIGNAL)
        } else {
            (theme::AMBER_SIGNAL, theme::ON_AMBER)
        };
        row(6.0)
            .flex_none()
            .px(px(8.0))
            .rounded(px(6.0))
            .bg(self.color(chip))
            .child(self.icon(assets::WARNING, 22.0, text))
            .child(self.text(model.text.clone(), text))
    }
}
