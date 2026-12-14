//! Persistent user settings with `v1.0.1-beta` JSON parity and atomic saves.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize, Serializer};
use thiserror::Error;

use crate::ProcessName;

const DEFAULT_TARGET: &str = "Spotify";
const DEFAULT_DUCK_FACTOR: f64 = 0.25;
const DEFAULT_ATTACK_MS: u32 = 100;
const DEFAULT_HOLD_MS: u32 = 400;
const DEFAULT_RELEASE_MS: u32 = 800;
const DEFAULT_THRESHOLD_DB: f64 = -30.0;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Errors returned when locating or persisting [`AppSettings`].
#[derive(Debug, Error)]
pub enum SettingsError {
    /// `%APPDATA%` environment variable was not set.
    #[error("APPDATA environment variable is not set")]
    MissingAppData,

    /// Failed to serialize settings to JSON.
    #[error("failed to serialize settings: {0}")]
    Serialize(#[from] serde_json::Error),

    /// Filesystem I/O error while saving settings.
    #[error("settings I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// How `MuscDuck` decides whether a trigger app is actively interrupting audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub enum TriggerMode {
    /// Duck whenever a trigger session is active (ignores loudness).
    #[default]
    Activity,
    /// Duck whenever a trigger session's peak level exceeds `threshold_db`.
    Level,
}

impl TriggerMode {
    fn from_raw(raw: &str) -> Self {
        if raw.eq_ignore_ascii_case("Level") {
            Self::Level
        } else {
            Self::Activity
        }
    }
}

/// Persisted user configuration with 1:1 `v1.0.1-beta` `PascalCase` JSON schema parity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "RawAppSettings", rename_all = "PascalCase")]
pub struct AppSettings {
    pub enabled: bool,
    pub target_process_name: ProcessName,
    pub trigger_processes: Vec<ProcessName>,
    pub duck_factor: f64,
    pub attack_milliseconds: u32,
    pub hold_milliseconds: u32,
    pub release_milliseconds: u32,
    pub trigger_mode: TriggerMode,
    pub threshold_db: f64,
    pub pending_restore_volume: Option<f32>,
    #[serde(serialize_with = "serialize_optional_process_name")]
    pub pending_restore_target: Option<ProcessName>,
    pub check_for_updates: bool,
}

#[expect(
    clippy::ref_option,
    reason = "serde serialize_with requires &Option<T>"
)]
fn serialize_optional_process_name<S: Serializer>(
    value: &Option<ProcessName>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(name) => serializer.serialize_str(name.as_str()),
        None => serializer.serialize_str(""),
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            target_process_name: default_target(),
            trigger_processes: default_triggers(),
            duck_factor: DEFAULT_DUCK_FACTOR,
            attack_milliseconds: DEFAULT_ATTACK_MS,
            hold_milliseconds: DEFAULT_HOLD_MS,
            release_milliseconds: DEFAULT_RELEASE_MS,
            trigger_mode: TriggerMode::Activity,
            threshold_db: DEFAULT_THRESHOLD_DB,
            pending_restore_volume: None,
            pending_restore_target: None,
            check_for_updates: true,
        }
    }
}

impl AppSettings {
    /// Configured triggers that can participate in detection. The music app
    /// can stay in the saved list for when a different music app is selected.
    pub fn configured_trigger_apps(&self) -> impl Iterator<Item = &ProcessName> {
        self.trigger_processes
            .iter()
            .filter(|name| *name != &self.target_process_name)
    }

    /// A latched audio-level trigger clears when its peak falls below this level.
    #[must_use]
    pub fn release_threshold_db(&self) -> f64 {
        const HYSTERESIS_DB: f64 = 3.0;
        self.threshold_db - HYSTERESIS_DB
    }

    /// Clamps and normalizes all fields in place to match `v1.0.1-beta` invariants.
    pub fn normalize(&mut self) {
        let mut seen = HashSet::new();
        self.trigger_processes
            .retain(|name| seen.insert(name.clone()));

        self.duck_factor = clamp_finite(self.duck_factor, 0.01, 1.00, DEFAULT_DUCK_FACTOR);
        self.attack_milliseconds = self.attack_milliseconds.min(5000);
        self.hold_milliseconds = self.hold_milliseconds.min(10000);
        self.release_milliseconds = self.release_milliseconds.min(10000);
        self.threshold_db = clamp_finite(self.threshold_db, -60.0, 0.0, DEFAULT_THRESHOLD_DB);

        match self.pending_restore_volume {
            Some(vol) if vol.is_finite() && (0.0..=1.0).contains(&vol) => {}
            _ => {
                self.pending_restore_volume = None;
                self.pending_restore_target = None;
            }
        }
    }

    /// Loads settings from `path`, falling back cleanly to [`AppSettings::default`]
    /// if the file is missing, unreadable, or malformed JSON.
    #[must_use]
    pub fn load_from(path: &Path) -> Self {
        let Ok(contents) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str::<Self>(&contents).unwrap_or_default()
    }

    /// Loads settings from `%APPDATA%\MuscDuck\settings.json`, falling back to defaults.
    #[must_use]
    pub fn load_default() -> Self {
        default_settings_path()
            .map(|path| Self::load_from(&path))
            .unwrap_or_default()
    }

    /// Atomically persists settings to `path` via a sibling temporary file + rename.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::Serialize`] if JSON serialization fails, or
    /// [`SettingsError::Io`] if creating directories, writing, syncing, or
    /// renaming the temporary file fails.
    pub fn save_to(&self, path: &Path) -> Result<(), SettingsError> {
        let mut normalized = self.clone();
        normalized.normalize();

        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;

        let json = serde_json::to_string_pretty(&normalized)?;
        let tmp_path = sibling_temp_path(path);

        let write_result = (|| -> std::io::Result<()> {
            let mut file = File::create(&tmp_path)?;
            file.write_all(json.as_bytes())?;
            file.sync_all()?;
            Ok(())
        })();

        if let Err(err) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(SettingsError::Io(err));
        }

        if let Err(err) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(SettingsError::Io(err));
        }

        Ok(())
    }

    /// Atomically persists settings to `%APPDATA%\MuscDuck\settings.json`.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::MissingAppData`] if `%APPDATA%` is unset, or
    /// any error returned by [`Self::save_to`].
    pub fn save_default(&self) -> Result<(), SettingsError> {
        let path = default_settings_path()?;
        self.save_to(&path)
    }
}

/// Returns `%APPDATA%\MuscDuck\settings.json`.
///
/// # Errors
///
/// Returns [`SettingsError::MissingAppData`] if the `APPDATA` environment variable is unset.
pub fn default_settings_path() -> Result<PathBuf, SettingsError> {
    let app_data = std::env::var_os("APPDATA").ok_or(SettingsError::MissingAppData)?;
    Ok(PathBuf::from(app_data)
        .join("MuscDuck")
        .join("settings.json"))
}

fn sibling_temp_path(path: &Path) -> PathBuf {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("settings.json");
    let pid = std::process::id();
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!("{file_name}.{pid}.{seq}.tmp"))
}

fn default_target() -> ProcessName {
    ProcessName::from_normalized(DEFAULT_TARGET)
}

fn default_triggers() -> Vec<ProcessName> {
    ["FL Studio", "Godot"]
        .into_iter()
        .filter_map(ProcessName::new)
        .collect()
}

fn clamp_finite(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

fn default_true() -> bool {
    true
}
fn default_target_raw() -> String {
    DEFAULT_TARGET.to_owned()
}
fn default_triggers_raw() -> Vec<String> {
    vec!["FL Studio".to_owned(), "Godot".to_owned()]
}
fn default_duck_factor_raw() -> f64 {
    DEFAULT_DUCK_FACTOR
}
fn default_attack_raw() -> i64 {
    i64::from(DEFAULT_ATTACK_MS)
}
fn default_hold_raw() -> i64 {
    i64::from(DEFAULT_HOLD_MS)
}
fn default_release_raw() -> i64 {
    i64::from(DEFAULT_RELEASE_MS)
}
fn default_trigger_mode_raw() -> String {
    "Activity".to_owned()
}
fn default_threshold_db_raw() -> f64 {
    DEFAULT_THRESHOLD_DB
}

/// Wire representation matching `v1.0.1-beta` JSON before normalization/clamping.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawAppSettings {
    #[serde(default = "default_true")]
    enabled: bool,
    #[serde(default = "default_target_raw")]
    target_process_name: String,
    #[serde(default = "default_triggers_raw")]
    trigger_processes: Vec<String>,
    #[serde(default = "default_duck_factor_raw")]
    duck_factor: f64,
    #[serde(default = "default_attack_raw")]
    attack_milliseconds: i64,
    #[serde(default = "default_hold_raw")]
    hold_milliseconds: i64,
    #[serde(default = "default_release_raw")]
    release_milliseconds: i64,
    #[serde(default = "default_trigger_mode_raw")]
    trigger_mode: String,
    #[serde(default = "default_threshold_db_raw")]
    threshold_db: f64,
    #[serde(default)]
    pending_restore_volume: Option<f32>,
    #[serde(default)]
    pending_restore_target: String,
    #[serde(default = "default_true")]
    check_for_updates: bool,
}

impl From<RawAppSettings> for AppSettings {
    fn from(raw: RawAppSettings) -> Self {
        let target_process_name =
            ProcessName::new(&raw.target_process_name).unwrap_or_else(default_target);

        let mut seen = HashSet::new();
        let trigger_processes = raw
            .trigger_processes
            .into_iter()
            .filter_map(ProcessName::new)
            .filter(|name| seen.insert(name.clone()))
            .collect();

        let pending_restore_volume = raw
            .pending_restore_volume
            .filter(|vol| vol.is_finite() && (0.0..=1.0).contains(vol));

        let pending_restore_target =
            pending_restore_volume.and_then(|_| ProcessName::new(&raw.pending_restore_target));

        let mut settings = Self {
            enabled: raw.enabled,
            target_process_name,
            trigger_processes,
            duck_factor: clamp_finite(raw.duck_factor, 0.01, 1.00, DEFAULT_DUCK_FACTOR),
            attack_milliseconds: u32::try_from(raw.attack_milliseconds.clamp(0, 5000)).unwrap_or(0),
            hold_milliseconds: u32::try_from(raw.hold_milliseconds.clamp(0, 10000)).unwrap_or(0),
            release_milliseconds: u32::try_from(raw.release_milliseconds.clamp(0, 10000))
                .unwrap_or(0),
            trigger_mode: TriggerMode::from_raw(&raw.trigger_mode),
            threshold_db: clamp_finite(raw.threshold_db, -60.0, 0.0, DEFAULT_THRESHOLD_DB),
            pending_restore_volume,
            pending_restore_target,
            check_for_updates: raw.check_for_updates,
        };
        settings.normalize();
        settings
    }
}
