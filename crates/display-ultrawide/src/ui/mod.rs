//! Draws a [`View`] with GPUI. All rules about what is shown where are in the core crate.

mod assets;
mod list;
mod status;
mod theme;
mod tiles;

use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use display_ultrawide_core::view::{Area, GAP, HEIGHT, PADDING, RAIL_WIDTH, Screen, View, WIDTH};
use gpui::{
    App, ClipboardItem, Context, Div, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, ScrollHandle, SharedString, Styled, Svg, TextRenderingMode, Window, div,
    point, px, svg,
};

use crate::engine::Action;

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

/// How long a clicked session says "Copied".
const COPIED_FOR: Duration = Duration::from_secs(2);
/// The engine hears about the pointer at most this often.
const TOUCHED_EVERY: Duration = Duration::from_secs(1);

/// What can be clicked.
#[derive(Debug, Clone)]
enum Click {
    ToggleList,
    Close,
    ShowYesterday,
    Copy { session_id: String, command: String },
    Stop(String),
    ConfirmStop(String),
    KeepSession,
}

type OnClick = Rc<dyn Fn(Click, &mut Window, &mut App)>;

/// The root element of the dashboard window.
pub struct DashboardUi {
    view: View,
    /// To the engine, which decides what is shown.
    actions: Sender<Action>,
    scroll: ScrollHandle,
    /// Id of the session whose command was copied last, and when.
    copied: Option<(String, Instant)>,
    touched: Option<Instant>,
}

impl DashboardUi {
    pub fn new(view: View, actions: Sender<Action>) -> DashboardUi {
        DashboardUi {
            view,
            actions,
            scroll: ScrollHandle::new(),
            copied: None,
            touched: None,
        }
    }

    pub fn show(&mut self, view: View, cx: &mut Context<Self>) {
        if !self.list_open() {
            // the next list starts at the top
            self.scroll.set_offset(point(px(0.0), px(0.0)));
            self.copied = None;
        }
        self.view = view;
        cx.notify();
    }

    fn list_open(&self) -> bool {
        matches!(&self.view.screen, Screen::Dashboard(d) if matches!(d.area, Area::List(_)))
    }

    fn send(&self, action: Action) {
        // fails only while the program ends
        let _ = self.actions.send(action);
    }

    /// The pointer is in use, which keeps the list open.
    fn touch(&mut self) {
        let recent = |at: Instant| at.elapsed() < TOUCHED_EVERY;
        if self.list_open() && !self.touched.is_some_and(recent) {
            self.touched = Some(Instant::now());
            self.send(Action::Touched);
        }
    }

    fn click(&mut self, click: Click, cx: &mut Context<Self>) {
        match click {
            Click::ToggleList => self.send(Action::ToggleList),
            Click::Close => self.send(Action::CloseList),
            Click::ShowYesterday => self.send(Action::ShowYesterday),
            Click::Stop(id) => self.send(Action::Stop(id)),
            Click::ConfirmStop(id) => self.send(Action::ConfirmStop(id)),
            Click::KeepSession => self.send(Action::KeepSession),
            Click::Copy {
                session_id,
                command,
            } => {
                cx.write_to_clipboard(ClipboardItem::new_string(command));
                let copied = Some((session_id, Instant::now()));
                self.copied = copied.clone();
                cx.notify();
                cx.spawn(async move |ui, cx| {
                    cx.background_executor().timer(COPIED_FOR).await;
                    let _ = ui.update(cx, |ui, cx| {
                        // not if another click followed
                        if ui.copied == copied {
                            ui.copied = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
        }
    }
}

impl Render for DashboardUi {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = cx.entity().downgrade();
        let on_click: OnClick = Rc::new(move |click, _, cx| {
            let _ = ui.update(cx, |ui, cx| ui.click(click, cx));
        });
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
                let root = match &d.area {
                    Area::Tiles(grid, tiles) => {
                        let (w, h) = grid.tile_size();
                        root.children(tiles.iter().enumerate().map(|(i, tile)| {
                            let (x, y) = grid.position(i);
                            let tile = paint.tile(tile, *grid, &on_click).w(px(w)).h(px(h));
                            tile.absolute().left(px(x)).top(px(y))
                        }))
                    }
                    Area::List(list) => {
                        let copied = self.copied.as_ref().map(|(id, _)| id.as_str());
                        let list = paint.list(list, &self.scroll, copied, &on_click);
                        root.child(
                            list.absolute()
                                .left(px(PADDING))
                                .top(px(PADDING))
                                .w(px(WIDTH - 2.0 * PADDING - GAP - RAIL_WIDTH))
                                .h(px(HEIGHT - 2.0 * PADDING)),
                        )
                    }
                };
                let rail = paint.rail(&d.status, self.list_open(), &on_click);
                root.child(
                    rail.absolute()
                        .top(px(PADDING))
                        .right(px(PADDING))
                        .w(px(RAIL_WIDTH))
                        .h(px(HEIGHT - 2.0 * PADDING))
                        .gap(px(GAP)),
                )
            }
            Screen::Idle(idle) => root.child(paint.idle(idle, &on_click)),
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
            .on_mouse_move(cx.listener(|ui, _, _, _| ui.touch()))
            .on_scroll(cx.listener(|ui, _, _, _| ui.touch()))
            .on_mouse_down(MouseButton::Left, cx.listener(|ui, _, _, _| ui.touch()))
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
