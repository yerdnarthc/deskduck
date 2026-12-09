//! Core domain types, settings persistence, and ducking state machine for `DeskDuck`.

#![forbid(unsafe_code)]

mod engine;
mod process_name;
mod settings;

pub use engine::{DuckEngine, DuckState, EngineAction, EngineEvent, TargetState, TriggerReading};
pub use process_name::ProcessName;
pub use settings::{AppSettings, SettingsError, TriggerMode, default_settings_path};
