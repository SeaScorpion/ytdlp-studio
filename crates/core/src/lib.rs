//! YTDLP Studio's engine. The window (src-tauri) and the test server both
//! drive it through `Engine::call`.
pub mod args;
pub mod db;
pub mod engine;
pub mod folders;
pub mod metadata;
pub mod migrate;
pub mod model;
pub mod options;
pub mod plugins;
pub mod probe;
pub mod process;
pub mod rules;
pub mod tools;
mod api;
mod runner;
mod schedule;

pub use engine::Engine;
