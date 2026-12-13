//! Deterministic, OS-free ducking state machine driven by monotonic timestamps
//! and explicit input events / output actions.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::{AppSettings, ProcessName, TriggerMode};

const RAMP_TICK_INTERVAL: Duration = Duration::from_millis(25);
const TEST_HOLD_DURATION: Duration = Duration::from_millis(400);
const RECONCILE_NORMAL_EPSILON: f32 = 0.005;
const RECONCILE_DUCKED_EPSILON: f32 = 0.02;

/// Duck engine states. `Holding` waits after triggers go inactive;
/// `Ducking` and `Releasing` are the linear volume transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuckState {
    Normal,
    Ducking,
    Ducked,
    Holding,
    Releasing,
    Disabled,
}

/// One trigger app's live reading, fed to [`DuckEngine`] on each refresh.
#[derive(Debug, Clone, PartialEq)]
pub struct TriggerReading {
    pub name: ProcessName,
    pub peak_db: f64,
    pub is_active: bool,
}

/// Snapshot of the target music app's current audio session state.
#[derive(Debug, Clone, PartialEq)]
pub enum TargetState {
    /// No audio session currently exists for the target process.
    Missing,
    /// Target has one or more audio sessions.
    Present {
        /// Current volume scalar in `0.0..=1.0`.
        volume: f32,
        /// Opaque signature identifying the current set of target sessions
        /// (e.g. session IDs joined with `|`), used to detect newly launched
        /// target sessions mid-duck.
        signature: String,
    },
}

/// Input events driving [`DuckEngine`].
#[derive(Debug, Clone, PartialEq)]
pub enum EngineEvent {
    /// Session list or peak meter snapshot changed.
    Refresh {
        now: Instant,
        readings: Vec<TriggerReading>,
        target: TargetState,
    },
    /// Monotonic clock tick (driven by [`DuckEngine::next_deadline`]).
    Tick { now: Instant },
    /// User invoked "Test Duck".
    TestDuck { now: Instant, target: TargetState },
    /// Application is exiting (normal close or Windows session end).
    RestoreForExit { target: TargetState },
}

/// Side effects emitted by [`DuckEngine`] for the host to execute.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineAction {
    /// Apply `volume` (`0.0..=1.0`) to all sessions of `target`.
    SetTargetVolume { target: ProcessName, volume: f32 },
    /// Persist updated settings (`pending_restore_volume` / `pending_restore_target`).
    PersistSettings(AppSettings),
    /// Append a human-readable diagnostic log line.
    Log(String),
    /// Notify observers that engine state, reason, volume, or active triggers changed.
    StateChanged {
        state: DuckState,
        reason: String,
        current_volume: f32,
        active_triggers: Vec<ProcessName>,
    },
}

#[derive(Debug, Clone, PartialEq)]
enum VolumeCapture {
    None,
    Active { target: ProcessName, normal: f32 },
    PendingRestore { target: ProcessName, normal: f32 },
}

impl VolumeCapture {
    fn normal(&self) -> Option<f32> {
        match self {
            Self::None => None,
            Self::Active { normal, .. } | Self::PendingRestore { normal, .. } => Some(*normal),
        }
    }

    fn target(&self) -> Option<&ProcessName> {
        match self {
            Self::None => None,
            Self::Active { target, .. } | Self::PendingRestore { target, .. } => Some(target),
        }
    }

    fn pair(&self) -> Option<(&ProcessName, f32)> {
        match self {
            Self::None => None,
            Self::Active { target, normal } | Self::PendingRestore { target, normal } => {
                Some((target, *normal))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TestPhase {
    None,
    Attack,
    Hold,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct RampState {
    from: f32,
    to: f32,
    start: Instant,
    duration: Duration,
    next_tick: Instant,
}

/// Pure, deterministic ducking state machine with `v1.0.1-beta` behavioral parity.
#[derive(Debug)]
pub struct DuckEngine {
    settings: AppSettings,
    state: DuckState,
    reason: String,
    current_volume: f32,
    active_triggers: Vec<ProcessName>,

    capture: VolumeCapture,
    applied_signature: String,
    release_queued: bool,
    last_target_present: bool,

    ramp: Option<RampState>,
    hold_until: Option<Instant>,
    test_phase: TestPhase,
    level_latched: HashSet<ProcessName>,
}

impl DuckEngine {
    /// Creates a new `DuckEngine`, recovering any matching `pending_restore_volume`
    /// saved before a previous exit or clearing stale data for a different target.
    #[must_use]
    pub fn new(mut settings: AppSettings) -> (Self, Vec<EngineAction>) {
        settings.normalize();
        let mut actions = Vec::new();
        let mut capture = VolumeCapture::None;

        if let Some(pending) = settings.pending_restore_volume {
            if settings.pending_restore_target.as_ref() == Some(&settings.target_process_name) {
                capture = VolumeCapture::PendingRestore {
                    target: settings.target_process_name.clone(),
                    normal: pending,
                };
                actions.push(EngineAction::Log(format!(
                    "restore: recovered un-restored volume {pending:.2} for {} (saved before exit)",
                    settings.target_process_name
                )));
            } else {
                settings.pending_restore_volume = None;
                settings.pending_restore_target = None;
                actions.push(EngineAction::PersistSettings(settings.clone()));
            }
        }

        let engine = Self {
            settings,
            state: DuckState::Normal,
            reason: String::new(),
            current_volume: 1.0,
            active_triggers: Vec::new(),
            capture,
            applied_signature: String::new(),
            release_queued: false,
            last_target_present: false,
            ramp: None,
            hold_until: None,
            test_phase: TestPhase::None,
            level_latched: HashSet::new(),
        };
        (engine, actions)
    }

    /// Updates user-configurable settings while preserving engine-managed
    /// pending-restore capture state. Callers should follow with [`EngineEvent::Refresh`].
    pub fn update_settings(&mut self, mut settings: AppSettings) {
        settings.normalize();
        match &self.capture {
            VolumeCapture::None => {
                settings.pending_restore_volume = None;
                settings.pending_restore_target = None;
            }
            VolumeCapture::Active { target, normal }
            | VolumeCapture::PendingRestore { target, normal } => {
                settings.pending_restore_volume = Some(*normal);
                settings.pending_restore_target = Some(target.clone());
            }
        }
        self.settings = settings;
    }

    /// Processes one [`EngineEvent`] and returns all resulting [`EngineAction`]s.
    #[must_use]
    pub fn handle_event(&mut self, event: EngineEvent) -> Vec<EngineAction> {
        let mut actions = Vec::new();
        match event {
            EngineEvent::Refresh {
                now,
                readings,
                target,
            } => self.handle_refresh(now, &readings, &target, &mut actions),
            EngineEvent::Tick { now } => self.handle_tick(now, &mut actions),
            EngineEvent::TestDuck { now, target } => {
                self.handle_test_duck(now, &target, &mut actions);
            }
            EngineEvent::RestoreForExit { target } => {
                self.handle_restore_for_exit(&target, &mut actions);
            }
        }
        actions
    }

    /// Current engine state.
    pub fn state(&self) -> DuckState {
        self.state
    }

    /// Human-readable reason for the current state.
    pub fn reason(&self) -> &str {
        &self.reason
    }

    /// Last applied or captured target volume (`0.0..=1.0`).
    pub fn current_volume(&self) -> f32 {
        self.current_volume
    }

    /// Trigger process names currently causing ducking.
    pub fn active_triggers(&self) -> &[ProcessName] {
        &self.active_triggers
    }

    /// Current normalized settings snapshot.
    pub fn settings(&self) -> &AppSettings {
        &self.settings
    }

    /// Next monotonic timestamp when [`EngineEvent::Tick`] should be delivered,
    /// or `None` when the engine is idle (0% CPU).
    pub fn next_deadline(&self) -> Option<Instant> {
        match (self.ramp, self.hold_until) {
            (Some(ramp), Some(hold)) => Some(ramp.next_tick.min(hold)),
            (Some(ramp), None) => Some(ramp.next_tick),
            (None, Some(hold)) => Some(hold),
            (None, None) => None,
        }
    }

    fn handle_refresh(
        &mut self,
        now: Instant,
        readings: &[TriggerReading],
        target: &TargetState,
        actions: &mut Vec<EngineAction>,
    ) {
        self.last_target_present = matches!(target, TargetState::Present { .. });

        if self.test_phase != TestPhase::None {
            return;
        }

        if !self.settings.enabled {
            if matches!(
                self.state,
                DuckState::Ducking | DuckState::Ducked | DuckState::Holding | DuckState::Releasing
            ) {
                self.restore_now("disabled: restoring target volume", target, actions);
            }
            self.active_triggers.clear();
            if self.state != DuckState::Disabled {
                self.set_state(DuckState::Disabled, String::new(), actions);
            }
            return;
        }

        if self.state == DuckState::Disabled {
            self.set_state(DuckState::Normal, String::new(), actions);
        }

        let active_triggers = self.resolve_triggers(readings, actions);
        let should_duck = !active_triggers.is_empty();
        let reason = if should_duck {
            self.build_reason(readings, &active_triggers)
        } else {
            String::new()
        };
        // Worker readings can arrive in any order. Both lists are deduplicated.
        let triggers_changed = active_triggers.len() != self.active_triggers.len()
            || active_triggers
                .iter()
                .any(|name| !self.active_triggers.contains(name));
        self.active_triggers = active_triggers;

        let before_transition = actions.len();
        self.reconcile_pending_restore(now, target, &reason, actions);

        if should_duck {
            self.apply_should_duck(now, target, reason, actions);
        } else {
            self.apply_should_not_duck(now, actions);
        }

        // A handoff can leave the phase unchanged, with no ramp tick to notify observers.
        if triggers_changed
            && !actions[before_transition..]
                .iter()
                .any(|action| matches!(action, EngineAction::StateChanged { .. }))
        {
            self.emit_state_changed(actions);
        }
    }

    fn reconcile_pending_restore(
        &mut self,
        now: Instant,
        target: &TargetState,
        reason: &str,
        actions: &mut Vec<EngineAction>,
    ) {
        let VolumeCapture::PendingRestore {
            target: captured_target,
            normal,
        } = self.capture.clone()
        else {
            return;
        };
        if captured_target != self.settings.target_process_name {
            return;
        }
        let TargetState::Present {
            volume: raw_actual,
            signature,
        } = target
        else {
            return;
        };
        let actual = sanitize_volume(*raw_actual);

        if !self.active_triggers.is_empty() {
            self.capture = VolumeCapture::Active {
                target: captured_target,
                normal,
            };
            self.begin_duck_retained(now, reason.to_owned(), actual, signature, actions);
            return;
        }

        let ducked_level = ducked_volume(normal, self.settings.duck_factor);
        if actual < normal - RECONCILE_NORMAL_EPSILON
            && actual <= ducked_level + RECONCILE_DUCKED_EPSILON
        {
            actions.push(EngineAction::SetTargetVolume {
                target: captured_target,
                volume: normal,
            });
            self.current_volume = normal;
            self.applied_signature.clone_from(signature);
            actions.push(EngineAction::Log(format!(
                "restore: target returned at {actual:.2}, restored to {normal:.2}"
            )));
            self.capture = VolumeCapture::None;
            self.sync_persisted_capture(actions);
            self.emit_state_changed(actions);
        } else {
            actions.push(EngineAction::Log(format!(
                "restore: target returned at {actual:.2}, leaving alone"
            )));
            self.capture = VolumeCapture::None;
            self.sync_persisted_capture(actions);
        }
    }

    fn apply_should_duck(
        &mut self,
        now: Instant,
        target: &TargetState,
        reason: String,
        actions: &mut Vec<EngineAction>,
    ) {
        self.hold_until = None;
        self.release_queued = false;

        match self.state {
            DuckState::Normal => self.begin_duck(now, reason, target, actions),
            DuckState::Holding => {
                self.set_state(DuckState::Ducked, reason, actions);
                actions.push(EngineAction::Log(
                    "hold: trigger returned, staying ducked".to_owned(),
                ));
            }
            DuckState::Releasing => {
                self.ramp = None;
                let target_vol = self.capture.normal().map_or(self.current_volume, |n| {
                    ducked_volume(n, self.settings.duck_factor)
                });
                self.set_state(DuckState::Ducking, reason, actions);
                self.start_ramp(
                    now,
                    self.current_volume,
                    target_vol,
                    self.settings.attack_milliseconds,
                    actions,
                );
            }
            DuckState::Ducked if matches!(self.capture, VolumeCapture::None) => {
                if matches!(target, TargetState::Present { .. }) {
                    self.begin_duck(now, reason, target, actions);
                } else {
                    self.reason = format!("{reason} (target not found)");
                }
            }
            DuckState::Ducking | DuckState::Ducked | DuckState::Disabled => {
                self.reason = reason;
            }
        }

        // New target session(s) while ducked: assert the current ducked volume on them.
        if matches!(self.state, DuckState::Ducking | DuckState::Ducked)
            && matches!(self.capture, VolumeCapture::Active { .. })
            && let TargetState::Present { signature, .. } = target
            && *signature != self.applied_signature
        {
            actions.push(EngineAction::SetTargetVolume {
                target: self.settings.target_process_name.clone(),
                volume: self.current_volume,
            });
            self.applied_signature.clone_from(signature);
        }
    }

    fn apply_should_not_duck(&mut self, now: Instant, actions: &mut Vec<EngineAction>) {
        match self.state {
            DuckState::Ducked => {
                self.start_hold(now, actions);
            }
            DuckState::Ducking => {
                self.release_queued = true;
            }
            DuckState::Normal | DuckState::Holding | DuckState::Releasing | DuckState::Disabled => {
            }
        }
    }

    fn resolve_triggers(
        &mut self,
        readings: &[TriggerReading],
        actions: &mut Vec<EngineAction>,
    ) -> Vec<ProcessName> {
        let matching: Vec<&TriggerReading> = readings
            .iter()
            .filter(|r| {
                r.name != self.settings.target_process_name
                    && self.settings.trigger_processes.contains(&r.name)
            })
            .collect();

        if self.settings.trigger_mode == TriggerMode::Activity {
            self.level_latched.clear();
            let mut seen = HashSet::new();
            return matching
                .into_iter()
                .filter(|r| r.is_active && seen.insert(&r.name))
                .map(|r| r.name.clone())
                .collect();
        }

        let release_threshold = self.settings.release_threshold_db();
        for r in &matching {
            if !r.is_active {
                if self.level_latched.remove(&r.name) {
                    actions.push(EngineAction::Log(format!(
                        "level: {} inactive, unlatched",
                        r.name
                    )));
                }
                continue;
            }
            if self.level_latched.contains(&r.name) {
                if r.peak_db < release_threshold {
                    self.level_latched.remove(&r.name);
                    actions.push(EngineAction::Log(format!(
                        "level: {} fell to {:.0} dB (release below {release_threshold:.0} dB)",
                        r.name, r.peak_db
                    )));
                }
            } else if r.peak_db >= self.settings.threshold_db {
                self.level_latched.insert(r.name.clone());
                actions.push(EngineAction::Log(format!(
                    "level: {} at {:.0} dB (threshold {:.0} dB)",
                    r.name, r.peak_db, self.settings.threshold_db
                )));
            }
        }

        // Case-insensitive cleanup of vanished trigger apps (via ProcessName Eq/Hash).
        self.level_latched
            .retain(|latched| matching.iter().any(|r| &r.name == latched));

        let mut seen = HashSet::new();
        matching
            .into_iter()
            .filter(|r| self.level_latched.contains(&r.name) && seen.insert(&r.name))
            .map(|r| r.name.clone())
            .collect()
    }

    fn build_reason(&self, readings: &[TriggerReading], active: &[ProcessName]) -> String {
        if self.settings.trigger_mode == TriggerMode::Activity {
            let names: Vec<&str> = active.iter().map(ProcessName::as_str).collect();
            return format!("{} is ACTIVE", names.join(", "));
        }
        let mut seen = HashSet::new();
        let parts: Vec<String> = readings
            .iter()
            .filter(|r| active.contains(&r.name) && seen.insert(&r.name))
            .map(|r| {
                format!(
                    "{} ({:.0} dB ≥ {:.0} dB)",
                    r.name, r.peak_db, self.settings.threshold_db
                )
            })
            .collect();
        parts.join(", ")
    }

    fn handle_test_duck(
        &mut self,
        now: Instant,
        target: &TargetState,
        actions: &mut Vec<EngineAction>,
    ) {
        self.last_target_present = matches!(target, TargetState::Present { .. });

        if self.test_phase != TestPhase::None {
            return;
        }
        if self.state != DuckState::Normal {
            actions.push(EngineAction::Log(
                "test: skipped, duck cycle already active".to_owned(),
            ));
            return;
        }
        let TargetState::Present {
            volume: raw_actual, ..
        } = target
        else {
            actions.push(EngineAction::Log(format!(
                "test: target '{}' has no audio session",
                self.settings.target_process_name
            )));
            return;
        };
        let actual = sanitize_volume(*raw_actual);

        self.test_phase = TestPhase::Attack;
        self.capture = VolumeCapture::Active {
            target: self.settings.target_process_name.clone(),
            normal: actual,
        };
        self.current_volume = actual;
        self.applied_signature.clear();
        self.active_triggers.clear();
        self.sync_persisted_capture(actions);
        actions.push(EngineAction::Log(format!("test: ducking from {actual:.2}")));

        let target_vol = ducked_volume(actual, self.settings.duck_factor);
        self.set_state(DuckState::Ducking, "manual test".to_owned(), actions);
        self.start_ramp(
            now,
            actual,
            target_vol,
            self.settings.attack_milliseconds,
            actions,
        );
    }

    fn handle_restore_for_exit(&mut self, target: &TargetState, actions: &mut Vec<EngineAction>) {
        self.last_target_present = matches!(target, TargetState::Present { .. });
        self.ramp = None;
        self.hold_until = None;
        self.release_queued = false;
        self.test_phase = TestPhase::None;

        let Some((captured_target, normal)) = self.capture.pair().map(|(t, n)| (t.clone(), n))
        else {
            return;
        };

        if matches!(target, TargetState::Missing) {
            self.capture = VolumeCapture::PendingRestore {
                target: captured_target,
                normal,
            };
            self.sync_persisted_capture(actions);
            actions.push(EngineAction::Log(
                "exit: target missing, restore pending".to_owned(),
            ));
            return;
        }

        actions.push(EngineAction::SetTargetVolume {
            target: captured_target,
            volume: normal,
        });
        self.current_volume = normal;
        self.capture = VolumeCapture::None;
        self.applied_signature.clear();
        self.sync_persisted_capture(actions);
        actions.push(EngineAction::Log(format!(
            "exit: restored volume to {normal:.2}"
        )));
    }

    fn handle_tick(&mut self, now: Instant, actions: &mut Vec<EngineAction>) {
        if let Some(mut ramp) = self.ramp {
            let elapsed = now.saturating_duration_since(ramp.start).as_secs_f64();
            let total = ramp.duration.as_secs_f64();
            let t = if total <= 0.0 {
                1.0
            } else {
                (elapsed / total).clamp(0.0, 1.0)
            };
            let vol = f64::from(ramp.from) + (f64::from(ramp.to) - f64::from(ramp.from)) * t;
            self.current_volume = f64_to_f32(vol);
            actions.push(EngineAction::SetTargetVolume {
                target: self
                    .capture
                    .target()
                    .unwrap_or(&self.settings.target_process_name)
                    .clone(),
                volume: self.current_volume,
            });
            self.emit_state_changed(actions);

            if t >= 1.0 {
                self.ramp = None;
                self.on_ramp_finished(now, actions);
            } else {
                ramp.next_tick = (now + RAMP_TICK_INTERVAL).min(ramp.start + ramp.duration);
                self.ramp = Some(ramp);
            }
        }

        if let Some(deadline) = self.hold_until
            && now >= deadline
        {
            self.hold_until = None;
            self.on_hold_elapsed(now, actions);
        }
    }

    fn begin_duck(
        &mut self,
        now: Instant,
        reason: String,
        target: &TargetState,
        actions: &mut Vec<EngineAction>,
    ) {
        let TargetState::Present {
            volume: raw_actual,
            signature,
        } = target
        else {
            self.capture = VolumeCapture::None;
            self.set_state(
                DuckState::Ducked,
                format!("{reason} (target not found)"),
                actions,
            );
            actions.push(EngineAction::Log(
                "duck: trigger active, waiting for target session".to_owned(),
            ));
            return;
        };
        let actual = sanitize_volume(*raw_actual);

        self.capture = VolumeCapture::Active {
            target: self.settings.target_process_name.clone(),
            normal: actual,
        };
        self.current_volume = actual;
        self.applied_signature.clone_from(signature);
        self.sync_persisted_capture(actions);

        let target_vol = ducked_volume(actual, self.settings.duck_factor);
        actions.push(EngineAction::Log(format!(
            "duck: {} volume {actual:.2} to {target_vol:.2}",
            self.settings.target_process_name
        )));
        self.set_state(DuckState::Ducking, reason, actions);
        self.start_ramp(
            now,
            actual,
            target_vol,
            self.settings.attack_milliseconds,
            actions,
        );
    }

    fn begin_duck_retained(
        &mut self,
        now: Instant,
        reason: String,
        actual: f32,
        signature: &str,
        actions: &mut Vec<EngineAction>,
    ) {
        let normal = self.capture.normal().unwrap_or(actual);
        self.current_volume = actual;
        signature.clone_into(&mut self.applied_signature);
        actions.push(EngineAction::Log(format!(
            "duck: {} returned quiet, ducking from retained {normal:.2}",
            self.settings.target_process_name
        )));
        self.sync_persisted_capture(actions);
        let target_vol = ducked_volume(normal, self.settings.duck_factor);
        self.set_state(DuckState::Ducking, reason, actions);
        self.start_ramp(
            now,
            actual,
            target_vol,
            self.settings.attack_milliseconds,
            actions,
        );
    }

    fn start_ramp(
        &mut self,
        now: Instant,
        from: f32,
        to: f32,
        duration_ms: u32,
        actions: &mut Vec<EngineAction>,
    ) {
        if duration_ms == 0 {
            self.ramp = None;
            self.current_volume = to;
            actions.push(EngineAction::SetTargetVolume {
                target: self
                    .capture
                    .target()
                    .unwrap_or(&self.settings.target_process_name)
                    .clone(),
                volume: to,
            });
            self.on_ramp_finished(now, actions);
        } else {
            let duration = Duration::from_millis(u64::from(duration_ms));
            self.current_volume = from;
            self.ramp = Some(RampState {
                from,
                to,
                start: now,
                duration,
                next_tick: (now + RAMP_TICK_INTERVAL).min(now + duration),
            });
        }
    }

    fn on_ramp_finished(&mut self, now: Instant, actions: &mut Vec<EngineAction>) {
        match self.state {
            DuckState::Ducking => {
                self.state = DuckState::Ducked;
                self.emit_state_changed(actions);
                if self.test_phase == TestPhase::Attack {
                    self.test_phase = TestPhase::Hold;
                    self.hold_until = Some(now + TEST_HOLD_DURATION);
                } else if self.release_queued {
                    self.release_queued = false;
                    self.start_hold(now, actions);
                }
            }
            DuckState::Releasing => {
                if let (false, Some((captured_target, normal))) = (
                    self.last_target_present,
                    self.capture.pair().map(|(t, n)| (t.clone(), n)),
                ) {
                    self.capture = VolumeCapture::PendingRestore {
                        target: captured_target,
                        normal,
                    };
                    self.sync_persisted_capture(actions);
                    actions.push(EngineAction::Log(format!(
                        "restore: target missing, will restore {normal:.2} when it returns"
                    )));
                } else {
                    self.capture = VolumeCapture::None;
                    self.applied_signature.clear();
                    self.sync_persisted_capture(actions);
                }
                self.set_state(DuckState::Normal, String::new(), actions);
                if self.test_phase == TestPhase::Release {
                    self.test_phase = TestPhase::None;
                    actions.push(EngineAction::Log("test: restored".to_owned()));
                } else {
                    actions.push(EngineAction::Log("release: restored".to_owned()));
                }
            }
            DuckState::Normal | DuckState::Ducked | DuckState::Holding | DuckState::Disabled => {}
        }
    }

    fn start_hold(&mut self, now: Instant, actions: &mut Vec<EngineAction>) {
        let hold_reason = match self.settings.trigger_mode {
            TriggerMode::Level => "all triggers below threshold (holding)",
            TriggerMode::Activity => "all triggers inactive (holding)",
        };
        self.set_state(DuckState::Holding, hold_reason.to_owned(), actions);
        let hold_ms = u64::from(self.settings.hold_milliseconds).max(1);
        self.hold_until = Some(now + Duration::from_millis(hold_ms));
        actions.push(EngineAction::Log(format!(
            "hold: waiting {} ms",
            self.settings.hold_milliseconds
        )));
    }

    fn on_hold_elapsed(&mut self, now: Instant, actions: &mut Vec<EngineAction>) {
        if self.test_phase == TestPhase::Hold {
            self.test_phase = TestPhase::Release;
            let normal = self.capture.normal().unwrap_or(self.current_volume);
            actions.push(EngineAction::Log("test: restoring".to_owned()));
            self.set_state(DuckState::Releasing, "manual test".to_owned(), actions);
            self.start_ramp(
                now,
                self.current_volume,
                normal,
                self.settings.release_milliseconds,
                actions,
            );
            return;
        }

        let Some(normal) = self.capture.normal() else {
            self.set_state(DuckState::Normal, String::new(), actions);
            return;
        };

        actions.push(EngineAction::Log(format!(
            "release: restoring volume {:.2} to {normal:.2}",
            self.current_volume
        )));
        self.set_state(DuckState::Releasing, "restoring volume".to_owned(), actions);
        self.start_ramp(
            now,
            self.current_volume,
            normal,
            self.settings.release_milliseconds,
            actions,
        );
    }

    fn restore_now(&mut self, why: &str, target: &TargetState, actions: &mut Vec<EngineAction>) {
        self.ramp = None;
        self.hold_until = None;
        self.release_queued = false;
        self.test_phase = TestPhase::None;

        if let Some((captured_target, normal)) = self.capture.pair().map(|(t, n)| (t.clone(), n)) {
            if matches!(target, TargetState::Missing) {
                self.capture = VolumeCapture::PendingRestore {
                    target: captured_target,
                    normal,
                };
                self.sync_persisted_capture(actions);
                actions.push(EngineAction::Log(
                    "disabled: target missing, restore pending".to_owned(),
                ));
            } else {
                actions.push(EngineAction::SetTargetVolume {
                    target: captured_target,
                    volume: normal,
                });
                self.current_volume = normal;
                self.capture = VolumeCapture::None;
                self.applied_signature.clear();
                self.sync_persisted_capture(actions);
                actions.push(EngineAction::Log(why.to_owned()));
            }
        }
    }

    fn sync_persisted_capture(&mut self, actions: &mut Vec<EngineAction>) {
        match &self.capture {
            VolumeCapture::Active { target, normal }
            | VolumeCapture::PendingRestore { target, normal } => {
                self.settings.pending_restore_volume = Some(*normal);
                self.settings.pending_restore_target = Some(target.clone());
            }
            VolumeCapture::None => {
                self.settings.pending_restore_volume = None;
                self.settings.pending_restore_target = None;
            }
        }
        actions.push(EngineAction::PersistSettings(self.settings.clone()));
    }

    fn set_state(&mut self, state: DuckState, reason: String, actions: &mut Vec<EngineAction>) {
        self.state = state;
        self.reason = reason;
        self.emit_state_changed(actions);
    }

    fn emit_state_changed(&self, actions: &mut Vec<EngineAction>) {
        actions.push(EngineAction::StateChanged {
            state: self.state,
            reason: self.reason.clone(),
            current_volume: self.current_volume,
            active_triggers: self.active_triggers.clone(),
        });
    }
}

fn sanitize_volume(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

fn ducked_volume(normal: f32, duck_factor: f64) -> f32 {
    f64_to_f32(f64::from(normal) * duck_factor)
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "volume scalar in 0.0..=1.0 fits cleanly in f32"
)]
fn f64_to_f32(value: f64) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0) as f32
    } else {
        1.0
    }
}
