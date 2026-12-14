use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use muscduck_core::{AppSettings, ProcessName, TriggerMode};

const GOLDEN_V1_0_1_BETA: &str = include_str!("fixtures/settings_v1_0_1_beta.json");

#[expect(clippy::expect_used, reason = "integration test helper")]
fn temp_test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("muscduck-core-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

#[test]
fn process_name_normalizes_and_compares_case_insensitively() {
    let a = ProcessName::new("  Spotify.EXE  ").expect("valid process name");
    let b = ProcessName::new("spotify").expect("valid process name");
    let c = ProcessName::new("SPOTIFY.exe").expect("valid process name");

    assert_eq!(a.as_str(), "Spotify");
    assert_eq!(a, b);
    assert_eq!(b, c);

    let mut set = HashSet::new();
    set.insert(a);
    assert!(set.contains(&b));
    assert!(set.contains(&c));
    assert_eq!(set.len(), 1);

    assert!(ProcessName::new("").is_none());
    assert!(ProcessName::new("   ").is_none());
    assert!(ProcessName::new(".exe").is_none());
    assert!(ProcessName::new("  .EXE  ").is_none());
}

#[test]
fn golden_v1_0_1_beta_settings_round_trip() {
    let parsed: AppSettings =
        serde_json::from_str(GOLDEN_V1_0_1_BETA).expect("parse golden v1.0.1-beta fixture");

    assert!(parsed.enabled);
    assert_eq!(
        parsed.target_process_name,
        ProcessName::new("Spotify").unwrap()
    );
    assert_eq!(
        parsed.trigger_processes,
        vec![
            ProcessName::new("FL Studio").unwrap(),
            ProcessName::new("Godot").unwrap(),
            ProcessName::new("Discord").unwrap(),
        ]
    );
    assert_eq!(parsed.duck_factor, 0.25);
    assert_eq!(parsed.attack_milliseconds, 100);
    assert_eq!(parsed.hold_milliseconds, 400);
    assert_eq!(parsed.release_milliseconds, 800);
    assert_eq!(parsed.trigger_mode, TriggerMode::Level);
    assert_eq!(parsed.threshold_db, -27.0);
    assert_eq!(parsed.pending_restore_volume, Some(0.85));
    assert_eq!(
        parsed.pending_restore_target,
        Some(ProcessName::new("Spotify").unwrap())
    );
    assert!(
        parsed.check_for_updates,
        "legacy v1.0.1-beta settings without CheckForUpdates must default to true"
    );

    // Round-trip through JSON and verify exact PascalCase keys and values.
    let serialized = serde_json::to_string_pretty(&parsed).expect("serialize settings");
    let mut expected_val: serde_json::Value = serde_json::from_str(GOLDEN_V1_0_1_BETA).unwrap();
    expected_val
        .as_object_mut()
        .expect("golden settings JSON object")
        .insert("CheckForUpdates".to_owned(), serde_json::Value::Bool(true));
    let actual_val: serde_json::Value = serde_json::from_str(&serialized).unwrap();
    assert_eq!(actual_val, expected_val);

    let reparsed: AppSettings = serde_json::from_str(&serialized).expect("reparse settings");
    assert_eq!(reparsed, parsed);
}

#[test]
fn out_of_range_values_clamp_and_normalize_identically_to_v1_0_1_beta() {
    let raw = r#"{
        "Enabled": false,
        "TargetProcessName": "   ",
        "TriggerProcesses": ["  FL Studio.exe ", "fl studio", "", ".exe", "Godot.EXE"],
        "DuckFactor": 5.0,
        "AttackMilliseconds": -50,
        "HoldMilliseconds": 999999,
        "ReleaseMilliseconds": -1,
        "TriggerMode": "level",
        "ThresholdDb": -120.0,
        "PendingRestoreVolume": 1.5,
        "PendingRestoreTarget": "Spotify.exe"
    }"#;

    let settings: AppSettings = serde_json::from_str(raw).expect("parse out-of-range JSON");

    assert!(!settings.enabled);
    assert_eq!(settings.target_process_name.as_str(), "Spotify");
    assert_eq!(settings.trigger_processes.len(), 2);
    assert_eq!(settings.trigger_processes[0].as_str(), "FL Studio");
    assert_eq!(settings.trigger_processes[1].as_str(), "Godot");
    assert_eq!(settings.duck_factor, 1.0);
    assert_eq!(settings.attack_milliseconds, 0);
    assert_eq!(settings.hold_milliseconds, 10000);
    assert_eq!(settings.release_milliseconds, 0);
    assert_eq!(settings.trigger_mode, TriggerMode::Level);
    assert_eq!(settings.threshold_db, -60.0);
    assert_eq!(settings.pending_restore_volume, None);
    assert_eq!(settings.pending_restore_target, None);

    // Unknown TriggerMode falls back to Activity, and DuckFactor below 0.01 clamps to 0.01.
    let low_raw = r#"{ "DuckFactor": 0.0, "TriggerMode": "Bogus", "ThresholdDb": 12.0 }"#;
    let low: AppSettings = serde_json::from_str(low_raw).expect("parse low JSON");
    assert_eq!(low.duck_factor, 0.01);
    assert_eq!(low.trigger_mode, TriggerMode::Activity);
    assert_eq!(low.threshold_db, 0.0);
}

#[test]
fn missing_or_malformed_file_falls_back_to_defaults() {
    let dir = temp_test_dir("fallback");
    let missing = dir.join("does-not-exist.json");
    assert_eq!(AppSettings::load_from(&missing), AppSettings::default());

    let malformed = dir.join("malformed.json");
    fs::write(&malformed, "{ not valid json !!!").unwrap();
    assert_eq!(AppSettings::load_from(&malformed), AppSettings::default());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn save_to_atomically_replaces_file_without_leaving_temp_files() {
    let dir = temp_test_dir("atomic-save");
    let path = dir.join("nested").join("settings.json");

    let mut settings = AppSettings::default();
    settings.save_to(&path).expect("first save");
    assert_eq!(AppSettings::load_from(&path), settings);

    // Overwrite existing file atomically.
    settings.enabled = false;
    settings.duck_factor = 0.5;
    settings.pending_restore_volume = Some(0.75);
    settings.pending_restore_target = ProcessName::new("Spotify.exe");
    settings.save_to(&path).expect("second save");

    let loaded = AppSettings::load_from(&path);
    assert_eq!(loaded, settings);

    // Verify no leftover sibling .tmp files.
    let entries: Vec<_> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries, vec!["settings.json"]);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn check_for_updates_defaults_true_and_persists_false() {
    let missing_key: AppSettings =
        serde_json::from_str(r#"{ "Enabled": true }"#).expect("parse without CheckForUpdates");
    assert!(
        missing_key.check_for_updates,
        "missing CheckForUpdates must default to true"
    );

    let dir = temp_test_dir("check-for-updates");
    let path = dir.join("settings.json");

    let settings = AppSettings {
        check_for_updates: false,
        ..AppSettings::default()
    };
    settings.save_to(&path).expect("save CheckForUpdates=false");

    let loaded = AppSettings::load_from(&path);
    assert!(
        !loaded.check_for_updates,
        "persisted CheckForUpdates=false must reload as false"
    );

    let _ = fs::remove_dir_all(&dir);
}
