//! Live picture of Claude Code sessions on this machine, read from its local files, and ending
//! sessions.
//!
//! Shared logic for programs that show or control sessions. It knows nothing about the program
//! using it: no configuration, no default paths, no user interface. The caller passes every path
//! and threshold in.

pub mod claude;
pub mod close;
pub mod model;
pub mod tracker;
