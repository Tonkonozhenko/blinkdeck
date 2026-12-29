//! Sessions of opencode 2.x. A plugin inside its server processes records them (`plugin.js`, checked with
//! opencode 2.4.4); this module installs the plugin and reads what it wrote.

pub mod install;
pub mod store;
