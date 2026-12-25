//! Finds the monitor for the dashboard.
//!
//! GPUI tells neither the model nor, for a rotated output, the logical size. So the compositor is
//! asked over a short connection of our own.

use std::os::unix::net::UnixStream;
use std::path::Path;

use anyhow::Context as _;
use display_ultrawide_core::view::{HEIGHT, WIDTH};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols::xdg::xdg_output::zv1::client::{zxdg_output_manager_v1, zxdg_output_v1};

/// Start of the EDID model name, such as `WaveShare088`.
const MODEL: &str = "waveshare";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Output {
    /// Connector, such as `HDMI-A-1`.
    pub name: String,
    pub model: String,
    /// After scaling and rotation.
    pub size: (i32, i32),
}

impl std::fmt::Display for Output {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (w, h) = self.size;
        write!(f, "{} ({}, {w}x{h})", self.name, self.model)
    }
}

/// The output called `configured`, or without that the Waveshare monitor, or else one of its size.
pub fn choose<'a>(outputs: &'a [Output], configured: Option<&str>) -> Option<&'a Output> {
    if let Some(name) = configured {
        return outputs.iter().find(|o| o.name == name);
    }
    let is_model = |o: &&Output| o.model.to_lowercase().starts_with(MODEL);
    let is_size = |o: &&Output| o.size == (WIDTH as i32, HEIGHT as i32);
    outputs
        .iter()
        .find(is_model)
        .or_else(|| outputs.iter().find(is_size))
}

/// The outputs of the compositor listening at `socket`.
pub fn list(socket: &Path) -> anyhow::Result<Vec<Output>> {
    let conn = Connection::from_socket(UnixStream::connect(socket)?)?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn)?;
    let qh = queue.handle();
    let manager: zxdg_output_manager_v1::ZxdgOutputManagerV1 = globals
        .bind(&qh, 1..=3, ())
        .context("the compositor lacks xdg-output")?;
    let mut state = State::default();
    globals.contents().with_list(|list| {
        for global in list.iter().filter(|g| g.interface == "wl_output") {
            let index = state.0.len();
            state.0.push(Output::default());
            // version 4 brought the name
            let version = global.version.min(4);
            let output: wl_output::WlOutput =
                globals.registry().bind(global.name, version, &qh, index);
            manager.get_xdg_output(&output, &qh, index);
        }
    });
    queue.roundtrip(&mut state)?;
    // an output that was just removed sends nothing
    state.0.retain(|o| !o.name.is_empty());
    Ok(state.0)
}

#[derive(Default)]
struct State(Vec<Output>);

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore zxdg_output_manager_v1::ZxdgOutputManagerV1);

impl Dispatch<wl_output::WlOutput, usize> for State {
    fn event(
        state: &mut Self,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_output::Event::Geometry { model, .. } => state.0[*index].model = model,
            wl_output::Event::Name { name } => state.0[*index].name = name,
            _ => {}
        }
    }
}

impl Dispatch<zxdg_output_v1::ZxdgOutputV1, usize> for State {
    fn event(
        state: &mut Self,
        _: &zxdg_output_v1::ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_output_v1::Event::LogicalSize { width, height } = event {
            state.0[*index].size = (width, height);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chooses_by_name_then_model_then_size_and_never_any_other() {
        let output = |name: &str, model: &str, size| Output {
            name: name.into(),
            model: model.into(),
            size,
        };
        let desk = output("DP-1", "U2720Q", (3840, 2160));
        let panel = output("HDMI-A-1", "WaveShare088", (1920, 480));
        let bar = output("DP-2", "Bar", (1920, 480));
        let name =
            |outputs: &[Output], configured| choose(outputs, configured).map(|o| o.name.clone());
        let all = [desk.clone(), bar.clone(), panel];
        assert_eq!(name(&all, None).as_deref(), Some("HDMI-A-1"));
        assert_eq!(name(&all, Some("DP-1")).as_deref(), Some("DP-1"));
        assert_eq!(name(&all, Some("DP-9")), None);
        assert_eq!(name(&[desk.clone(), bar], None).as_deref(), Some("DP-2"));
        assert_eq!(name(&[desk], None), None);
    }
}
