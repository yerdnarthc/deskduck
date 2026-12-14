//! Core domain types, settings persistence, and ducking state machine for `MuscDuck`.

#![forbid(unsafe_code)]

mod engine;
mod process_name;
mod settings;
mod update;

pub use engine::{DuckEngine, DuckState, EngineAction, EngineEvent, TargetState, TriggerReading};
pub use process_name::ProcessName;
pub use settings::{AppSettings, SettingsError, TriggerMode, default_settings_path};
pub use update::{
    UpdateAsset, UpdateChannel, UpdateError, UpdateManifest, channel_for_version, is_newer_release,
    select_manifest_asset_url,
};
