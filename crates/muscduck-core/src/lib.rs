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
    INNO_APP_UNINSTALL_SUBKEY, InstallMode, UpdateAsset, UpdateChannel, UpdateError,
    UpdateManifest, channel_for_version, detect_install_mode_from_locations, is_newer_release,
    select_manifest_asset_url, sha256_hex_reader, verify_file_sha256, verify_sha256_hex,
};
