//! Live picture of Claude Code sessions on this machine, read from its local files, ending
//! sessions, and the hook and status line commands that record what the files lack.
//!
//! Shared logic for programs that show or control sessions. It knows nothing about the program
//! using it: no configuration, no default paths, no user interface. The caller passes every path,
//! name and threshold in.

pub mod blink;
pub mod claude;
pub mod close;
pub mod hook;
pub mod hooks_install;
pub mod model;
pub mod statusline;
pub mod tracker;
