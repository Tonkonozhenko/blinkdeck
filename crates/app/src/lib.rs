//! The parts of `claude-ultrawide` that need the desktop or draw: input times and the user
//! interface. Tracking is in `claude-activity`, layout and texts in `claude-ultrawide-core`.

pub mod engine;
pub mod input;
pub mod monitor;
pub mod offscreen;
pub mod outputs;
pub mod ui;
