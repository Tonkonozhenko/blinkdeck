//! Draws the dashboard into images, without a display server.
//!
//! GPUI offers this with its `test-support` feature only. It is compiled into the release binary on
//! purpose: GPUI keeps test behaviour behind run-time checks for its test dispatcher, which only
//! [`HeadlessAppContext`] uses.

use std::path::Path;
use std::sync::Arc;

use anyhow::Context as _;
use claude_ultrawide_core::view::{HEIGHT, View, WIDTH};
use gpui::{AppContext as _, HeadlessAppContext, WindowHandle, px, size};

use crate::ui::{self, DashboardUi};

pub struct Offscreen {
    // before `cx`: a window must not outlive its app
    window: WindowHandle<DashboardUi>,
    cx: HeadlessAppContext,
}

impl Offscreen {
    /// Needs a GPU or a software Vulkan driver.
    pub fn new(view: View) -> anyhow::Result<Offscreen> {
        let text = gpui_platform::current_platform(true).text_system();
        let renderer = gpui_platform::current_headless_renderer;
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
        cx.update(ui::init);
        let window = cx
            .open_window(size(px(WIDTH), px(HEIGHT)), |_, cx| {
                cx.new(|_| DashboardUi { view })
            })
            .context("cannot draw without a GPU or software Vulkan")?;
        // the test window starts as a high-resolution one
        cx.simulate_window_scale_factor_change(window.into(), 1.0);
        Ok(Offscreen { window, cx })
    }

    pub fn show(&mut self, view: View) -> anyhow::Result<()> {
        let handle = self.window;
        self.cx.update(|cx| {
            handle.update(cx, |ui, _, cx| {
                ui.view = view;
                cx.notify();
            })
        })
    }

    pub fn save_png(&mut self, path: &Path) -> anyhow::Result<()> {
        self.cx.run_until_parked();
        let image = self.cx.capture_screenshot(self.window.into())?;
        image
            .save(path)
            .with_context(|| format!("cannot write {}", path.display()))
    }
}
