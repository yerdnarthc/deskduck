//! Windows Core Audio (WASAPI) session monitoring and volume control for `MuscDuck`.

mod com;
mod process;
mod worker;

use std::fmt;
use std::path::PathBuf;
use std::thread::{self, JoinHandle};

use crossbeam_channel::{Receiver, Sender, unbounded};
use muscduck_core::{AppSettings, DuckState, ProcessName};
use thiserror::Error;

pub use muscduck_core;

use crate::com::InternalEvent;

/// Silence floor in dBFS matching `v1.0.1-beta` (`SessionMonitor.ToDb`).
pub const SILENCE_FLOOR_DB: f64 = -60.0;

/// Errors returned by [`AudioService`] startup or command dispatch.
#[non_exhaustive]
#[derive(Debug, Error)]
pub enum AudioError {
    /// Failed to initialize MTA COM on the dedicated audio worker thread.
    #[error("failed to initialize Windows COM (MTA) (HRESULT 0x{hresult:08X}): {message}")]
    ComInit { hresult: i32, message: String },

    /// Failed to spawn the dedicated audio worker thread.
    #[error("failed to spawn audio worker thread: {0}")]
    ThreadSpawn(#[source] std::io::Error),

    /// The audio worker thread has already exited.
    #[error("audio worker channel is closed")]
    ChannelClosed,
}

/// Lifecycle state of a Windows audio session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Active,
    Inactive,
    Expired,
}

impl fmt::Display for SessionState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Active => f.write_str("Active"),
            Self::Inactive => f.write_str("Inactive"),
            Self::Expired => f.write_str("Expired"),
        }
    }
}

/// Immutable snapshot of one tracked Windows audio session.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub struct AudioSessionSnapshot {
    pub session_id: String,
    pub pid: u32,
    pub process_name: ProcessName,
    pub display_name: String,
    pub exe_path: Option<PathBuf>,
    pub state: SessionState,
    /// None until the first valid reading, or while the meter is unavailable.
    pub peak_db: Option<f64>,
    pub is_system_sounds: bool,
}

/// Whether a consumer (such as a Sessions view or CLI) is actively observing live peak meters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterDemand {
    /// No consumer needs live peak meters; poll only when `TriggerMode::Level` is active.
    Idle,
    /// A consumer is observing live peak meters; poll at 100 ms regardless of `TriggerMode`.
    Active,
}

/// Commands accepted by the dedicated WASAPI audio worker thread.
#[derive(Debug)]
pub(crate) enum AudioCommand {
    /// Apply updated settings and immediately re-evaluate ducking.
    UpdateSettings(AppSettings),
    /// Trigger a one-shot "Test Duck" cycle.
    TestDuck,
    /// Update whether a consumer is requesting live peak meter updates.
    SetMeterDemand(MeterDemand),
    /// Restore target volume for exit, tear down COM cleanly, and stop the worker thread.
    Shutdown,
}

/// Availability of the selected app's session volume, independent of the engine's ramp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TargetVolume {
    /// Waiting for the first reading or a new output device.
    Checking,
    /// No matching session on this output.
    NoSession,
    /// A session was found but its volume could not be confirmed.
    Unavailable,
    /// Measured Windows session volume in the range 0..=1.
    Measured(f32),
    /// The measured sessions disagree at whole-percent display precision.
    Mixed,
}

/// Measured volume for one session of the selected music app.
#[derive(Debug, Clone, PartialEq)]
pub struct TargetSessionVolume {
    pub session_id: String,
    pub volume: Option<f32>,
    /// This session's volume before `MuscDuck` first wrote to it, when reduced.
    pub lowered_from: Option<f32>,
}

/// Events emitted by the dedicated WASAPI audio worker thread.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub enum AudioEvent {
    /// A reading for a specific target. Consumers can discard late events after a target edit.
    TargetVolumeChanged {
        target: ProcessName,
        volume: TargetVolume,
        sessions: Vec<TargetSessionVolume>,
    },
    /// `DuckEngine` state, reason, volume, or active triggers changed.
    StateChanged {
        state: DuckState,
        reason: String,
        current_volume: f32,
        active_triggers: Vec<ProcessName>,
    },
    /// The default device or tracked session list/states changed.
    SessionsChanged {
        device_name: String,
        sessions: Vec<AudioSessionSnapshot>,
    },
    /// Fresh 100 ms peak meter readings `(session_id, peak_db)` when [`MeterDemand::Active`].
    MetersUpdated { levels: Vec<(String, Option<f64>)> },
    /// `DuckEngine` requested that updated settings be persisted to disk.
    PersistSettings(AppSettings),
    /// Human-readable diagnostic log line.
    Log(String),
}

/// Handle to the unified WASAPI audio engine running on a dedicated MTA COM thread.
///
/// # Blocking `Drop`
///
/// Dropping `AudioService` automatically calls [`AudioService::shutdown`], which blocks
/// the dropping thread on `JoinHandle::join` until the audio worker restores any ducked
/// target volume and uninitializes COM. Call [`AudioService::shutdown`] explicitly on a
/// background thread if dropping from a latency-sensitive UI or async context.
#[derive(Debug)]
pub struct AudioService {
    internal_tx: Sender<InternalEvent>,
    worker: Option<JoinHandle<()>>,
}

impl AudioService {
    /// Spawns the dedicated MTA COM audio worker thread and waits for COM initialization.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::ThreadSpawn`] if the OS thread cannot be created,
    /// [`AudioError::ComInit`] if `CoInitializeEx(COINIT_MULTITHREADED)` fails, or
    /// [`AudioError::ChannelClosed`] if the worker thread exits before signaling readiness.
    pub fn spawn(
        initial_settings: AppSettings,
    ) -> Result<(Self, Receiver<AudioEvent>), AudioError> {
        let (internal_tx, internal_rx) = unbounded::<InternalEvent>();
        let (event_tx, event_rx) = unbounded::<AudioEvent>();
        let (ready_tx, ready_rx) =
            crossbeam_channel::bounded::<Result<(), windows::core::Error>>(1);

        let worker_tx = internal_tx.clone();
        let handle = thread::Builder::new()
            .name("muscduck-audio".to_owned())
            .spawn(move || {
                worker::run_worker(
                    initial_settings,
                    worker_tx,
                    internal_rx,
                    event_tx,
                    &ready_tx,
                );
            })
            .map_err(AudioError::ThreadSpawn)?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok((
                Self {
                    internal_tx,
                    worker: Some(handle),
                },
                event_rx,
            )),
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(AudioError::ComInit {
                    hresult: err.code().0,
                    message: err.message(),
                })
            }
            Err(_) => {
                let _ = handle.join();
                Err(AudioError::ChannelClosed)
            }
        }
    }

    /// Sends updated [`AppSettings`] to the audio worker.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::ChannelClosed`] if the worker thread has already exited.
    pub fn update_settings(&self, settings: AppSettings) -> Result<(), AudioError> {
        self.send_command(AudioCommand::UpdateSettings(settings))
    }

    /// Triggers a one-shot "Test Duck" cycle.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::ChannelClosed`] if the worker thread has already exited.
    pub fn test_duck(&self) -> Result<(), AudioError> {
        self.send_command(AudioCommand::TestDuck)
    }

    /// Updates live peak-meter polling demand.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::ChannelClosed`] if the worker thread has already exited.
    pub fn set_meter_demand(&self, demand: MeterDemand) -> Result<(), AudioError> {
        self.send_command(AudioCommand::SetMeterDemand(demand))
    }

    /// Returns a lock-free command handle that can request clean shutdown (e.g., from a Ctrl+C handler).
    #[must_use]
    pub fn shutdown_trigger(&self) -> ShutdownTrigger {
        ShutdownTrigger {
            internal_tx: self.internal_tx.clone(),
        }
    }

    /// Restores any ducked target volume, tears down COM cleanly, and joins the worker thread.
    ///
    /// Safe to call multiple times; subsequent calls are no-ops.
    pub fn shutdown(&mut self) {
        if let Some(handle) = self.worker.take() {
            let _ = self
                .internal_tx
                .send(InternalEvent::Command(AudioCommand::Shutdown));
            let _ = handle.join();
        }
    }

    fn send_command(&self, cmd: AudioCommand) -> Result<(), AudioError> {
        match self.internal_tx.send(InternalEvent::Command(cmd)) {
            Ok(()) => Ok(()),
            Err(_) => Err(AudioError::ChannelClosed),
        }
    }
}

impl Drop for AudioService {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Lock-free handle for requesting clean [`AudioService`] shutdown from another thread
/// or console control handler.
#[derive(Debug, Clone)]
pub struct ShutdownTrigger {
    internal_tx: Sender<InternalEvent>,
}

impl ShutdownTrigger {
    /// Signals the audio worker to restore target volume and exit cleanly.
    pub fn trigger(&self) {
        let _ = self
            .internal_tx
            .send(InternalEvent::Command(AudioCommand::Shutdown));
    }
}

/// Converts a linear WASAPI peak meter reading (`0.0..=1.0`) to dBFS, floored at `-60.0 dB`.
#[must_use]
pub fn peak_to_db(peak: f32) -> f64 {
    if !peak.is_finite() || peak <= 0.0001 {
        SILENCE_FLOOR_DB
    } else {
        (20.0 * f64::from(peak).log10()).max(SILENCE_FLOOR_DB)
    }
}

#[cfg(test)]
mod tests {
    use super::{SILENCE_FLOOR_DB, peak_to_db};

    #[test]
    fn peak_to_db_floors_silence_and_invalid_values() {
        assert!((peak_to_db(0.0) - SILENCE_FLOOR_DB).abs() < f64::EPSILON);
        assert!((peak_to_db(0.0001) - SILENCE_FLOOR_DB).abs() < f64::EPSILON);
        assert!((peak_to_db(-0.5) - SILENCE_FLOOR_DB).abs() < f64::EPSILON);
        assert!((peak_to_db(f32::NAN) - SILENCE_FLOOR_DB).abs() < f64::EPSILON);
        assert!((peak_to_db(f32::INFINITY) - SILENCE_FLOOR_DB).abs() < f64::EPSILON);
    }

    #[test]
    fn peak_to_db_computes_expected_decibels() {
        assert!((peak_to_db(1.0) - 0.0).abs() < 1e-6);
        assert!((peak_to_db(0.5) - (-6.020_599_913_279_624)).abs() < 1e-4);
        assert!((peak_to_db(0.1) - (-20.0)).abs() < 1e-4);
    }
}
