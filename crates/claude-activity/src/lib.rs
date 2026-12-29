//! Live picture of Claude Code and opencode sessions on this machine, read from local files, ending
//! sessions, and the hook, status line command and opencode plugin that record what the files lack.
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
pub mod opencode;
pub mod statusline;
pub mod tracker;
