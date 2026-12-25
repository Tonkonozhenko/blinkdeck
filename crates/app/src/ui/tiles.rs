//! The tiles of the session area.

use claude_ultrawide_core::view::{FinishedTile, Grid, ModelName, SessionTile, SummaryKind, Tile};
use gpui::{Div, ParentElement, SharedString, Styled, div, px, relative};

use super::assets::{self, Icon};
use super::theme::{self, Color, TileColors, TileSizes};
use super::{Paint, row};

/// Icons in the line of details.
const DETAIL_ICON: f32 = 24.0;
/// Line height of the large numbers, relative to their size.
const NUMBER_LINE: f32 = 0.9;
/// Distance from the bottom of such a line to its baseline, relative to the size: ascent 0.9 and
/// descent 0.3 of both typefaces, centred in the line.
const NUMBER_BASELINE: f32 = 0.3 - (1.2 - NUMBER_LINE) / 2.0;

impl Paint {
    pub fn tile(self, tile: &Tile, grid: Grid) -> Div {
        let sizes = match grid {
            Grid::TwoColumns => &theme::WIDE,
            Grid::ThreeColumns => &theme::NARROW,
        };
        match tile {
            Tile::Session(s) => self.session(s, grid, sizes),
            Tile::Finished(f) => self.finished(f, grid, sizes),
            Tile::NoSessions(ago) => self.no_sessions(ago.as_deref(), sizes),
            Tile::Summary(lines) => self.summary(lines),
        }
    }

    fn session(self, s: &SessionTile, grid: Grid, sizes: &TileSizes) -> Div {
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
                let color = accent(theme::OLIVE);
                row(4.0)
                    .flex_none()
                    .child(self.icon(assets::EXPERIMENT, 23.0, color))
                    .child(self.text("EXP", color))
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

        let neutral = accent(theme::NEUTRAL);
        let detail = |icon, text: &String| self.detail(icon, neutral, text.clone(), colors.details);
        let lines = s.lines.as_ref().map(|(added, removed)| {
            row(6.0)
                .flex_none()
                .child(self.icon(assets::LINES, DETAIL_ICON, neutral))
                .child(self.text(added.clone(), accent(theme::GREEN)))
                .child(self.text(removed.clone(), accent(theme::ROSE)))
        });
        let details = self
            .details(&s.project, &colors, sizes)
            .children(s.model.as_ref().map(|m| self.model(m, &colors)))
            .children(s.tokens.as_ref().map(|t| detail(assets::TOKENS, t)))
            .children(s.cost.as_ref().map(|c| detail(assets::COST, c)))
            .children(lines);
        let icon = assets::state(s.icon);
        self.frame_tile(icon, &colors, sizes)
            .child(self.body(grid, sizes, label, &s.title, &colors, elapsed, details))
    }

    fn finished(self, f: &FinishedTile, grid: Grid, sizes: &TileSizes) -> Div {
        let colors = theme::FINISHED;
        let detail =
            |icon, text: &String| self.detail(icon, theme::NEUTRAL, text.clone(), colors.details);
        let ended = self.number(
            f.ended.clone(),
            colors.title,
            sizes.number,
            NUMBER_LINE,
            theme::BOLD,
        );
        let label = self.label("Finished", colors.label, sizes);
        let details = self
            .details(&f.project, &colors, sizes)
            .child(detail(assets::DURATION, &f.duration))
            .children(f.cost.as_ref().map(|c| detail(assets::COST, c)));
        self.frame_tile(assets::FINISHED, &colors, sizes)
            .child(self.body(grid, sizes, label, &f.title, &colors, ended, details))
    }

    fn no_sessions(self, ago: Option<&str>, sizes: &TileSizes) -> Div {
        let colors = theme::state(claude_activity::model::SessionState::Idle);
        let ago = ago.map(|t| {
            self.cut_text(t.to_string(), colors.details)
                .text_size(px(25.0))
        });
        self.frame_tile(assets::SESSIONS, &colors, sizes).child(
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

    fn summary(self, lines: &[(SummaryKind, String)]) -> Div {
        let lines = lines.iter().map(|(kind, text)| {
            let color = match kind {
                SummaryKind::MoreSessions => theme::BLUE,
                SummaryKind::MoreFinished => theme::GREEN,
                SummaryKind::Dormant => theme::GREY,
            };
            row(14.0)
                .child(self.icon(assets::summary(*kind), 34.0, color))
                .child(self.text(text.clone(), theme::TEXT))
        });
        div()
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(8.0))
            .px(px(24.0))
            .rounded(px(theme::TILE_RADIUS))
            .bg(self.color(theme::CARD))
            .text_size(px(28.0))
            .line_height(px(34.0))
            .font_weight(theme::BOLD)
            .children(lines)
    }

    /// The tile with its icon block; the caller adds the body.
    fn frame_tile(self, icon: Icon, colors: &TileColors, sizes: &TileSizes) -> Div {
        let block = div()
            .flex()
            .flex_none()
            .w(px(sizes.block))
            .h_full()
            .items_center()
            .justify_center()
            .rounded_l(px(theme::TILE_RADIUS))
            .bg(self.color(colors.block))
            .child(self.icon(icon, sizes.state_icon, colors.icon));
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

    /// The line of details, starting with the project, the only part that may be cut.
    fn details(self, project: &str, colors: &TileColors, sizes: &TileSizes) -> Div {
        row(sizes.details_gap)
            .min_w_0()
            .text_size(px(22.0))
            .line_height(px(26.0))
            .child(
                row(6.0)
                    .min_w_0()
                    .child(self.icon(assets::PROJECT, DETAIL_ICON, colors.accent(theme::PROJECT)))
                    .child(self.cut_text(project.to_string(), colors.details)),
            )
    }

    fn detail(self, icon: Icon, icon_color: Color, text: String, color: Color) -> Div {
        row(6.0)
            .flex_none()
            .child(self.icon(icon, DETAIL_ICON, icon_color))
            .child(self.text(text, color))
    }

    fn model(self, model: &ModelName, colors: &TileColors) -> Div {
        if !model.mismatch {
            let color = colors.accent(theme::family(model.family));
            let icon = assets::family(model.family);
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
