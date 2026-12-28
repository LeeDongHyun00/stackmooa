mod ai;
mod app;
mod autostart;
pub mod budget;
pub mod collect;
mod commands;
mod connect;
pub mod contracts;
mod demo;
mod dialog;
mod edge;
mod errors;
mod events;
pub mod home;
mod link;
mod logs;
mod menu;
pub mod net;
mod place;
mod probe;
pub mod redact;
pub mod rules;
pub mod secrets;
pub mod settings;
mod shape;
mod state;
mod still_open;
pub mod store;
#[cfg(test)]
mod testing;
mod texts;
mod tray;
mod updates;
mod window;

pub use app::run;

include!("command_names.rs");
