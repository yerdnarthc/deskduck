use std::time::{Duration, Instant};

use deskduck_core::{
    AppSettings, DuckEngine, DuckState, EngineAction, EngineEvent, ProcessName, TargetState,
    TriggerMode, TriggerReading,
};

#[expect(clippy::expect_used, reason = "integration test helper")]
fn pname(raw: &str) -> ProcessName {
    ProcessName::new(raw).expect("valid test process name")
}

fn active_reading(name: &str, peak_db: f64) -> TriggerReading {
    TriggerReading {
        name: pname(name),
        peak_db,
        is_active: true,
    }
}

fn inactive_reading(name: &str, peak_db: f64) -> TriggerReading {
    TriggerReading {
        name: pname(name),
        peak_db,
        is_active: false,
    }
}

fn target_present(volume: f32, sig: &str) -> TargetState {
    TargetState::Present {
        volume,
        signature: sig.to_owned(),
    }
}

fn volume_actions(actions: &[EngineAction]) -> Vec<f32> {
    actions
        .iter()
        .filter_map(|a| match a {
            EngineAction::SetTargetVolume { volume, .. } => Some(*volume),
            _ => None,
        })
        .collect()
}

fn persisted_settings(actions: &[EngineAction]) -> Vec<&AppSettings> {
    actions
        .iter()
        .filter_map(|a| match a {
            EngineAction::PersistSettings(s) => Some(s),
            _ => None,
        })
        .collect()
}

fn assert_approx(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1e-4,
        "expected {expected:.4}, got {actual:.4}"
    );
}

#[test]
fn startup_recovers_matching_pending_restore_and_clears_mismatched_target() {
    let mut matching = AppSettings {
        target_process_name: pname("Spotify"),
        pending_restore_volume: Some(0.8),
        pending_restore_target: Some(pname("spotify.exe")),
        ..AppSettings::default()
    };
    matching.normalize();
    let (engine, actions) = DuckEngine::new(matching);
    assert_eq!(engine.state(), DuckState::Normal);
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, EngineAction::Log(msg) if msg.contains("recovered un-restored volume 0.80"))),
        "expected recovery log, got {actions:?}"
    );
    assert_eq!(persisted_settings(&actions), Vec::<&AppSettings>::new());

    // Mismatched target clears pending restore and emits PersistSettings.
    let mismatched = AppSettings {
        target_process_name: pname("Spotify"),
        pending_restore_volume: Some(0.8),
        pending_restore_target: Some(pname("VLC")),
        ..AppSettings::default()
    };
    let (engine, actions) = DuckEngine::new(mismatched);
    assert_eq!(engine.settings().pending_restore_volume, None);
    assert_eq!(engine.settings().pending_restore_target, None);
    assert_eq!(persisted_settings(&actions).len(), 1);
    assert_eq!(persisted_settings(&actions)[0].pending_restore_volume, None);
}

#[test]
fn activity_mode_ducks_on_configured_trigger_and_ignores_target_and_unconfigured() {
    let t0 = Instant::now();
    let settings = AppSettings {
        target_process_name: pname("Spotify"),
        trigger_processes: vec![pname("FL Studio"), pname("Spotify")],
        duck_factor: 0.25,
        attack_milliseconds: 0,
        hold_milliseconds: 200,
        release_milliseconds: 0,
        trigger_mode: TriggerMode::Activity,
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings);

    // Unconfigured app and target app itself must NOT trigger ducking.
    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![
            active_reading("Chrome", -6.0),
            active_reading("spotify.exe", -3.0),
        ],
        target: target_present(0.8, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Normal);
    assert_eq!(volume_actions(&actions), Vec::<f32>::new());

    // Configured trigger active -> instant 0 ms attack lands directly in Ducked.
    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(10),
        readings: vec![active_reading("fl studio.exe", -60.0)],
        target: target_present(0.8, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducked);
    assert_eq!(engine.active_triggers(), &[pname("FL Studio")]);
    assert_eq!(volume_actions(&actions).len(), 1);
    assert_approx(volume_actions(&actions)[0], 0.2);
    assert_eq!(engine.next_deadline(), None);

    // Trigger goes inactive -> Holding for 200 ms.
    let t_hold = t0 + Duration::from_millis(50);
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t_hold,
        readings: vec![inactive_reading("FL Studio", -60.0)],
        target: target_present(0.2, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Holding);
    assert_eq!(
        engine.next_deadline(),
        Some(t_hold + Duration::from_millis(200))
    );

    // Hold elapses -> instant 0 ms release restores 0.8 and returns to Normal.
    let actions = engine.handle_event(EngineEvent::Tick {
        now: t_hold + Duration::from_millis(200),
    });
    assert_eq!(engine.state(), DuckState::Normal);
    assert_eq!(engine.next_deadline(), None);
    assert_eq!(volume_actions(&actions).len(), 1);
    assert_approx(volume_actions(&actions)[0], 0.8);
    assert_eq!(engine.settings().pending_restore_volume, None);
}

#[test]
fn ducked_trigger_handoffs_publish_only_membership_changes_without_volume_writes() {
    for trigger_mode in [TriggerMode::Activity, TriggerMode::Level] {
        let settings = AppSettings {
            trigger_mode,
            threshold_db: -48.0,
            trigger_processes: vec![pname("Call"), pname("Browser")],
            attack_milliseconds: 0,
            ..AppSettings::default()
        };
        let (mut engine, _) = DuckEngine::new(settings);
        let now = Instant::now();
        let refresh = |readings| EngineEvent::Refresh {
            now,
            readings,
            target: target_present(0.8, "same-session"),
        };
        let _ = engine.handle_event(refresh(vec![active_reading("Call", -10.0)]));
        assert_eq!(engine.state(), DuckState::Ducked);

        for (readings, expected) in [
            (
                vec![
                    active_reading("Call", -10.0),
                    active_reading("Browser", -20.0),
                ],
                vec![pname("Call"), pname("Browser")],
            ),
            (
                vec![
                    active_reading("browser", -15.0),
                    active_reading("Call", -8.0),
                ],
                vec![],
            ),
            (
                vec![
                    inactive_reading("Call", -60.0),
                    active_reading("Browser", -12.0),
                ],
                vec![pname("Browser")],
            ),
            (vec![active_reading("Browser", -8.0)], vec![]),
        ] {
            let actions = engine.handle_event(refresh(readings));
            assert_eq!(volume_actions(&actions), Vec::<f32>::new());
            assert_eq!(engine.next_deadline(), None);
            let updates: Vec<_> = actions
                .iter()
                .filter_map(|a| match a {
                    EngineAction::StateChanged {
                        state,
                        active_triggers,
                        reason,
                        ..
                    } => {
                        assert_eq!(*state, DuckState::Ducked);
                        assert_eq!(reason, engine.reason());
                        Some(active_triggers)
                    }
                    _ => None,
                })
                .collect();
            if expected.is_empty() {
                assert_eq!(updates.len(), 0, "{trigger_mode:?}");
            } else {
                assert_eq!(updates, [&expected], "{trigger_mode:?}");
            }
        }
    }
}

#[test]
fn handoff_during_attack_preserves_the_ramp_and_does_not_duplicate_phase_events() {
    let (mut engine, _) = DuckEngine::new(AppSettings {
        trigger_processes: vec![pname("Call"), pname("Browser")],
        attack_milliseconds: 100,
        ..AppSettings::default()
    });
    let start = Instant::now();
    for (elapsed, name) in [(0, "Call"), (10, "Browser")] {
        let actions = engine.handle_event(EngineEvent::Refresh {
            now: start + Duration::from_millis(elapsed),
            readings: vec![active_reading(name, -12.0)],
            target: target_present(0.8, "s1"),
        });
        let updates: Vec<_> = actions
            .iter()
            .filter_map(|action| match action {
                EngineAction::StateChanged {
                    state,
                    active_triggers,
                    ..
                } => Some((*state, active_triggers.as_slice())),
                _ => None,
            })
            .collect();
        assert_eq!(updates, [(DuckState::Ducking, &[pname(name)][..])]);
        assert_eq!(
            engine.next_deadline(),
            Some(start + Duration::from_millis(25))
        );
        assert_eq!(volume_actions(&actions).len(), 0);
    }
    let _ = engine.handle_event(EngineEvent::Tick {
        now: start + Duration::from_millis(100),
    });
    assert_eq!(engine.state(), DuckState::Ducked);
}

#[test]
fn disabling_restores_immediately_and_reenabling_returns_to_normal() {
    let t0 = Instant::now();
    let settings = AppSettings {
        attack_milliseconds: 0,
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings.clone());

    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(1.0, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducked);

    let mut disabled = settings.clone();
    disabled.enabled = false;
    engine.update_settings(disabled);
    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(10),
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(0.25, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Disabled);
    assert_eq!(volume_actions(&actions), vec![1.0]);
    assert_eq!(engine.settings().pending_restore_volume, None);

    // Re-enable with no active triggers -> Normal.
    engine.update_settings(settings);
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(20),
        readings: vec![],
        target: target_present(1.0, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Normal);
}

#[test]
fn linear_25ms_attack_hold_and_release_ramps() {
    let t0 = Instant::now();
    let settings = AppSettings {
        duck_factor: 0.2,
        attack_milliseconds: 100,
        hold_milliseconds: 100,
        release_milliseconds: 100,
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings);
    assert_eq!(engine.next_deadline(), None);

    // Start attack at t0: 1.0 -> 0.2 over 100 ms (4 steps of 25 ms: 0.8, 0.6, 0.4, 0.2).
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(1.0, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducking);
    assert_eq!(engine.next_deadline(), Some(t0 + Duration::from_millis(25)));

    for (step, expected_vol) in [(25, 0.8_f32), (50, 0.6), (75, 0.4), (100, 0.2)] {
        let actions = engine.handle_event(EngineEvent::Tick {
            now: t0 + Duration::from_millis(step),
        });
        assert_eq!(volume_actions(&actions).len(), 1);
        assert_approx(volume_actions(&actions)[0], expected_vol);
    }
    assert_eq!(engine.state(), DuckState::Ducked);
    assert_eq!(engine.next_deadline(), None);

    // Trigger stops at t0 + 150 ms -> Holding until t0 + 250 ms.
    let t_hold = t0 + Duration::from_millis(150);
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t_hold,
        readings: vec![],
        target: target_present(0.2, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Holding);
    assert_eq!(
        engine.next_deadline(),
        Some(t_hold + Duration::from_millis(100))
    );

    // Hold finishes at t_hold + 100 ms -> Releasing over 100 ms.
    let t_rel = t_hold + Duration::from_millis(100);
    let _ = engine.handle_event(EngineEvent::Tick { now: t_rel });
    assert_eq!(engine.state(), DuckState::Releasing);
    assert_eq!(
        engine.next_deadline(),
        Some(t_rel + Duration::from_millis(25))
    );

    for (step, expected_vol) in [(25, 0.4_f32), (50, 0.6), (75, 0.8), (100, 1.0)] {
        let actions = engine.handle_event(EngineEvent::Tick {
            now: t_rel + Duration::from_millis(step),
        });
        assert_approx(volume_actions(&actions)[0], expected_vol);
    }
    assert_eq!(engine.state(), DuckState::Normal);
    assert_eq!(engine.next_deadline(), None);
}

#[test]
fn mid_attack_trigger_vanish_queues_hold_and_completes_attack_first() {
    let t0 = Instant::now();
    let settings = AppSettings {
        duck_factor: 0.2,
        attack_milliseconds: 100,
        hold_milliseconds: 50,
        release_milliseconds: 0,
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings);

    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(1.0, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducking);

    // Mid-attack (50 ms), trigger vanishes. Engine must stay Ducking until attack finishes.
    let _ = engine.handle_event(EngineEvent::Tick {
        now: t0 + Duration::from_millis(50),
    });
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(50),
        readings: vec![],
        target: target_present(0.6, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducking);

    // Attack finishes at 100 ms -> immediately enters Holding for 50 ms.
    let _ = engine.handle_event(EngineEvent::Tick {
        now: t0 + Duration::from_millis(100),
    });
    assert_eq!(engine.state(), DuckState::Holding);
    assert_eq!(
        engine.next_deadline(),
        Some(t0 + Duration::from_millis(150))
    );

    // Hold finishes at 150 ms -> instant 0 ms release back to Normal.
    let actions = engine.handle_event(EngineEvent::Tick {
        now: t0 + Duration::from_millis(150),
    });
    assert_eq!(engine.state(), DuckState::Normal);
    assert_approx(volume_actions(&actions)[0], 1.0);
}

#[test]
fn trigger_returning_during_hold_stays_ducked_and_mid_release_reverses_smoothly() {
    let t0 = Instant::now();
    let settings = AppSettings {
        duck_factor: 0.2,
        attack_milliseconds: 100,
        hold_milliseconds: 100,
        release_milliseconds: 100,
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings);

    // Reach Ducked.
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(1.0, "s1"),
    });
    let _ = engine.handle_event(EngineEvent::Tick {
        now: t0 + Duration::from_millis(100),
    });
    assert_eq!(engine.state(), DuckState::Ducked);

    // Enter Holding, then trigger returns before hold expires -> back to Ducked.
    let t_hold = t0 + Duration::from_millis(110);
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t_hold,
        readings: vec![],
        target: target_present(0.2, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Holding);

    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t_hold + Duration::from_millis(40),
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(0.2, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducked);
    assert_eq!(engine.next_deadline(), None);

    // Enter Holding -> Releasing, advance halfway (volume = 0.6), then re-trigger.
    let t_hold2 = t0 + Duration::from_millis(200);
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t_hold2,
        readings: vec![],
        target: target_present(0.2, "s1"),
    });
    let t_rel = t_hold2 + Duration::from_millis(100);
    let _ = engine.handle_event(EngineEvent::Tick { now: t_rel });
    assert_eq!(engine.state(), DuckState::Releasing);

    let t_mid = t_rel + Duration::from_millis(50);
    let _ = engine.handle_event(EngineEvent::Tick { now: t_mid });
    assert_approx(engine.current_volume(), 0.6);

    // Re-trigger reverses from 0.6 -> 0.2 over 100 ms.
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t_mid,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(0.6, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducking);

    // Halfway through reversal (50 ms): 0.6 -> 0.4.
    let actions = engine.handle_event(EngineEvent::Tick {
        now: t_mid + Duration::from_millis(50),
    });
    assert_approx(volume_actions(&actions)[0], 0.4);

    // End of reversal (100 ms): lands at 0.2 Ducked.
    let actions = engine.handle_event(EngineEvent::Tick {
        now: t_mid + Duration::from_millis(100),
    });
    assert_approx(volume_actions(&actions)[0], 0.2);
    assert_eq!(engine.state(), DuckState::Ducked);
}

#[test]
fn level_mode_hysteresis_latches_and_unlatches_with_3db_gap() {
    let t0 = Instant::now();
    let settings = AppSettings {
        trigger_processes: vec![pname("Discord")],
        trigger_mode: TriggerMode::Level,
        threshold_db: -30.0,
        attack_milliseconds: 0,
        hold_milliseconds: 100,
        release_milliseconds: 0,
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings);

    // Below threshold (-30.1 dB) -> stays Normal.
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("Discord", -30.1)],
        target: target_present(1.0, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Normal);

    // Hits threshold (-30.0 dB) -> latches and ducks.
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(10),
        readings: vec![active_reading("Discord", -30.0)],
        target: target_present(1.0, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducked);

    // Drops to -32.9 dB (within 3.0 dB hysteresis band) -> stays latched & Ducked.
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(20),
        readings: vec![active_reading("discord.exe", -32.9)],
        target: target_present(0.25, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducked);

    // Drops to -33.0 dB (exact boundary: `< threshold - 3.0` is false) -> still latched.
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(30),
        readings: vec![active_reading("Discord", -33.0)],
        target: target_present(0.25, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducked);

    // Drops below -33.0 dB (-33.1 dB) -> unlatches and enters Holding.
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(40),
        readings: vec![active_reading("Discord", -33.1)],
        target: target_present(0.25, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Holding);
}

#[test]
fn level_mode_unlatches_when_inactive_or_vanished_case_insensitively() {
    let t0 = Instant::now();
    let settings = AppSettings {
        trigger_processes: vec![pname("Discord")],
        trigger_mode: TriggerMode::Level,
        threshold_db: -30.0,
        attack_milliseconds: 0,
        hold_milliseconds: 100,
        release_milliseconds: 0,
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings);

    // Latch with "Discord.exe".
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("Discord.exe", -20.0)],
        target: target_present(1.0, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducked);

    // Session disappears completely -> latch cleaned up, enters Holding.
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(10),
        readings: vec![],
        target: target_present(0.25, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Holding);

    // Returns below threshold (-31.0 dB) with different casing -> must NOT be latched!
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(20),
        readings: vec![active_reading("discord", -31.0)],
        target: target_present(0.25, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Holding);

    // Re-latch and then go inactive while peak_db is still high -> unlatches.
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(30),
        readings: vec![active_reading("DISCORD", -15.0)],
        target: target_present(0.25, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducked);

    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(40),
        readings: vec![inactive_reading("discord", -15.0)],
        target: target_present(0.25, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Holding);
}

#[test]
fn test_duck_lifecycle_and_guards() {
    let t0 = Instant::now();
    let settings = AppSettings {
        duck_factor: 0.25,
        attack_milliseconds: 50,
        hold_milliseconds: 5000, // TestDuck always uses 400 ms hold, ignoring user hold
        release_milliseconds: 50,
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings);

    // Target missing -> TestDuck logs and stays Normal.
    let actions = engine.handle_event(EngineEvent::TestDuck {
        now: t0,
        target: TargetState::Missing,
    });
    assert_eq!(engine.state(), DuckState::Normal);
    assert_eq!(volume_actions(&actions), Vec::<f32>::new());

    // Start TestDuck with target at 0.8 -> Ducking (persists 0.8).
    let actions = engine.handle_event(EngineEvent::TestDuck {
        now: t0,
        target: target_present(0.8, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducking);
    assert_eq!(persisted_settings(&actions).len(), 1);
    assert_eq!(
        persisted_settings(&actions)[0].pending_restore_volume,
        Some(0.8)
    );

    // Re-invoking TestDuck while active is ignored.
    let actions = engine.handle_event(EngineEvent::TestDuck {
        now: t0 + Duration::from_millis(10),
        target: target_present(0.6, "s1"),
    });
    assert_eq!(actions, Vec::<EngineAction>::new());

    // Attack finishes at t0 + 50 ms -> Ducked, 400 ms test hold scheduled.
    let t_ducked = t0 + Duration::from_millis(50);
    let actions = engine.handle_event(EngineEvent::Tick { now: t_ducked });
    assert_eq!(engine.state(), DuckState::Ducked);
    assert_approx(volume_actions(&actions)[0], 0.2);
    assert_eq!(
        engine.next_deadline(),
        Some(t_ducked + Duration::from_millis(400))
    );

    // 400 ms hold elapses -> Releasing.
    let t_rel = t_ducked + Duration::from_millis(400);
    let _ = engine.handle_event(EngineEvent::Tick { now: t_rel });
    assert_eq!(engine.state(), DuckState::Releasing);

    // Release finishes at t_rel + 50 ms -> Normal, persisted capture cleared.
    let actions = engine.handle_event(EngineEvent::Tick {
        now: t_rel + Duration::from_millis(50),
    });
    assert_eq!(engine.state(), DuckState::Normal);
    assert_approx(volume_actions(&actions)[0], 0.8);
    assert_eq!(engine.settings().pending_restore_volume, None);
    assert_eq!(engine.next_deadline(), None);

    // TestDuck is skipped while a real duck cycle is active.
    let t_trigger = t_rel + Duration::from_millis(100);
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t_trigger,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(0.8, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducking);

    let actions = engine.handle_event(EngineEvent::TestDuck {
        now: t_trigger + Duration::from_millis(10),
        target: target_present(0.6, "s1"),
    });
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, EngineAction::Log(msg) if msg.contains("skipped"))),
        "expected skip log, got {actions:?}"
    );
}

#[test]
fn target_missing_at_duck_start_and_appearing_mid_duck_plus_new_session_signature() {
    let t0 = Instant::now();
    let settings = AppSettings {
        duck_factor: 0.25,
        attack_milliseconds: 0,
        hold_milliseconds: 100,
        release_milliseconds: 0,
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings);

    // Trigger active while target is missing -> logically Ducked, no capture yet.
    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: TargetState::Missing,
    });
    assert_eq!(engine.state(), DuckState::Ducked);
    assert!(engine.reason().contains("target not found"));
    assert_eq!(volume_actions(&actions), Vec::<f32>::new());
    assert_eq!(engine.settings().pending_restore_volume, None);

    // Target appears mid-duck at 0.8 -> captures 0.8 and ducks to 0.2.
    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(20),
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(0.8, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducked);
    assert_eq!(volume_actions(&actions).len(), 1);
    assert_approx(volume_actions(&actions)[0], 0.2);
    assert_eq!(engine.settings().pending_restore_volume, Some(0.8));

    // Same signature on next refresh -> no redundant SetTargetVolume.
    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(30),
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(0.2, "s1"),
    });
    assert_eq!(volume_actions(&actions), Vec::<f32>::new());

    // New target session appears (signature changes "s1" -> "s1|s2") -> re-applies 0.2.
    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(40),
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(0.2, "s1|s2"),
    });
    assert_eq!(volume_actions(&actions).len(), 1);
    assert_approx(volume_actions(&actions)[0], 0.2);
}

#[test]
fn target_disappearing_mid_release_retains_pending_restore_and_reconciles_on_return() {
    let t0 = Instant::now();
    let settings = AppSettings {
        duck_factor: 0.25,
        attack_milliseconds: 0,
        hold_milliseconds: 50,
        release_milliseconds: 50,
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings);

    // Duck from 0.8 -> 0.2.
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(0.8, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducked);

    // Trigger stops -> Holding -> Releasing.
    let t_hold = t0 + Duration::from_millis(10);
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t_hold,
        readings: vec![],
        target: target_present(0.2, "s1"),
    });
    let t_rel = t_hold + Duration::from_millis(50);
    let _ = engine.handle_event(EngineEvent::Tick { now: t_rel });
    assert_eq!(engine.state(), DuckState::Releasing);

    // Target disappears mid-release!
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t_rel + Duration::from_millis(25),
        readings: vec![],
        target: TargetState::Missing,
    });
    // Release finishes while target is missing -> Normal, but PendingRestoreVolume=0.8 retained!
    let actions = engine.handle_event(EngineEvent::Tick {
        now: t_rel + Duration::from_millis(50),
    });
    assert_eq!(engine.state(), DuckState::Normal);
    assert_eq!(engine.settings().pending_restore_volume, Some(0.8));
    assert!(
        persisted_settings(&actions)
            .iter()
            .any(|s| s.pending_restore_volume == Some(0.8))
    );

    // Target returns quiet at 0.21 (<= ducked 0.20 + 0.02 and < normal 0.80 - 0.005) -> restored!
    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t_rel + Duration::from_millis(100),
        readings: vec![],
        target: target_present(0.21, "s2"),
    });
    assert_eq!(volume_actions(&actions).len(), 1);
    assert_approx(volume_actions(&actions)[0], 0.8);
    assert_eq!(engine.settings().pending_restore_volume, None);
}

#[test]
fn target_returning_manually_raised_is_left_alone() {
    let t0 = Instant::now();
    let settings = AppSettings {
        target_process_name: pname("Spotify"),
        duck_factor: 0.25,
        pending_restore_volume: Some(0.8),
        pending_restore_target: Some(pname("Spotify")),
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings);

    // Target returns at 0.60 (well above ducked 0.20 + 0.02) -> user raised it, leave alone!
    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![],
        target: target_present(0.60, "s1"),
    });
    assert_eq!(volume_actions(&actions), Vec::<f32>::new());
    assert_eq!(engine.settings().pending_restore_volume, None);
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, EngineAction::Log(msg) if msg.contains("leaving alone")))
    );
}

#[test]
fn target_returning_while_trigger_active_ducks_from_retained_normal() {
    let t0 = Instant::now();
    let settings = AppSettings {
        target_process_name: pname("Spotify"),
        duck_factor: 0.25,
        attack_milliseconds: 0,
        hold_milliseconds: 50,
        release_milliseconds: 0,
        pending_restore_volume: Some(0.8),
        pending_restore_target: Some(pname("Spotify")),
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings);

    // Target returns at stuck-low 0.20 while trigger is active -> must retain 0.8 as normal!
    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(0.20, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducked);
    assert_approx(volume_actions(&actions)[0], 0.20);
    assert_eq!(engine.settings().pending_restore_volume, Some(0.8));

    // When trigger stops and hold elapses, restores to retained 0.8 (NOT 0.20!).
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(10),
        readings: vec![],
        target: target_present(0.20, "s1"),
    });
    let actions = engine.handle_event(EngineEvent::Tick {
        now: t0 + Duration::from_millis(60),
    });
    assert_eq!(engine.state(), DuckState::Normal);
    assert_approx(volume_actions(&actions)[0], 0.8);
    assert_eq!(engine.settings().pending_restore_volume, None);
}

#[test]
fn restore_for_exit_restores_when_present_and_persists_when_missing() {
    let t0 = Instant::now();
    let settings = AppSettings {
        duck_factor: 0.25,
        attack_milliseconds: 0,
        ..AppSettings::default()
    };

    // Case 1: target present on exit -> restores immediately and clears pending restore.
    let (mut engine, _) = DuckEngine::new(settings.clone());
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(0.9, "s1"),
    });
    let actions = engine.handle_event(EngineEvent::RestoreForExit {
        target: target_present(0.225, "s1"),
    });
    assert_eq!(volume_actions(&actions).len(), 1);
    assert_approx(volume_actions(&actions)[0], 0.9);
    assert_eq!(engine.settings().pending_restore_volume, None);

    // Case 2: target missing on exit -> keeps pending restore persisted for next run.
    let (mut engine, _) = DuckEngine::new(settings);
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(0.9, "s1"),
    });
    let actions = engine.handle_event(EngineEvent::RestoreForExit {
        target: TargetState::Missing,
    });
    assert_eq!(volume_actions(&actions), Vec::<f32>::new());
    assert_eq!(engine.settings().pending_restore_volume, Some(0.9));
    assert!(
        persisted_settings(&actions)
            .iter()
            .any(|s| s.pending_restore_volume == Some(0.9))
    );
}

#[test]
fn disabling_mid_duck_with_missing_target_retains_pending_restore() {
    let t0 = Instant::now();
    let settings = AppSettings {
        attack_milliseconds: 0,
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings.clone());

    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(0.85, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducked);

    let mut disabled = settings;
    disabled.enabled = false;
    engine.update_settings(disabled);
    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(10),
        readings: vec![active_reading("FL Studio", -10.0)],
        target: TargetState::Missing,
    });
    assert_eq!(engine.state(), DuckState::Disabled);
    assert_eq!(volume_actions(&actions), Vec::<f32>::new());
    assert_eq!(engine.settings().pending_restore_volume, Some(0.85));
    assert!(
        persisted_settings(&actions)
            .iter()
            .any(|s| s.pending_restore_volume == Some(0.85))
    );
}

#[test]
fn test_duck_ignores_refresh_while_active_and_skips_when_disabled() {
    let t0 = Instant::now();
    let settings = AppSettings {
        attack_milliseconds: 50,
        release_milliseconds: 50,
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings.clone());

    // Start TestDuck -> Ducking.
    let _ = engine.handle_event(EngineEvent::TestDuck {
        now: t0,
        target: target_present(0.8, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducking);

    // Refresh arriving mid-TestDuck must not interrupt or emit actions.
    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t0 + Duration::from_millis(10),
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(0.8, "s1"),
    });
    assert_eq!(actions, Vec::<EngineAction>::new());
    assert_eq!(engine.state(), DuckState::Ducking);

    // Disabled engine skips TestDuck.
    let mut disabled = settings;
    disabled.enabled = false;
    let (mut disabled_engine, _) = DuckEngine::new(disabled);
    let _ = disabled_engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![],
        target: target_present(0.8, "s1"),
    });
    assert_eq!(disabled_engine.state(), DuckState::Disabled);

    let actions = disabled_engine.handle_event(EngineEvent::TestDuck {
        now: t0 + Duration::from_millis(10),
        target: target_present(0.8, "s1"),
    });
    assert_eq!(disabled_engine.state(), DuckState::Disabled);
    assert_eq!(volume_actions(&actions), Vec::<f32>::new());
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, EngineAction::Log(msg) if msg.contains("skipped")))
    );
}

#[test]
fn target_missing_through_full_duck_and_hold_returns_to_normal_without_volume_set() {
    let t0 = Instant::now();
    let settings = AppSettings {
        hold_milliseconds: 100,
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings);

    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: TargetState::Missing,
    });
    assert_eq!(engine.state(), DuckState::Ducked);

    let t_hold = t0 + Duration::from_millis(20);
    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t_hold,
        readings: vec![],
        target: TargetState::Missing,
    });
    assert_eq!(engine.state(), DuckState::Holding);

    let actions = engine.handle_event(EngineEvent::Tick {
        now: t_hold + Duration::from_millis(100),
    });
    assert_eq!(engine.state(), DuckState::Normal);
    assert_eq!(volume_actions(&actions), Vec::<f32>::new());
}

#[test]
fn pending_restore_near_normal_within_0_005_is_left_alone() {
    let t0 = Instant::now();
    // duck_factor = 1.0 so actual (0.797) <= ducked + 0.02 (0.82) holds,
    // while actual < normal - 0.005 (0.795) is FALSE.
    let settings = AppSettings {
        target_process_name: pname("Spotify"),
        duck_factor: 1.0,
        pending_restore_volume: Some(0.8),
        pending_restore_target: Some(pname("Spotify")),
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings);

    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![],
        target: target_present(0.797, "s1"),
    });
    assert_eq!(volume_actions(&actions), Vec::<f32>::new());
    assert_eq!(engine.settings().pending_restore_volume, None);
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, EngineAction::Log(msg) if msg.contains("leaving alone")))
    );
}

#[test]
fn non_finite_and_out_of_range_target_volumes_are_sanitized() {
    let t0 = Instant::now();
    let settings = AppSettings {
        duck_factor: 0.25,
        attack_milliseconds: 0,
        ..AppSettings::default()
    };

    // NaN volume sanitizes to 1.0 (ducked to 0.25).
    let (mut engine, _) = DuckEngine::new(settings.clone());
    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(f32::NAN, "s1"),
    });
    assert_approx(volume_actions(&actions)[0], 0.25);
    assert_eq!(engine.settings().pending_restore_volume, Some(1.0));

    // Out-of-range volume (1.5) clamps to 1.0.
    let (mut engine, _) = DuckEngine::new(settings);
    let actions = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(1.5, "s1"),
    });
    assert_approx(volume_actions(&actions)[0], 0.25);
    assert_eq!(engine.settings().pending_restore_volume, Some(1.0));
}

#[test]
fn changing_target_mid_duck_still_restores_original_captured_target() {
    let t0 = Instant::now();
    let settings = AppSettings {
        target_process_name: pname("Spotify"),
        duck_factor: 0.25,
        attack_milliseconds: 0,
        ..AppSettings::default()
    };
    let (mut engine, _) = DuckEngine::new(settings.clone());

    let _ = engine.handle_event(EngineEvent::Refresh {
        now: t0,
        readings: vec![active_reading("FL Studio", -10.0)],
        target: target_present(0.8, "s1"),
    });
    assert_eq!(engine.state(), DuckState::Ducked);

    // User switches target to "VLC" while Spotify is still ducked.
    let mut switched = settings;
    switched.target_process_name = pname("VLC");
    engine.update_settings(switched);

    let actions = engine.handle_event(EngineEvent::RestoreForExit {
        target: target_present(0.2, "s1"),
    });
    assert!(
        actions.iter().any(|a| matches!(
            a,
            EngineAction::SetTargetVolume { target, volume }
                if *target == pname("Spotify") && (*volume - 0.8).abs() < 1e-4
        )),
        "expected restore to target Spotify, got {actions:?}"
    );
}
