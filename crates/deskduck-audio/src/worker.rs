//! Dedicated MTA COM worker thread owning WASAPI state and driving [`DuckEngine`].

use std::collections::HashMap;
use std::path::PathBuf;
use std::ptr;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
use deskduck_core::{
    AppSettings, DuckEngine, DuckState, EngineAction, EngineEvent, ProcessName, TargetState,
    TriggerMode, TriggerReading,
};
use windows::Win32::Foundation::S_OK;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    IAudioSessionControl2, IAudioSessionEvents, IAudioSessionManager2, IAudioSessionNotification,
    IMMDevice, IMMDeviceEnumerator, IMMNotificationClient, ISimpleAudioVolume, MMDeviceEnumerator,
    eMultimedia, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::core::{Interface, PWSTR};

use crate::com::{
    ComGuard, DeviceNotificationClient, InternalEvent, SessionEventsHandler,
    SessionNotificationHandler, is_device_invalidated, map_session_state,
    read_device_friendly_name,
};
use crate::process::{SessionOrigin, resolve_process_metadata};
use crate::{
    AudioCommand, AudioEvent, AudioSessionSnapshot, MeterDemand, SILENCE_FLOOR_DB, SessionState,
    TargetSessionVolume, TargetVolume, peak_to_db,
};

const DEVICE_SWITCH_DEBOUNCE: Duration = Duration::from_millis(75);
const METER_POLL_INTERVAL: Duration = Duration::from_millis(100);
const NO_DEVICE_NAME: &str = "(none)";

enum VolumeBaseline {
    Uncaptured,
    Captured(Option<f32>),
}

struct TrackedSession {
    session_id: String,
    pid: u32,
    is_system_sounds: bool,
    process_name: ProcessName,
    display_name: String,
    exe_path: Option<PathBuf>,
    state: SessionState,
    peak_db: Option<f64>,
    control: IAudioSessionControl2,
    events: IAudioSessionEvents,
    volume: ISimpleAudioVolume,
    volume_baseline: VolumeBaseline,
    meter: Option<IAudioMeterInformation>,
}

impl TrackedSession {
    fn read_peak(&self) -> windows::core::Result<Option<f64>> {
        let Some(meter) = &self.meter else {
            return Ok(None);
        };
        // SAFETY: the worker owns this cached meter on its MTA thread.
        let peak = unsafe { meter.GetPeakValue() }?;
        Ok((peak.is_finite() && peak >= 0.0).then(|| peak_to_db(peak)))
    }

    fn read_volume(&self) -> windows::core::Result<f32> {
        // SAFETY: the worker owns this cached ISimpleAudioVolume on its MTA thread.
        unsafe { self.volume.GetMasterVolume() }
    }

    fn snapshot(&self) -> AudioSessionSnapshot {
        AudioSessionSnapshot {
            session_id: self.session_id.clone(),
            pid: self.pid,
            process_name: self.process_name.clone(),
            display_name: self.display_name.clone(),
            exe_path: self.exe_path.clone(),
            state: self.state,
            peak_db: self.peak_db,
            is_system_sounds: self.is_system_sounds,
        }
    }

    fn unregister_events(&self) {
        // SAFETY: `self.control` and `self.events` are valid COM objects owned by the MTA worker.
        let _ = unsafe {
            self.control
                .UnregisterAudioSessionNotification(&self.events)
        };
    }
}

/// Entry point for the dedicated MTA COM audio worker thread.
pub(crate) fn run_worker(
    initial_settings: AppSettings,
    internal_tx: Sender<InternalEvent>,
    internal_rx: Receiver<InternalEvent>,
    event_tx: Sender<AudioEvent>,
    ready_tx: &Sender<Result<(), windows::core::Error>>,
) {
    let com_guard = match ComGuard::new_mta() {
        Ok(guard) => {
            let _ = ready_tx.send(Ok(()));
            guard
        }
        Err(err) => {
            let _ = ready_tx.send(Err(err));
            return;
        }
    };

    let (engine, init_actions) = DuckEngine::new(initial_settings);
    let mut worker = AudioWorker {
        enumerator: None,
        device_client: None,
        device: None,
        device_name: NO_DEVICE_NAME.to_owned(),
        manager: None,
        session_notif: None,
        sessions: HashMap::new(),
        engine,
        last_volume: None,
        meter_demand: MeterDemand::Idle,
        last_emitted_meters: HashMap::new(),
        meter_deadline: None,
        device_switch_deadline: None,
        internal_tx,
        internal_rx,
        event_tx,
    };

    worker.execute_actions(init_actions);
    worker.init_enumerator();
    worker.init_default_endpoint();
    worker.emit_sessions_changed();
    worker.refresh_engine(Instant::now());

    worker.event_loop();
    worker.teardown_all();

    // Ensure all COM interfaces are dropped before `CoUninitialize`.
    drop(worker);
    drop(com_guard);
}

struct AudioWorker {
    enumerator: Option<IMMDeviceEnumerator>,
    device_client: Option<IMMNotificationClient>,
    device: Option<IMMDevice>,
    device_name: String,
    manager: Option<IAudioSessionManager2>,
    session_notif: Option<IAudioSessionNotification>,
    sessions: HashMap<String, TrackedSession>,
    engine: DuckEngine,
    last_volume: Option<(ProcessName, TargetVolume, Vec<TargetSessionVolume>)>,
    meter_demand: MeterDemand,
    last_emitted_meters: HashMap<String, Option<i16>>,
    meter_deadline: Option<Instant>,
    device_switch_deadline: Option<Instant>,
    internal_tx: Sender<InternalEvent>,
    internal_rx: Receiver<InternalEvent>,
    event_tx: Sender<AudioEvent>,
}

impl AudioWorker {
    fn event_loop(&mut self) {
        loop {
            self.sync_meter_deadline();

            let next_deadline = earliest_deadline(
                self.engine.next_deadline(),
                self.meter_deadline,
                self.device_switch_deadline,
            );

            let should_stop = match next_deadline {
                None => match self.internal_rx.recv() {
                    Ok(ev) => self.handle_event(ev),
                    Err(_) => true,
                },
                Some(deadline) => match self.internal_rx.recv_deadline(deadline) {
                    Ok(ev) => self.handle_event(ev),
                    Err(RecvTimeoutError::Timeout) => false,
                    Err(RecvTimeoutError::Disconnected) => true,
                },
            };

            if should_stop {
                break;
            }

            // Drain any immediately queued events before servicing timers.
            let mut stop_after_drain = false;
            while let Ok(ev) = self.internal_rx.try_recv() {
                if self.handle_event(ev) {
                    stop_after_drain = true;
                    break;
                }
            }
            if stop_after_drain {
                break;
            }

            self.sync_meter_deadline();
            self.service_deadlines(Instant::now());
        }
    }

    /// Returns `true` when the worker should exit.
    fn handle_event(&mut self, event: InternalEvent) -> bool {
        let now = Instant::now();
        match event {
            InternalEvent::Command(AudioCommand::Shutdown) => {
                let target = self.build_target_state();
                let actions = self
                    .engine
                    .handle_event(EngineEvent::RestoreForExit { target });
                self.execute_actions(actions);
                return true;
            }
            InternalEvent::Command(AudioCommand::UpdateSettings(settings)) => {
                self.engine.update_settings(settings);
                self.refresh_engine(now);
            }
            InternalEvent::Command(AudioCommand::TestDuck) => {
                let target = self.build_target_state();
                let actions = self
                    .engine
                    .handle_event(EngineEvent::TestDuck { now, target });
                self.execute_actions(actions);
            }
            InternalEvent::Command(AudioCommand::SetMeterDemand(demand)) => {
                let was_active = self.meter_demand == MeterDemand::Active;
                self.meter_demand = demand;
                if demand == MeterDemand::Active && !was_active {
                    self.last_emitted_meters.clear();
                    self.poll_meters(now);
                    self.meter_deadline = Some(now + METER_POLL_INTERVAL);
                }
            }
            InternalEvent::DefaultDeviceChanged => {
                self.device_switch_deadline = Some(now + DEVICE_SWITCH_DEBOUNCE);
                self.report_volume(TargetVolume::Checking, Vec::new());
            }
            InternalEvent::SessionVolumeChanged { session_id } => {
                if self
                    .sessions
                    .get(&session_id)
                    .is_some_and(|s| s.process_name == self.engine.settings().target_process_name)
                {
                    self.observe_target_volume();
                }
            }
            InternalEvent::SessionCreated => {
                let before = self.sessions.len();
                self.adopt_new_sessions();
                if self.sessions.len() != before {
                    self.emit_log(format!(
                        "audio: session added ({} tracked)",
                        self.sessions.len()
                    ));
                }
                self.emit_sessions_changed();
                self.refresh_engine(now);
            }
            InternalEvent::SessionStateChanged { session_id, state } => {
                if state == SessionState::Expired {
                    self.evict_session(&session_id);
                } else if let Some(session) = self.sessions.get_mut(&session_id) {
                    session.state = state;
                }
                self.emit_sessions_changed();
                self.refresh_engine(now);
            }
            InternalEvent::SessionDisconnected { session_id } => {
                self.evict_session(&session_id);
                self.emit_sessions_changed();
                self.refresh_engine(now);
            }
        }
        false
    }

    fn service_deadlines(&mut self, now: Instant) {
        if let Some(deadline) = self.device_switch_deadline
            && now >= deadline
        {
            self.device_switch_deadline = None;
            self.handle_device_switch(now);
        }

        if let Some(deadline) = self.engine.next_deadline()
            && now >= deadline
        {
            let actions = self.engine.handle_event(EngineEvent::Tick { now });
            self.execute_actions(actions);
        }

        if let Some(deadline) = self.meter_deadline
            && now >= deadline
        {
            self.meter_deadline = Some(now + METER_POLL_INTERVAL);
            self.poll_meters(now);
        }
    }

    fn sync_meter_deadline(&mut self) {
        let should_poll = self.engine.settings().trigger_mode == TriggerMode::Level
            || self.meter_demand == MeterDemand::Active;
        if should_poll {
            if self.meter_deadline.is_none() {
                self.meter_deadline = Some(Instant::now() + METER_POLL_INTERVAL);
            }
        } else {
            self.meter_deadline = None;
        }
    }

    fn init_enumerator(&mut self) {
        // SAFETY: COM MTA is initialized on this thread; `MMDeviceEnumerator` is a standard Windows CLSID.
        let result: windows::core::Result<IMMDeviceEnumerator> =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) };
        let enumerator = match result {
            Ok(enumerator) => enumerator,
            Err(err) => {
                self.emit_log(format!("audio: failed to create MMDeviceEnumerator: {err}"));
                return;
            }
        };

        let client: IMMNotificationClient =
            DeviceNotificationClient::new(self.internal_tx.clone()).into();
        // SAFETY: `enumerator` and `client` are valid COM interfaces on this MTA thread.
        if let Err(err) = unsafe { enumerator.RegisterEndpointNotificationCallback(&client) } {
            self.emit_log(format!(
                "audio: failed to register endpoint notification callback: {err}"
            ));
        } else {
            self.device_client = Some(client);
        }

        self.enumerator = Some(enumerator);
    }

    fn init_default_endpoint(&mut self) {
        let Some(enumerator) = self.enumerator.as_ref() else {
            return;
        };

        // SAFETY: `enumerator` is a valid `IMMDeviceEnumerator` owned by this MTA thread.
        let device = match unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) } {
            Ok(device) => device,
            Err(err) => {
                NO_DEVICE_NAME.clone_into(&mut self.device_name);
                self.emit_log(format!("audio: no default render device found: {err}"));
                return;
            }
        };

        let friendly_name = read_device_friendly_name(&device);
        // SAFETY: `device` is a valid `IMMDevice`; activating `IAudioSessionManager2` is standard WASAPI.
        let manager: IAudioSessionManager2 = match unsafe { device.Activate(CLSCTX_ALL, None) } {
            Ok(manager) => manager,
            Err(err) => {
                NO_DEVICE_NAME.clone_into(&mut self.device_name);
                self.emit_log(format!(
                    "audio: failed to activate IAudioSessionManager2 on {friendly_name}: {err}"
                ));
                return;
            }
        };

        let notif: IAudioSessionNotification =
            SessionNotificationHandler::new(self.internal_tx.clone()).into();
        // SAFETY: `manager` and `notif` are valid COM interfaces on this MTA thread.
        if let Err(err) = unsafe { manager.RegisterSessionNotification(&notif) } {
            self.emit_log(format!(
                "audio: failed to register session notification on {friendly_name}: {err}"
            ));
        } else {
            self.session_notif = Some(notif);
        }

        self.device = Some(device);
        friendly_name.clone_into(&mut self.device_name);
        self.manager = Some(manager);

        self.adopt_new_sessions();
        self.emit_log(format!(
            "audio: monitoring \"{friendly_name}\" ({} sessions)",
            self.sessions.len()
        ));
    }

    fn handle_device_switch(&mut self, now: Instant) {
        // Best-effort non-blocking restore on the old endpoint if still reachable,
        // while keeping `DuckEngine`'s logical duck state intact for the new device.
        if let (Some(target), Some(normal)) = (
            self.engine.settings().pending_restore_target.clone(),
            self.engine.settings().pending_restore_volume,
        ) {
            self.best_effort_restore_on_old_endpoint(&target, normal);
        }

        self.emit_log("audio: default render device changed, switching endpoint".to_owned());
        self.teardown_endpoint();
        self.init_default_endpoint();
        self.finalize_new_endpoint(now);
    }

    fn best_effort_restore_on_old_endpoint(&self, target: &ProcessName, normal_volume: f32) {
        let clamped = normal_volume.clamp(0.0, 1.0);
        for session in self.sessions.values() {
            if session.state != SessionState::Expired && &session.process_name == target {
                // SAFETY: `session.volume` is a valid cached `ISimpleAudioVolume`.
                let _ = unsafe { session.volume.SetMasterVolume(clamped, ptr::null()) };
            }
        }
    }

    fn reinitialize_endpoint(&mut self, now: Instant) {
        self.emit_log("audio: endpoint invalidated, reinitializing WASAPI".to_owned());
        self.teardown_endpoint();
        self.init_default_endpoint();
        self.finalize_new_endpoint(now);
    }

    fn finalize_new_endpoint(&mut self, now: Instant) {
        if self.engine.settings().trigger_mode == TriggerMode::Level {
            self.sample_session_peaks();
        }
        self.emit_sessions_changed();

        if matches!(
            self.engine.state(),
            DuckState::Ducking | DuckState::Ducked | DuckState::Holding | DuckState::Releasing
        ) && let Some(target) = self.engine.settings().pending_restore_target.clone()
        {
            self.apply_target_volume(&target, self.engine.current_volume());
        }

        self.refresh_engine(now);
    }

    fn sample_session_peaks(&mut self) {
        for session in self.sessions.values_mut() {
            if session.state == SessionState::Expired {
                continue;
            }
            session.peak_db = session.read_peak().ok().flatten();
        }
    }

    fn adopt_new_sessions(&mut self) {
        let Some(manager) = self.manager.as_ref() else {
            return;
        };

        // SAFETY: `manager` is a valid `IAudioSessionManager2` owned by this MTA thread.
        let enumerator = match unsafe { manager.GetSessionEnumerator() } {
            Ok(enumerator) => enumerator,
            Err(err) => {
                if is_device_invalidated(&err) {
                    self.device_switch_deadline = Some(Instant::now());
                }
                return;
            }
        };

        // SAFETY: `enumerator` is a valid `IAudioSessionEnumerator`.
        let Ok(count) = (unsafe { enumerator.GetCount() }) else {
            return;
        };

        for idx in 0..count {
            // SAFETY: `idx` is within `0..count` returned by `GetCount`.
            let Ok(control) = (unsafe { enumerator.GetSession(idx) }) else {
                continue;
            };
            let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Some(tracked) = self.try_track_session(control2) else {
                continue;
            };
            self.sessions.insert(tracked.session_id.clone(), tracked);
        }
    }

    fn try_track_session(&self, control: IAudioSessionControl2) -> Option<TrackedSession> {
        // SAFETY: `control` is a valid `IAudioSessionControl2`.
        let raw_id = unsafe { control.GetSessionInstanceIdentifier() }.ok()?;
        // SAFETY: `raw_id` was allocated by `GetSessionInstanceIdentifier` via `CoTaskMemAlloc`.
        let session_id = unsafe { take_pwstr_string(raw_id) };
        if session_id.is_empty() || self.sessions.contains_key(&session_id) {
            return None;
        }

        // SAFETY: `control` is a valid `IAudioSessionControl2`.
        let raw_state = unsafe { control.GetState() }.ok()?;
        let state = map_session_state(raw_state);
        if state == SessionState::Expired {
            return None;
        }

        // SAFETY: `control` is a valid `IAudioSessionControl2`.
        let pid = unsafe { control.GetProcessId() }.unwrap_or(0);
        // SAFETY: `control` is a valid `IAudioSessionControl2`.
        let is_system_sounds = unsafe { control.IsSystemSoundsSession() } == S_OK || pid == 0;

        let origin = if is_system_sounds {
            SessionOrigin::SystemSounds
        } else {
            SessionOrigin::Process(pid)
        };
        let meta = resolve_process_metadata(origin);

        // SAFETY: `control` is a valid `IAudioSessionControl2`.
        let raw_display = unsafe { control.GetDisplayName() }
            .ok()
            .map(|pwstr| {
                // SAFETY: `pwstr` was allocated by `GetDisplayName` via `CoTaskMemAlloc`.
                unsafe { take_pwstr_string(pwstr) }
            })
            .unwrap_or_default();
        let display_name = if raw_display.trim().is_empty() || raw_display.starts_with('@') {
            meta.process_name.as_str().to_owned()
        } else {
            raw_display
        };

        let volume = control.cast::<ISimpleAudioVolume>().ok()?;
        let meter = control.cast::<IAudioMeterInformation>().ok();

        let events: IAudioSessionEvents =
            SessionEventsHandler::new(session_id.clone(), self.internal_tx.clone()).into();
        // SAFETY: `control` and `events` are valid COM interfaces on this MTA thread.
        if unsafe { control.RegisterAudioSessionNotification(&events) }.is_err() {
            return None;
        }

        Some(TrackedSession {
            session_id,
            pid,
            is_system_sounds,
            process_name: meta.process_name,
            display_name,
            exe_path: meta.exe_path,
            state,
            peak_db: None,
            control,
            events,
            volume,
            volume_baseline: VolumeBaseline::Uncaptured,
            meter,
        })
    }

    fn evict_session(&mut self, session_id: &str) {
        if let Some(session) = self.sessions.remove(session_id) {
            session.unregister_events();
        }
    }

    fn poll_meters(&mut self, now: Instant) {
        let mut invalidated = false;

        for session in self.sessions.values_mut() {
            if session.state == SessionState::Expired {
                continue;
            }
            session.peak_db = match session.read_peak() {
                Ok(db) => db,
                Err(err) if is_device_invalidated(&err) => {
                    invalidated = true;
                    break;
                }
                // A failed meter read doesn't mean the audio session ended.
                Err(_) => None,
            };
        }

        if invalidated {
            self.reinitialize_endpoint(now);
            return;
        }

        if self.meter_demand == MeterDemand::Active
            && meter_snapshot_changed(
                &self.last_emitted_meters,
                self.sessions
                    .iter()
                    .filter(|(_, s)| s.state != SessionState::Expired)
                    .map(|(id, s)| (id.as_str(), s.peak_db)),
            )
        {
            self.last_emitted_meters.clear();
            let mut levels = Vec::with_capacity(self.sessions.len());
            for (id, session) in &self.sessions {
                if session.state == SessionState::Expired {
                    continue;
                }
                self.last_emitted_meters
                    .insert(id.clone(), quantize_meter_db(session.peak_db));
                levels.push((id.clone(), session.peak_db));
            }
            let _ = self.event_tx.send(AudioEvent::MetersUpdated { levels });
        }

        if self.engine.settings().trigger_mode == TriggerMode::Level {
            self.refresh_engine(now);
        }
    }

    fn refresh_engine(&mut self, now: Instant) {
        let readings = self.build_trigger_readings();
        let target = self.build_target_state();
        let actions = self.engine.handle_event(EngineEvent::Refresh {
            now,
            readings,
            target,
        });
        self.execute_actions(actions);
    }

    fn build_trigger_readings(&self) -> Vec<TriggerReading> {
        let inputs: Vec<SessionReadingInput<'_>> = self
            .sessions
            .values()
            .filter(|s| s.state != SessionState::Expired)
            .map(|s| SessionReadingInput {
                process_name: &s.process_name,
                state: s.state,
                peak_db: s.peak_db,
            })
            .collect();
        let settings = self.engine.settings();
        build_trigger_readings(
            &inputs,
            &settings.target_process_name,
            settings.trigger_mode,
        )
    }

    fn build_target_state(&mut self) -> TargetState {
        let target_name = self.engine.settings().target_process_name.clone();
        let matching_ids: Vec<String> = self
            .sessions
            .values()
            .filter(|s| s.state != SessionState::Expired && s.process_name == target_name)
            .map(|s| s.session_id.clone())
            .collect();

        if matching_ids.is_empty() {
            self.report_volume(TargetVolume::NoSession, Vec::new());
            return TargetState::Missing;
        }

        let mut volume = None;
        let mut dead_ids = Vec::new();
        let mut invalidated = false;
        let mut live_ids = Vec::with_capacity(matching_ids.len());

        for id in matching_ids {
            if let Some(session) = self.sessions.get(&id) {
                if volume.is_none() {
                    match session.read_volume() {
                        Ok(vol) => {
                            volume = Some(vol);
                            live_ids.push(id);
                        }
                        Err(err) if is_device_invalidated(&err) => {
                            invalidated = true;
                            break;
                        }
                        Err(_) => {
                            dead_ids.push(id);
                        }
                    }
                } else {
                    live_ids.push(id);
                }
            }
        }

        if invalidated {
            self.device_switch_deadline = Some(Instant::now());
            self.report_volume(TargetVolume::Checking, Vec::new());
            return TargetState::Missing;
        }

        if !dead_ids.is_empty() {
            for id in dead_ids {
                self.evict_session(&id);
            }
            self.emit_sessions_changed();
        }

        let Some(vol) = volume else {
            self.report_volume(TargetVolume::Unavailable, Vec::new());
            return TargetState::Missing;
        };

        self.observe_target_volume();
        let signature = build_target_signature(&mut live_ids);
        TargetState::Present {
            volume: vol.clamp(0.0, 1.0),
            signature,
        }
    }

    fn execute_actions(&mut self, actions: Vec<EngineAction>) {
        for action in actions {
            match action {
                EngineAction::SetTargetVolume { target, volume } => {
                    self.apply_target_volume(&target, volume);
                }
                EngineAction::PersistSettings(settings) => {
                    let _ = self.event_tx.send(AudioEvent::PersistSettings(settings));
                }
                EngineAction::Log(msg) => {
                    self.emit_log(msg);
                }
                EngineAction::StateChanged {
                    state,
                    reason,
                    current_volume,
                    active_triggers,
                } => {
                    let _ = self.event_tx.send(AudioEvent::StateChanged {
                        state,
                        reason,
                        current_volume,
                        active_triggers,
                    });
                }
            }
        }
        if matches!(self.engine.state(), DuckState::Normal | DuckState::Disabled) {
            for session in self.sessions.values_mut() {
                session.volume_baseline = VolumeBaseline::Uncaptured;
            }
        }
    }

    fn apply_target_volume(&mut self, target: &ProcessName, volume: f32) {
        let clamped = volume.clamp(0.0, 1.0);
        let mut dead_ids = Vec::new();
        let mut invalidated = false;

        for (id, session) in &mut self.sessions {
            if session.state == SessionState::Expired || &session.process_name != target {
                continue;
            }
            if matches!(session.volume_baseline, VolumeBaseline::Uncaptured) {
                session.volume_baseline = VolumeBaseline::Captured(
                    session
                        .read_volume()
                        .ok()
                        .filter(|value| (0.0..=1.0).contains(value)),
                );
            }
            // SAFETY: the worker owns this cached volume interface.
            if let Err(err) = unsafe { session.volume.SetMasterVolume(clamped, ptr::null()) } {
                if is_device_invalidated(&err) {
                    invalidated = true;
                    break;
                }
                dead_ids.push(id.clone());
            }
        }

        if invalidated {
            self.device_switch_deadline = Some(Instant::now() + DEVICE_SWITCH_DEBOUNCE);
            self.report_volume(TargetVolume::Checking, Vec::new());
            return;
        }

        if !dead_ids.is_empty() {
            for id in dead_ids {
                self.evict_session(&id);
            }
            self.emit_sessions_changed();
        }
        self.observe_target_volume();
    }

    // Keep display reads separate from engine refreshes. In particular, a volume
    // notification must never start a new duck cycle or trigger another write.
    fn observe_target_volume(&mut self) {
        let target = &self.engine.settings().target_process_name;
        let mut sessions: Vec<_> = self
            .sessions
            .values()
            .filter(|s| s.state != SessionState::Expired && &s.process_name == target)
            .map(|s| {
                let volume = s
                    .read_volume()
                    .ok()
                    .filter(|value| (0.0..=1.0).contains(value));
                let lowered_from = match s.volume_baseline {
                    VolumeBaseline::Captured(baseline) => lowered_from(volume, baseline),
                    VolumeBaseline::Uncaptured => None,
                };
                TargetSessionVolume {
                    session_id: s.session_id.clone(),
                    volume,
                    lowered_from,
                }
            })
            .collect();
        sessions.sort_unstable_by(|a, b| a.session_id.cmp(&b.session_id));
        self.report_volume(summarize_volumes(&sessions), sessions);
    }

    fn report_volume(&mut self, volume: TargetVolume, mut sessions: Vec<TargetSessionVolume>) {
        let volume = if self.device_switch_deadline.is_some() {
            TargetVolume::Checking
        } else if self.manager.is_none() {
            TargetVolume::Unavailable
        } else {
            volume
        };
        if matches!(volume, TargetVolume::Checking) || self.manager.is_none() {
            sessions.clear();
        }
        let target = &self.engine.settings().target_process_name;
        let report = (target.clone(), volume, sessions);
        if self.last_volume.as_ref() == Some(&report) {
            return;
        }
        let _ = self.event_tx.send(AudioEvent::TargetVolumeChanged {
            target: report.0.clone(),
            volume,
            sessions: report.2.clone(),
        });
        self.last_volume = Some(report);
    }

    fn emit_sessions_changed(&mut self) {
        self.last_emitted_meters.clear();
        let mut snapshots: Vec<AudioSessionSnapshot> = self
            .sessions
            .values()
            .map(TrackedSession::snapshot)
            .collect();
        snapshots.sort_by_cached_key(|s| {
            (
                s.process_name.as_str().to_lowercase(),
                s.pid,
                s.session_id.clone(),
            )
        });
        let _ = self.event_tx.send(AudioEvent::SessionsChanged {
            device_name: self.device_name.clone(),
            sessions: snapshots,
        });
    }

    fn emit_log(&self, message: String) {
        let _ = self.event_tx.send(AudioEvent::Log(message));
    }

    fn teardown_endpoint(&mut self) {
        for session in self.sessions.values() {
            session.unregister_events();
        }
        self.sessions.clear();

        if let (Some(manager), Some(notif)) = (self.manager.as_ref(), self.session_notif.as_ref()) {
            // SAFETY: `manager` and `notif` are valid COM interfaces registered on this MTA thread.
            let _ = unsafe { manager.UnregisterSessionNotification(notif) };
        }
        self.session_notif = None;
        self.manager = None;
        self.device = None;
        NO_DEVICE_NAME.clone_into(&mut self.device_name);
    }

    fn teardown_all(&mut self) {
        self.teardown_endpoint();
        if let (Some(enumerator), Some(client)) =
            (self.enumerator.as_ref(), self.device_client.as_ref())
        {
            // SAFETY: `enumerator` and `client` are valid COM interfaces registered on this MTA thread.
            let _ = unsafe { enumerator.UnregisterEndpointNotificationCallback(client) };
        }
        self.device_client = None;
        self.enumerator = None;
    }
}

/// Converts a COM-allocated `PWSTR` to a Rust `String` and frees it via `CoTaskMemFree`.
///
/// # Safety
///
/// `pwstr` must be either null or a valid, NUL-terminated UTF-16 string allocated via
/// `CoTaskMemAlloc` that has not been freed elsewhere.
unsafe fn take_pwstr_string(pwstr: PWSTR) -> String {
    if pwstr.is_null() {
        return String::new();
    }
    // SAFETY: Caller guarantees `pwstr` is a valid NUL-terminated UTF-16 string.
    let wide = unsafe { pwstr.as_wide() };
    let result = String::from_utf16_lossy(wide);
    // SAFETY: Caller guarantees `pwstr` was allocated via `CoTaskMemAlloc` and is owned here.
    unsafe { CoTaskMemFree(Some(pwstr.0.cast())) };
    result
}

/// Returns the earliest deadline among up to three optional monotonic timestamps.
pub(crate) fn earliest_deadline(
    a: Option<Instant>,
    b: Option<Instant>,
    c: Option<Instant>,
) -> Option<Instant> {
    [a, b, c].into_iter().flatten().min()
}

pub(crate) struct SessionReadingInput<'a> {
    pub process_name: &'a ProcessName,
    pub state: SessionState,
    pub peak_db: Option<f64>,
}

/// Aggregates per-session readings into one [`TriggerReading`] per process (excluding `target`).
pub(crate) fn build_trigger_readings(
    sessions: &[SessionReadingInput<'_>],
    target: &ProcessName,
    mode: TriggerMode,
) -> Vec<TriggerReading> {
    let mut grouped: HashMap<&ProcessName, (bool, f64)> = HashMap::new();
    for session in sessions {
        if session.state == SessionState::Expired || session.process_name == target {
            continue;
        }
        // Missing readings must never trigger at the silence floor. Activity
        // mode uses the session state independently of the meter.
        let peak_db = match session.peak_db {
            Some(db) => db,
            None if mode == TriggerMode::Activity => SILENCE_FLOOR_DB,
            None => continue,
        };
        let entry = grouped
            .entry(session.process_name)
            .or_insert((false, SILENCE_FLOOR_DB));
        if session.state == SessionState::Active {
            entry.0 = true;
            if peak_db > entry.1 {
                entry.1 = peak_db;
            }
        }
    }

    grouped
        .into_iter()
        .map(|(name, (is_active, peak_db))| TriggerReading {
            name: name.clone(),
            peak_db: if is_active { peak_db } else { SILENCE_FLOOR_DB },
            is_active,
        })
        .collect()
}

/// Builds a deterministic target session signature (`id1|id2|...`) independent of map order.
pub(crate) fn build_target_signature(session_ids: &mut [String]) -> String {
    session_ids.sort();
    session_ids.join("|")
}

fn lowered_from(volume: Option<f32>, baseline: Option<f32>) -> Option<f32> {
    baseline.filter(|before| {
        volume.is_some_and(|now| (now * 100.0).round() < (*before * 100.0).round())
    })
}

fn summarize_volumes(sessions: &[TargetSessionVolume]) -> TargetVolume {
    if sessions.is_empty() {
        return TargetVolume::NoSession;
    }
    let Some(minimum) = sessions
        .iter()
        .map(|s| s.volume)
        .reduce(|a, b| Some(a?.min(b?)))
        .flatten()
    else {
        return TargetVolume::Unavailable;
    };
    if sessions.iter().any(|s| {
        s.volume
            .is_some_and(|value| (value * 100.0).round() > (minimum * 100.0).round())
    }) {
        TargetVolume::Mixed
    } else {
        TargetVolume::Measured(minimum)
    }
}

fn quantize_meter_db(peak_db: Option<f64>) -> Option<i16> {
    let db = peak_db.filter(|v| v.is_finite())?;
    let rounded = db.clamp(SILENCE_FLOOR_DB, 0.0).round();
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        reason = "value is clamped to [SILENCE_FLOOR_DB, 0.0] and rounded"
    )]
    Some(rounded as i16)
}

fn meter_snapshot_changed<'a>(
    last: &HashMap<String, Option<i16>>,
    current: impl Iterator<Item = (&'a str, Option<f64>)>,
) -> bool {
    let mut count = 0usize;
    for (id, db) in current {
        count += 1;
        if last.get(id) != Some(&quantize_meter_db(db)) {
            return true;
        }
    }
    count != last.len()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    use deskduck_core::ProcessName;

    use super::{
        SILENCE_FLOOR_DB, SessionReadingInput, SessionState, build_target_signature,
        build_trigger_readings, earliest_deadline, meter_snapshot_changed, quantize_meter_db,
    };

    #[test]
    fn volume_summary_is_order_independent_and_missing_readings_stay_unknown() {
        use super::{TargetSessionVolume, TargetVolume, lowered_from, summarize_volumes};
        let make = |id: &str, volume, baseline| TargetSessionVolume {
            session_id: id.to_owned(),
            volume,
            lowered_from: lowered_from(volume, baseline),
        };
        let mut readings = [
            make("quiet", Some(0.25), Some(1.0)),
            make("untouched", Some(0.5), Some(0.5)),
        ];
        assert_eq!(summarize_volumes(&readings), TargetVolume::Mixed);
        assert_eq!(readings[0].lowered_from, Some(1.0));
        assert_eq!(readings[1].lowered_from, None);
        readings.reverse();
        assert_eq!(summarize_volumes(&readings), TargetVolume::Mixed);
        readings[0] = make("untouched", Some(0.251), None);
        assert_eq!(summarize_volumes(&readings), TargetVolume::Measured(0.25));
        readings[0] = make("untouched", None, Some(0.5));
        assert_eq!(readings[0].lowered_from, None);
        assert_eq!(summarize_volumes(&readings), TargetVolume::Unavailable);
        assert_eq!(summarize_volumes(&[]), TargetVolume::NoSession);
    }

    #[test]
    fn earliest_deadline_returns_none_or_minimum() {
        assert_eq!(earliest_deadline(None, None, None), None);
        let t0 = Instant::now();
        let t1 = t0 + Duration::from_millis(25);
        let t2 = t0 + Duration::from_millis(100);
        assert_eq!(earliest_deadline(Some(t2), Some(t0), Some(t1)), Some(t0));
        assert_eq!(earliest_deadline(None, Some(t2), Some(t1)), Some(t1));
    }

    #[test]
    fn missing_meter_cannot_trigger_at_the_floor_but_activity_still_counts() {
        use super::TriggerMode;
        let target = ProcessName::new("Music").expect("valid");
        let trigger = ProcessName::new("Call").expect("valid");
        let mut sessions = [SessionReadingInput {
            process_name: &trigger,
            state: SessionState::Active,
            peak_db: None,
        }];
        assert_eq!(
            build_trigger_readings(&sessions, &target, TriggerMode::Level).len(),
            0
        );
        assert!(build_trigger_readings(&sessions, &target, TriggerMode::Activity)[0].is_active);
        sessions[0].peak_db = Some(SILENCE_FLOOR_DB);
        let readings = build_trigger_readings(&sessions, &target, TriggerMode::Level);
        assert!(readings[0].is_active);
        assert!((readings[0].peak_db - SILENCE_FLOOR_DB).abs() < f64::EPSILON);
    }

    #[test]
    fn build_trigger_readings_excludes_target_and_aggregates_sessions() {
        let spotify = ProcessName::new("Spotify").expect("valid");
        let discord = ProcessName::new("Discord").expect("valid");
        let chrome = ProcessName::new("chrome").expect("valid");

        let inputs = vec![
            SessionReadingInput {
                process_name: &spotify,
                state: SessionState::Active,
                peak_db: Some(-5.0),
            },
            SessionReadingInput {
                process_name: &discord,
                state: SessionState::Inactive,
                peak_db: Some(-10.0),
            },
            SessionReadingInput {
                process_name: &discord,
                state: SessionState::Active,
                peak_db: Some(-18.0),
            },
            SessionReadingInput {
                process_name: &discord,
                state: SessionState::Active,
                peak_db: Some(-12.0),
            },
            SessionReadingInput {
                process_name: &chrome,
                state: SessionState::Inactive,
                peak_db: Some(-20.0),
            },
        ];

        let readings = build_trigger_readings(&inputs, &spotify, super::TriggerMode::Level);
        assert_eq!(readings.len(), 2);

        let discord_reading = readings
            .iter()
            .find(|r| r.name == discord)
            .expect("discord present");
        assert!(discord_reading.is_active);
        assert!((discord_reading.peak_db - (-12.0)).abs() < f64::EPSILON);

        let chrome_reading = readings
            .iter()
            .find(|r| r.name == chrome)
            .expect("chrome present");
        assert!(!chrome_reading.is_active);
        assert!((chrome_reading.peak_db - SILENCE_FLOOR_DB).abs() < f64::EPSILON);
    }

    #[test]
    fn build_target_signature_is_order_independent() {
        let mut a = vec!["s2".to_owned(), "s1".to_owned()];
        let mut b = vec!["s1".to_owned(), "s2".to_owned()];
        assert_eq!(build_target_signature(&mut a), "s1|s2");
        assert_eq!(
            build_target_signature(&mut a),
            build_target_signature(&mut b)
        );
    }

    #[test]
    fn quantize_meter_db_clamps_and_normalizes_display_values() {
        assert_eq!(quantize_meter_db(None), None);
        assert_eq!(quantize_meter_db(Some(f64::NAN)), None);
        assert_eq!(quantize_meter_db(Some(f64::NEG_INFINITY)), None);
        assert_eq!(quantize_meter_db(Some(-90.0)), Some(-60));
        assert_eq!(quantize_meter_db(Some(-0.2)), Some(0));
        assert_eq!(quantize_meter_db(Some(-12.4)), Some(-12));
        assert_eq!(quantize_meter_db(Some(-12.6)), Some(-13));
    }

    #[test]
    fn meter_snapshot_changed_deduplicates_unchanged_quantized_levels() {
        let mut last = HashMap::new();
        let initial = [("s1", Some(-40.2)), ("s2", None)];
        assert!(
            meter_snapshot_changed(&last, initial.iter().copied()),
            "first reading must trigger emission"
        );
        for (id, db) in initial {
            last.insert(id.to_owned(), quantize_meter_db(db));
        }

        let same_rounded = [("s1", Some(-40.4)), ("s2", None)];
        assert!(
            !meter_snapshot_changed(&last, same_rounded.iter().copied()),
            "identical quantized dB readings must not trigger emission"
        );

        let moved = [("s1", Some(-39.1)), ("s2", None)];
        assert!(
            meter_snapshot_changed(&last, moved.iter().copied()),
            "1 dB change must trigger emission"
        );

        let fewer = [("s1", Some(-40.2))];
        assert!(
            meter_snapshot_changed(&last, fewer.iter().copied()),
            "session count change must trigger emission"
        );
    }
}
