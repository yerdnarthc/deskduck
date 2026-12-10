//! Idempotent audio shutdown coordinator and `PersistSettings` bridge.
//!
//! Ensures `AudioEvent::PersistSettings` (such as `PendingRestoreVolume` emitted
//! during `RestoreForExit`) is flushed synchronously to disk before `WM_ENDSESSION`
//! returns or the daemon exits.

use std::sync::Mutex;
use std::thread::{self, JoinHandle};

use deskduck_audio::{AudioError, AudioEvent, AudioService, MeterDemand};
use deskduck_core::AppSettings;
use iced::futures::channel::mpsc::UnboundedSender;

use crate::app::DaemonEvent;

struct RunningAudio {
    service: AudioService,
    bridge_thread: Option<JoinHandle<()>>,
}

/// Thread-safe handle to the background [`AudioService`] and its persistence bridge.
pub(crate) struct ShutdownCoordinator {
    running: Mutex<Option<RunningAudio>>,
}

impl std::fmt::Debug for ShutdownCoordinator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShutdownCoordinator")
            .finish_non_exhaustive()
    }
}

impl ShutdownCoordinator {
    /// Spawns [`AudioService`] and its event/persistence bridge thread.
    pub(crate) fn start(
        settings: AppSettings,
        daemon_tx: UnboundedSender<DaemonEvent>,
    ) -> Result<Self, AudioError> {
        Self::start_with_persister(settings, daemon_tx, |updated| {
            let _ = updated.save_default();
        })
    }

    pub(crate) fn start_with_persister<F>(
        settings: AppSettings,
        daemon_tx: UnboundedSender<DaemonEvent>,
        persist: F,
    ) -> Result<Self, AudioError>
    where
        F: Fn(&AppSettings) + Send + 'static,
    {
        let (service, event_rx) = AudioService::spawn(settings)?;

        let bridge_thread = thread::Builder::new()
            .name("deskduck-audio-bridge".to_owned())
            .spawn(move || {
                while let Ok(event) = event_rx.recv() {
                    if let AudioEvent::PersistSettings(ref updated) = event {
                        persist(updated);
                    }
                    let _ = daemon_tx.unbounded_send(DaemonEvent::Audio(event));
                }
            })
            .map_err(AudioError::ThreadSpawn)?;

        Ok(Self {
            running: Mutex::new(Some(RunningAudio {
                service,
                bridge_thread: Some(bridge_thread),
            })),
        })
    }

    pub(crate) fn update_settings(&self, settings: AppSettings) {
        if let Ok(guard) = self.running.lock()
            && let Some(running) = guard.as_ref()
        {
            let _ = running.service.update_settings(settings);
        }
    }

    pub(crate) fn test_duck(&self) {
        if let Ok(guard) = self.running.lock()
            && let Some(running) = guard.as_ref()
        {
            let _ = running.service.test_duck();
        }
    }

    pub(crate) fn set_meter_demand(&self, demand: MeterDemand) {
        if let Ok(guard) = self.running.lock()
            && let Some(running) = guard.as_ref()
        {
            let _ = running.service.set_meter_demand(demand);
        }
    }

    /// Restores target volume, joins the audio worker, and drains/joins the
    /// persistence bridge so any final `PendingRestoreVolume` is on disk before returning.
    ///
    /// Idempotent: safe to call from both `WM_ENDSESSION` and `iced` exit.
    pub(crate) fn shutdown_audio(&self) {
        let taken = match self.running.lock() {
            Ok(mut guard) => guard.take(),
            Err(poisoned) => poisoned.into_inner().take(),
        };

        if let Some(mut running) = taken {
            running.service.shutdown();
            if let Some(handle) = running.bridge_thread.take() {
                let _ = handle.join();
            }
        }
    }
}

impl Drop for ShutdownCoordinator {
    fn drop(&mut self) {
        self.shutdown_audio();
    }
}

#[cfg(test)]
mod tests {
    use deskduck_core::AppSettings;
    use iced::futures::channel::mpsc;

    use super::ShutdownCoordinator;

    #[test]
    fn shutdown_audio_is_idempotent() {
        let (tx, _rx) = mpsc::unbounded();
        let coordinator =
            ShutdownCoordinator::start_with_persister(AppSettings::default(), tx, |_| {})
                .expect("audio service should start");

        coordinator.shutdown_audio();
        coordinator.shutdown_audio();
    }
}
