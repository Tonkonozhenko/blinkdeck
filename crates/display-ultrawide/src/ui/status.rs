//! Clock, plan usage and today's totals: the rail on the right, and the idle screen. The number of
//! sessions opens and closes the list.

use display_ultrawide_core::view::{HEIGHT, Idle, Limit, PADDING, Status, Totals, WIDTH};
use gpui::{AnyElement, Div, IntoElement, ParentElement, SharedString, Styled, div, px, relative};

use super::assets::{self, Icon};
use super::theme::{self, Color};
use super::{Click, OnClick, Paint, row};

const TOTALS_GAP: f32 = 8.0;

impl Paint {
    /// The caller sets position, size and gap.
    pub fn rail(self, status: &Status, list_open: bool, on_click: &OnClick) -> Div {
        let rail = div().flex().flex_col().child(self.clock(status));
        if status.session_limit.is_none() && status.week_limit.is_none() {
            return rail.child(
                self.large_totals(&status.totals, list_open, on_click)
                    .flex_1(),
            );
        }
        rail.child(self.limits(status).flex_1())
            .child(self.small_totals(&status.totals, list_open, on_click))
    }

    fn card(self, color: Color) -> Div {
        div()
            .flex()
            .rounded(px(theme::TILE_RADIUS))
            .bg(self.color(color))
    }

    fn clock(self, status: &Status) -> Div {
        let day = row(8.0)
            .child(self.icon(assets::DATE, 26.0, theme::VIOLET))
            .child(self.text(status.weekday.clone(), theme::TEXT));
        let date = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .text_size(px(25.0))
            .line_height(px(28.0))
            .font_weight(theme::SEMIBOLD)
            .child(day)
            .child(self.text(status.date.clone(), theme::TEXT));
        let time = self.number(status.clock.clone(), theme::TEXT, 100.0, 0.9, theme::BOLD);
        self.card(theme::CARD)
            .flex_none()
            .h(px(104.0))
            .px(px(20.0))
            .items_center()
            .justify_between()
            .child(time)
            .child(date)
    }

    fn limits(self, status: &Status) -> Div {
        let card = self
            .card(theme::CARD)
            .flex_col()
            .justify_between()
            .pt(px(12.0))
            .px(px(20.0))
            .pb(px(14.0))
            .text_size(px(22.0))
            .line_height(px(26.0));
        let five_hours = status.session_limit.iter().flat_map(|limit| {
            let name = row(10.0)
                .child(self.icon(assets::GAUGE, 34.0, theme::TEAL))
                .child(
                    self.text("5 hours", theme::TEXT)
                        .text_size(px(25.0))
                        .font_weight(theme::BOLD),
                );
            let percent = limit.percent.clone();
            let head = row(8.0).justify_between().child(name).child(self.number(
                percent,
                theme::TEXT,
                66.0,
                0.85,
                theme::BOLD,
            ));
            let reset = limit.reset.clone().map(|text| {
                row(8.0)
                    .child(self.icon(assets::RESET, 22.0, theme::MUTED))
                    .child(self.text(text, theme::MUTED))
            });
            [Some(head), Some(self.bar(limit, 16.0)), reset]
        });
        let week = status.week_limit.iter().flat_map(|limit| {
            let percent = limit.percent.clone();
            let name = self.text("Week", theme::TEXT).font_weight(theme::BOLD);
            let reset = limit.reset.clone().unwrap_or_default();
            let head = row(10.0)
                .child(self.icon(assets::WEEK, 28.0, theme::PINK))
                .child(name)
                .child(self.cut_text(reset, theme::MUTED).flex_1())
                .child(self.number(percent, theme::TEXT, 36.0, 0.8, theme::BOLD));
            [Some(head), Some(self.bar(limit, 10.0))]
        });
        card.children(five_hours.flatten()).children(week.flatten())
    }

    fn bar(self, limit: &Limit, height: f32) -> Div {
        let filled = div()
            .w(relative(limit.fraction))
            .h_full()
            .rounded(px(height / 2.0))
            .bg(self.color(theme::level(limit.level)));
        div()
            .flex_none()
            .h(px(height))
            .rounded(px(height / 2.0))
            .overflow_hidden()
            .bg(self.color(theme::TRACK))
            .child(filled)
    }

    fn total(self, total: &Total, icon_size: f32, text_size: f32, list_open: bool) -> Div {
        let background = if total.opens_list && list_open {
            theme::ACTIVE
        } else {
            theme::CARD
        };
        let text = self
            .total_text(total, theme::TEXT)
            .font_family(theme::NUMBER_FAMILY)
            .font_weight(theme::BOLD)
            .text_size(px(text_size))
            .line_height(px(text_size));
        row(8.0)
            .flex_1()
            .min_w_0()
            .px(px(10.0))
            .rounded(px(12.0))
            .bg(self.color(background))
            .child(self.icon(total.icon, icon_size, total.color))
            .child(text)
    }

    fn total_text(self, total: &Total, color: Color) -> Div {
        let parts = total.parts.iter().map(|(text, own)| {
            let color = own.unwrap_or(color);
            self.text(text.clone(), color)
        });
        div().flex().flex_none().gap(px(8.0)).children(parts)
    }

    fn maybe_clickable(self, total: &Total, element: Div, on_click: &OnClick) -> AnyElement {
        if total.opens_list {
            self.clickable("sessions-total", element, Click::ToggleList, on_click)
        } else {
            element.into_any_element()
        }
    }

    /// Two rows below the plan usage.
    fn small_totals(self, totals: &Totals, list_open: bool, on_click: &OnClick) -> Div {
        let totals = totals_of(totals);
        let rows = totals.chunks(2).map(|pair| {
            let pair = pair.iter().map(|t| {
                let total = self.total(t, 30.0, 34.0, list_open);
                self.maybe_clickable(t, total, on_click)
            });
            div().flex().flex_1().gap(px(TOTALS_GAP)).children(pair)
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .h(px(116.0))
            .gap(px(TOTALS_GAP))
            .children(rows)
    }

    /// One below the other, in place of the plan usage.
    fn large_totals(self, totals: &Totals, list_open: bool, on_click: &OnClick) -> Div {
        let totals = totals_of(totals).into_iter().map(|t| {
            let total = self.total(&t, 44.0, 52.0, list_open);
            self.maybe_clickable(&t, total.gap(px(16.0)).px(px(20.0)), on_click)
        });
        div().flex().flex_col().gap(px(TOTALS_GAP)).children(totals)
    }

    pub fn idle(self, idle: &Idle, on_click: &OnClick) -> Div {
        let status = &idle.status;
        let line = |icon: Icon, color: Color, text: String| {
            row(14.0)
                .child(self.icon(icon, 38.0, color))
                .child(self.text(text, theme::WHITE))
        };
        let date = format!("{}, {}", status.weekday, status.date);
        // the title is the only text of any length
        let title = idle.last_title.clone().map(|title| {
            row(14.0)
                .max_w(px(560.0))
                .child(self.icon(assets::PROJECT, 38.0, theme::PROJECT))
                .child(self.cut_text(title, theme::WHITE))
        });
        let about = div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(line(assets::DATE, theme::VIOLET, date))
            .children(
                idle.last_ended
                    .clone()
                    .map(|text| line(assets::FINISHED, theme::GREEN, text)),
            )
            .children(title);

        let limit = |name: &str, limit: &Limit| format!("{name} {}", limit.percent);
        let session = status.session_limit.as_ref();
        let week = status.week_limit.as_ref();
        let limits = [
            session.map(|l| line(assets::GAUGE, theme::TEAL, limit("5 hours", l))),
            week.map(|l| line(assets::WEEK, theme::PINK, limit("Week", l))),
        ];
        let totals = totals_of(&status.totals).into_iter().map(|t| {
            let total = row(14.0)
                .rounded(px(12.0))
                .child(self.icon(t.icon, 38.0, t.color))
                .child(self.total_text(&t, theme::WHITE));
            self.maybe_clickable(&t, total, on_click)
        });
        let numbers = div()
            .grid()
            .grid_cols_max_content(2)
            .gap_x(px(56.0))
            .gap_y(px(22.0))
            .children(limits.into_iter().flatten())
            .children(totals);

        let time = self.number(status.clock.clone(), theme::WHITE, 340.0, 0.8, theme::BOLD);
        let (dx, dy) = idle.shift;
        div()
            .absolute()
            .left(px(PADDING + dx as f32))
            .top(px(PADDING + dy as f32))
            .w(px(WIDTH - 2.0 * PADDING))
            .h(px(HEIGHT - 2.0 * PADDING))
            .px(px(64.0))
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(34.0))
            .line_height(px(40.0))
            .font_weight(theme::SEMIBOLD)
            .child(row(48.0).child(time).child(about))
            .child(numbers)
    }
}

struct Total {
    icon: Icon,
    color: Color,
    /// Texts with their own colour, if they have one.
    parts: Vec<(SharedString, Option<Color>)>,
    opens_list: bool,
}

fn totals_of(totals: &Totals) -> Vec<Total> {
    let total = |icon, color, text: &String| Total {
        icon,
        color,
        parts: vec![(text.clone().into(), None)],
        opens_list: false,
    };
    let (added, removed) = &totals.lines;
    let cost = totals.cost.as_ref();
    [
        Some(Total {
            opens_list: true,
            ..total(assets::SESSIONS, theme::BLUE, &totals.sessions)
        }),
        Some(total(assets::TOKENS, theme::TEAL, &totals.tokens)),
        cost.map(|cost| total(assets::COST, theme::GREEN, cost)),
        Some(Total {
            icon: assets::LINES,
            color: theme::ORANGE,
            parts: vec![
                (added.clone().into(), Some(theme::GREEN)),
                (removed.clone().into(), Some(theme::RED)),
            ],
            opens_list: false,
        }),
    ]
    .into_iter()
    .flatten()
    .collect()
}
