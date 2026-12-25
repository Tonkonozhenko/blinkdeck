//! Shows the dashboard on the monitor: an overlay surface that covers the output. It takes the
//! pointer, but never the keyboard focus. It returns after the output, the compositor or the computer was away.

use std::os::unix::process::CommandExt as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use anyhow::Context as _;
use async_channel::{Receiver, Sender};
use claude_ultrawide_core::config::Config;
use claude_ultrawide_core::view::View;
use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
use gpui::{
    AppContext as _, AsyncApp, Bounds, DisplayId, Entity, GraphicalEnvironment, QuitMode, Size,
    WindowBounds, WindowHandle, WindowKind, WindowOptions, WindowingModes, WindowingRequest, point,
    px,
};
use uuid::Uuid;

use crate::engine::{Action, Engine};
use crate::input::{InputActivity, wayland};
use crate::outputs::{self, Output};
use crate::ui::{self, DashboardUi};

/// Pause between looks for a compositor or a matching output.
const RETRY_EVERY: Duration = Duration::from_secs(2);
/// After a stop request the process ends within this time, even if the user interface hangs.
const STOP_WITHIN: Duration = Duration::from_secs(3);

enum Event {
    View(Box<View>),
    /// Outputs changed, the window was closed, or it is time to look again.
    Look,
    /// The computer woke up.
    Wake,
    Stop,
}

/// Show the dashboard until `stop` is set.
pub fn run(cfg: &Config, stop: &Arc<AtomicBool>) -> anyhow::Result<()> {
    let Some(socket) = wait_for_compositor(stop) else {
        return Ok(());
    };
    let (events, received) = async_channel::unbounded();
    let (actions, performed) = mpsc::channel();
    start_engine(cfg, stop, events.clone(), performed)?;

    let environment = GraphicalEnvironment {
        wayland_display: Some(socket.clone().into()),
        xdg_runtime_dir: std::env::var_os("XDG_RUNTIME_DIR"),
        ..Default::default()
    };
    let configured = cfg.output.clone();
    gpui_platform::linux(WindowingModes::WAYLAND)
        .with_quit_mode(QuitMode::Explicit)
        .with_windowing(WindowingRequest::Windowed(environment))
        .run(move |cx| {
            ui::init(cx);
            let look = |events: &Sender<Event>| {
                let events = events.clone();
                move || drop(events.try_send(Event::Look))
            };
            let changed = look(&events);
            cx.observe_displays(move |_, _| changed()).detach();
            let closed = look(&events);
            cx.on_window_closed(move |_, _| closed()).detach();
            let wake = events.clone();
            cx.on_system_wake(move |_| drop(wake.try_send(Event::Wake)))
                .detach();
            cx.spawn(async move |cx| {
                let monitor = Monitor {
                    socket,
                    configured,
                    events,
                    actions,
                    dashboard: None,
                    window: None,
                    unmatched: None,
                };
                monitor.follow(received, cx).await;
                cx.update(|cx| cx.quit());
            })
            .detach();
        });

    if stop.load(Ordering::Relaxed) {
        return Ok(());
    }
    // GPUI's event loop ends when the compositor goes away. A new process image is the simplest way
    // to get rid of everything bound to the old connection; the event log restores the states.
    tracing::warn!("lost the compositor, starting over");
    std::thread::sleep(RETRY_EVERY);
    if stop.load(Ordering::Relaxed) {
        return Ok(());
    }
    let program = std::env::current_exe()?;
    let error = std::process::Command::new(program)
        .args(std::env::args_os().skip(1))
        .exec();
    Err(error).context("cannot start over")
}

/// The socket of the first compositor that accepts connections; `None` if stopped before.
fn wait_for_compositor(stop: &AtomicBool) -> Option<PathBuf> {
    let mut waiting = false;
    while !stop.load(Ordering::Relaxed) {
        if let Ok((socket, _)) = wayland::connect() {
            return Some(socket);
        }
        if !waiting {
            tracing::info!("waiting for a Wayland compositor");
            waiting = true;
        }
        std::thread::sleep(RETRY_EVERY / 4);
    }
    None
}

fn start_engine(
    cfg: &Config,
    stop: &Arc<AtomicBool>,
    events: Sender<Event>,
    actions: mpsc::Receiver<Action>,
) -> anyhow::Result<()> {
    let (cfg, stop) = (cfg.clone(), stop.clone());
    let input = InputActivity::new(Arc::new(claude_activity::tracker::wall_clock));
    input.start();
    std::thread::Builder::new()
        .name("engine".into())
        .spawn(move || {
            let show = |view| events.try_send(Event::View(Box::new(view)));
            if Engine::new(cfg, input, actions).run(&stop, show).is_err() {
                return; // the user interface has ended already
            }
            let _ = events.try_send(Event::Stop);
            std::thread::sleep(STOP_WITHIN);
            tracing::warn!("the window did not close in time");
            // SAFETY: ends the process at once, without exit handlers that could hang as well
            unsafe { libc::_exit(0) };
        })
        .context("cannot start the engine thread")?;
    Ok(())
}

struct Monitor {
    socket: PathBuf,
    /// Output name from the configuration.
    configured: Option<String>,
    events: Sender<Event>,
    actions: mpsc::Sender<Action>,
    /// Exists from the first view on and moves from window to window.
    dashboard: Option<Entity<DashboardUi>>,
    window: Option<(WindowHandle<DashboardUi>, DisplayId)>,
    /// The outputs last reported as not matching.
    unmatched: Option<Vec<Output>>,
}

impl Monitor {
    /// Handle events until a stop request.
    async fn follow(mut self, received: Receiver<Event>, cx: &mut AsyncApp) {
        while let Ok(event) = received.recv().await {
            match event {
                Event::View(view) => {
                    if let Some(dashboard) = &self.dashboard {
                        dashboard.update(cx, |ui, cx| ui.show(*view, cx));
                    } else {
                        let actions = self.actions.clone();
                        self.dashboard = Some(cx.new(|_| DashboardUi::new(*view, actions)));
                        self.look(cx).await;
                    }
                }
                Event::Look => self.look(cx).await,
                Event::Wake => {
                    // A new window has new textures; NVIDIA can lose their content in sleep
                    // (https://github.com/zed-industries/gpui/issues/115).
                    tracing::info!("the computer woke up, opening the window again");
                    self.close(cx);
                    self.look(cx).await;
                }
                Event::Stop => break,
            }
        }
        self.close(cx);
    }

    fn close(&mut self, cx: &mut AsyncApp) {
        if let Some((window, _)) = self.window.take() {
            // fails if the compositor closed it already
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
    }

    /// Bring the window to the matching output, or close it if there is none.
    async fn look(&mut self, cx: &mut AsyncApp) {
        let Some(dashboard) = self.dashboard.clone() else {
            return;
        };
        let display = self.find_display(cx).await;
        if let Some((window, shown_on)) = &self.window {
            let is_open = window.update(cx, |_, _, _| ()).is_ok();
            if is_open && display == Some(*shown_on) {
                return;
            }
        }
        self.close(cx);
        let Some(display) = display else {
            return self.look_later(cx);
        };
        let opened = cx.update(|cx| cx.open_window(options(display), move |_, _| dashboard));
        match opened.await {
            Ok(window) => self.window = Some((window, display)),
            Err(e) => {
                tracing::warn!("cannot open the window: {e:#}");
                self.look_later(cx);
            }
        }
        // For an output that vanished meanwhile GPUI lets the compositor choose another one. The
        // surface shows nothing before the compositor's answer, so this closes it in time.
        if !cx.update(|cx| cx.displays().iter().any(|d| d.id() == display)) {
            self.close(cx);
        }
    }

    fn look_later(&self, cx: &mut AsyncApp) {
        let events = self.events.clone();
        cx.spawn(async move |cx| {
            cx.background_executor().timer(RETRY_EVERY).await;
            let _ = events.try_send(Event::Look);
        })
        .detach();
    }

    /// GPUI's id of the matching output.
    async fn find_display(&mut self, cx: &mut AsyncApp) -> Option<DisplayId> {
        let socket = self.socket.clone();
        let listed = cx
            .background_executor()
            .spawn(async move { outputs::list(&socket) })
            .await;
        let outputs = match listed {
            Ok(outputs) => outputs,
            Err(e) => {
                tracing::debug!("cannot list the outputs: {e:#}");
                return None;
            }
        };
        let Some(output) = outputs::choose(&outputs, self.configured.as_deref()) else {
            if self.unmatched.as_ref() != Some(&outputs) {
                let wanted = match &self.configured {
                    Some(name) => format!("no output is called {name:?}"),
                    None => "no output is a Waveshare monitor or has 1920x480 pixels".into(),
                };
                let names: Vec<String> = outputs.iter().map(Output::to_string).collect();
                tracing::warn!("{wanted}; outputs: {}", names.join(", "));
                self.unmatched = Some(outputs);
            }
            return None;
        };
        // GPUI identifies an output by a hash of its name
        let id = Uuid::new_v5(&Uuid::NAMESPACE_DNS, output.name.as_bytes());
        let display = cx.update(|cx| {
            let displays = cx.displays();
            let display = displays.iter().find(|d| d.uuid().is_ok_and(|u| u == id));
            display.map(|d| d.id())
        });
        let shown_on = self.window.as_ref().map(|(_, id)| *id);
        if display.is_some() && display != shown_on {
            tracing::info!("showing the dashboard on {output}");
            self.unmatched = None;
        }
        display
    }
}

fn options(display: DisplayId) -> WindowOptions {
    WindowOptions {
        // the size comes from the compositor, because all edges are anchored
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.0), px(0.0)),
            size: Size::new(px(0.0), px(0.0)),
        })),
        titlebar: None,
        focus: false,
        kind: WindowKind::LayerShell(LayerShellOptions {
            namespace: "claude-ultrawide".into(),
            layer: Layer::Overlay,
            anchor: Anchor::all(),
            exclusive_zone: Some(px(-1.0)),
            keyboard_interactivity: KeyboardInteractivity::None,
            ..Default::default()
        }),
        display_id: Some(display),
        app_id: Some("claude-ultrawide".into()),
        ..Default::default()
    }
}
