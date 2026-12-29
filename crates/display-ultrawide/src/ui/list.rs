//! The list of today's and yesterday's sessions, in place of the tiles.

use claude_activity::model::SessionState;
use display_ultrawide_core::view::{ListItem, RowState, SessionList, SessionRow, StateIcon};
use gpui::{
    AnyElement, Div, InteractiveElement, IntoElement, ParentElement, ScrollHandle,
    StatefulInteractiveElement, Styled, div, px,
};

use super::assets::{self, Icon};
use super::theme::{self, Color};
use super::{Click, OnClick, Paint, row};

const HEADER_HEIGHT: f32 = 48.0;
const ROW_HEIGHT: f32 = 52.0;
const ROW_GAP: f32 = 4.0;
const ICON: f32 = 28.0;

impl Paint {
    /// The caller sets position and size. `copied` is the id of the session last clicked.
    pub fn list(
        self,
        list: &SessionList,
        scroll: &ScrollHandle,
        copied: Option<&str>,
        on_click: &OnClick,
    ) -> Div {
        let close = div()
            .flex()
            .size(px(HEADER_HEIGHT - 4.0))
            .items_center()
            .justify_center()
            .rounded(px(12.0))
            .bg(self.color(theme::CARD))
            .child(self.icon(assets::CLOSE, ICON, theme::TEXT));
        let header = row(14.0)
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .pl(px(16.0))
            .child(self.heading("Today"))
            .child(self.text(list.count.clone(), theme::MUTED).flex_1())
            .child(self.clickable("close", close, Click::Close, on_click));
        let items = list.items.iter().enumerate().map(|(i, item)| match item {
            ListItem::Session(s) => {
                let click = Click::Copy {
                    session_id: s.session_id.clone(),
                    command: s.command.clone(),
                };
                let row = self.session_row(s, copied == Some(s.session_id.as_str()));
                self.clickable(("session", i), row, click, on_click)
            }
            ListItem::Heading(text) => {
                let line = row(0.0).flex_none().h(px(ROW_HEIGHT)).pl(px(16.0));
                line.child(self.heading(text)).into_any_element()
            }
            ListItem::Empty(text) => {
                let text = self.text(*text, theme::MUTED);
                self.list_row().child(text).into_any_element()
            }
            ListItem::ShowYesterday => {
                let row = self
                    .list_row()
                    .child(self.icon(assets::DATE, ICON, theme::VIOLET))
                    .child(self.text("Show yesterday", theme::TEXT));
                self.clickable("yesterday", row, Click::ShowYesterday, on_click)
            }
        });
        let items = div()
            .id("sessions")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(ROW_GAP))
            .overflow_y_scroll()
            .track_scroll(scroll)
            .children(items);
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .text_size(px(24.0))
            .line_height(px(30.0))
            .child(header)
            .child(items)
    }

    fn heading(self, text: &'static str) -> Div {
        self.text(text, theme::TEXT)
            .text_size(px(28.0))
            .font_weight(theme::BOLD)
    }

    fn list_row(self) -> Div {
        row(14.0)
            .flex_none()
            .h(px(ROW_HEIGHT))
            .px(px(16.0))
            .rounded(px(12.0))
            .bg(self.color(theme::CARD))
    }

    fn session_row(self, s: &SessionRow, copied: bool) -> Div {
        let (icon, color) = state(s.state);
        let label = if s.state == RowState::Finished {
            theme::MUTED
        } else {
            color
        };
        let project = row(6.0)
            .flex_none()
            .w(px(250.0))
            .child(self.icon(assets::PROJECT, 24.0, theme::PROJECT))
            .child(self.cut_text(s.project.clone(), theme::MUTED));
        let right = |width: f32, text: String, color| {
            let cell = div().flex().flex_none().justify_end().w(px(width));
            cell.child(self.text(text, color))
        };
        let copy = if copied {
            row(6.0)
                .child(self.icon(assets::CHECK, 24.0, theme::GREEN))
                .child(self.text("Copied", theme::GREEN))
        } else {
            row(0.0).child(self.icon(assets::COPY, 24.0, theme::NEUTRAL))
        };
        self.list_row()
            .child(self.icon(icon, ICON, color))
            .child(self.text(s.label, label).w(px(182.0)))
            .child(
                self.cut_text(s.title.clone(), theme::TEXT)
                    .flex_1()
                    .font_weight(theme::BOLD),
            )
            .children(s.harness.map(|h| self.text(h, theme::MUTED).flex_none()))
            .child(project)
            .children(s.cost.clone().map(|cost| right(96.0, cost, theme::MUTED)))
            .child(right(64.0, s.time.clone(), theme::TEXT))
            .child(copy.flex_none().justify_end().w(px(104.0)))
    }

    /// Reacts to the pointer; `element` must not have a background brighter than the highlight.
    pub fn clickable(
        self,
        id: impl Into<gpui::ElementId>,
        element: Div,
        click: Click,
        on_click: &OnClick,
    ) -> AnyElement {
        self.clickable_in(theme::HOVER, id, element, click, on_click)
    }

    /// The same with another highlight, for elements on a coloured background.
    pub fn clickable_in(
        self,
        highlight: Color,
        id: impl Into<gpui::ElementId>,
        element: Div,
        click: Click,
        on_click: &OnClick,
    ) -> AnyElement {
        let on_click = on_click.clone();
        element
            .id(id)
            .cursor_pointer()
            .hover(|style| style.bg(self.color(highlight)))
            .on_click(move |_, window, cx| on_click(click.clone(), window, cx))
            .into_any_element()
    }
}

fn state(state: RowState) -> (Icon, Color) {
    match state {
        RowState::Live(SessionState::NeedsPermission) => {
            (assets::state(StateIcon::Permission), theme::RED)
        }
        RowState::Live(SessionState::WaitingInput) => {
            (assets::state(StateIcon::YourTurn), theme::PROJECT)
        }
        RowState::Live(SessionState::Working) => (assets::state(StateIcon::Working), theme::BLUE),
        RowState::Live(SessionState::Idle) | RowState::Dormant => {
            (assets::state(StateIcon::Idle), theme::GREY)
        }
        RowState::Finished => (assets::FINISHED, theme::GREEN),
    }
}
