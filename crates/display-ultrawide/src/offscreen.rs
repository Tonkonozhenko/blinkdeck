//! Draws the dashboard into images, without a display server.
//!
//! GPUI offers this with its `test-support` feature only. It is compiled into the release binary on
//! purpose: GPUI keeps test behaviour behind run-time checks for its test dispatcher, which only
//! [`HeadlessAppContext`] uses.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use anyhow::Context as _;
use display_ultrawide_core::view::{HEIGHT, View, WIDTH};
use gpui::{
    AppContext as _, HeadlessAppContext, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, TouchPhase, WindowHandle,
    point, px, size,
};

use crate::engine::Action;
use crate::ui::{self, DashboardUi};

pub struct Offscreen {
    // before `cx`: a window must not outlive its app
    window: WindowHandle<DashboardUi>,
    cx: HeadlessAppContext,
    actions: Receiver<Action>,
}

impl Offscreen {
    /// Needs a GPU or a software Vulkan driver.
    pub fn new(view: View) -> anyhow::Result<Offscreen> {
        let text = gpui_platform::current_platform(true).text_system();
        let renderer = gpui_platform::current_headless_renderer;
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
        cx.update(ui::init);
        let (sender, actions) = mpsc::channel();
        let window = cx
            .open_window(size(px(WIDTH), px(HEIGHT)), |_, cx| {
                cx.new(|_| DashboardUi::new(view, sender))
            })
            .context("cannot draw without a GPU or software Vulkan")?;
        // the test window starts as a high-resolution one
        cx.simulate_window_scale_factor_change(window.into(), 1.0);
        Ok(Offscreen {
            window,
            cx,
            actions,
        })
    }

    pub fn show(&mut self, view: View) -> anyhow::Result<()> {
        let handle = self.window;
        self.cx
            .update(|cx| handle.update(cx, |ui, _, cx| ui.show(view, cx)))
    }

    /// What the simulated input asked the engine to do since the last call.
    pub fn actions(&self) -> Vec<Action> {
        self.actions.try_iter().collect()
    }

    pub fn clipboard(&mut self) -> Option<String> {
        self.cx.update(|cx| cx.read_from_clipboard()?.text())
    }

    pub fn wait(&mut self, time: Duration) {
        self.cx.advance_clock(time);
        self.cx.run_until_parked();
    }

    pub fn move_pointer(&mut self, x: f32, y: f32) -> anyhow::Result<()> {
        self.input(PlatformInput::MouseMove(MouseMoveEvent {
            position: point(px(x), px(y)),
            pressed_button: None,
            modifiers: Modifiers::default(),
        }))
    }

    pub fn click(&mut self, x: f32, y: f32) -> anyhow::Result<()> {
        self.move_pointer(x, y)?;
        let (position, button) = (point(px(x), px(y)), MouseButton::Left);
        self.input(PlatformInput::MouseDown(MouseDownEvent {
            button,
            position,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        }))?;
        self.input(PlatformInput::MouseUp(MouseUpEvent {
            button,
            position,
            modifiers: Modifiers::default(),
            click_count: 1,
        }))
    }

    /// Turn the wheel; a negative `distance` moves down the page.
    pub fn scroll(&mut self, x: f32, y: f32, distance: f32) -> anyhow::Result<()> {
        self.input(PlatformInput::Scroll(ScrollEvent {
            position: point(px(x), px(y)),
            delta: ScrollDelta::Pixels(point(px(0.0), px(distance))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        }))
    }

    fn input(&mut self, event: PlatformInput) -> anyhow::Result<()> {
        // events reach the elements of the last drawn frame
        self.cx.run_until_parked();
        self.cx.update_window(self.window.into(), |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(event, cx);
        })?;
        self.cx.run_until_parked();
        Ok(())
    }

    pub fn save_png(&mut self, path: &Path) -> anyhow::Result<()> {
        self.cx.run_until_parked();
        let image = self.cx.capture_screenshot(self.window.into())?;
        image
            .save(path)
            .with_context(|| format!("cannot write {}", path.display()))
    }
}
