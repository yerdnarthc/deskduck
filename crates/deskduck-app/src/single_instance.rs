//! Single-instance enforcement using a session-local Win32 mutex and named event.
//!
//! Matches `v1.0.1-beta` (`SingleInstance.cs`) identifiers verbatim so the Rust
//! build and legacy build never collide on audio sessions.

use std::thread::{self, JoinHandle};
use std::time::Duration;

use thiserror::Error;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0,
};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, ReleaseMutex, SetEvent,
    WaitForMultipleObjects, WaitForSingleObject,
};
use windows::core::HSTRING;

/// Session-local mutex name matching `v1.0.1-beta`.
pub(crate) const MUTEX_NAME: &str = r"Local\DeskDuck.SingleInstance.v1";

/// Session-local auto-reset event name matching `v1.0.1-beta`.
pub(crate) const SHOW_EVENT_NAME: &str = r"Local\DeskDuck.ShowFirstInstance.v1";

const SIGNAL_RETRY_DELAY: Duration = Duration::from_millis(500);

/// Errors returned while initializing the single-instance guard.
#[derive(Debug, Error)]
pub(crate) enum SingleInstanceError {
    #[error("failed to create single-instance mutex: {0}")]
    CreateMutex(#[source] windows::core::Error),

    #[error("failed to create show-instance event: {0}")]
    CreateEvent(#[source] windows::core::Error),

    #[error("failed to spawn single-instance listener thread: {0}")]
    ThreadSpawn(#[source] std::io::Error),
}

/// Wrapper allowing Win32 kernel `HANDLE`s to move to the listener thread.
#[derive(Debug, Clone, Copy)]
struct SendHandle(HANDLE);

impl SendHandle {
    const fn raw(self) -> HANDLE {
        self.0
    }
}

// SAFETY: Win32 event/mutex kernel handles are process-wide and safe to wait on
// or signal from any thread while owned by `SingleInstance`.
unsafe impl Send for SendHandle {}

/// Guard proving this process is the sole `DeskDuck` instance in the current Windows session.
#[derive(Debug)]
pub(crate) struct SingleInstance {
    mutex: HANDLE,
    show_event: HANDLE,
    stop_event: HANDLE,
    listener: Option<JoinHandle<()>>,
}

impl SingleInstance {
    /// Attempts to claim single-instance ownership.
    ///
    /// Returns `Ok(Some(guard))` when this process is the first instance, or
    /// `Ok(None)` after signaling the running instance to show its window.
    pub(crate) fn try_acquire<F>(on_show_requested: F) -> Result<Option<Self>, SingleInstanceError>
    where
        F: Fn() + Send + 'static,
    {
        Self::try_acquire_with_names(MUTEX_NAME, SHOW_EVENT_NAME, on_show_requested)
    }

    pub(crate) fn try_acquire_with_names<F>(
        mutex_name: &str,
        event_name: &str,
        on_show_requested: F,
    ) -> Result<Option<Self>, SingleInstanceError>
    where
        F: Fn() + Send + 'static,
    {
        let mutex_wide = HSTRING::from(mutex_name);
        // SAFETY: `mutex_wide` is a valid null-terminated UTF-16 string.
        let mutex = unsafe { CreateMutexW(None, false, &mutex_wide) }
            .map_err(SingleInstanceError::CreateMutex)?;

        // SAFETY: `GetLastError` reads the calling thread's last Win32 error code immediately
        // after `CreateMutexW`.
        let last_err = unsafe { GetLastError() };
        if last_err == ERROR_ALREADY_EXISTS {
            // SAFETY: `mutex` is a valid handle returned by `CreateMutexW`.
            let _ = unsafe { CloseHandle(mutex) };
            signal_owner(event_name);
            return Ok(None);
        }

        // Acquire ownership; `WAIT_ABANDONED` means a crashed previous owner left it,
        // and ownership is now ours.
        // SAFETY: `mutex` is a valid owned handle.
        let wait_result = unsafe { WaitForSingleObject(mutex, INFINITE) };
        if wait_result != WAIT_OBJECT_0 && wait_result != WAIT_ABANDONED {
            // SAFETY: `mutex` is a valid handle being cleaned up on failure.
            let _ = unsafe { CloseHandle(mutex) };
            return Err(SingleInstanceError::CreateMutex(
                windows::core::Error::from_thread(),
            ));
        }

        let event_wide = HSTRING::from(event_name);
        // SAFETY: `event_wide` is a valid null-terminated UTF-16 string; auto-reset, non-signaled.
        let show_event = match unsafe { CreateEventW(None, false, false, &event_wide) } {
            Ok(h) => h,
            Err(err) => {
                release_and_close_mutex(mutex);
                return Err(SingleInstanceError::CreateEvent(err));
            }
        };

        // SAFETY: Creating an unnamed manual-reset event has no preconditions.
        let stop_event = match unsafe { CreateEventW(None, true, false, None) } {
            Ok(h) => h,
            Err(err) => {
                // SAFETY: `show_event` is a valid handle created above.
                let _ = unsafe { CloseHandle(show_event) };
                release_and_close_mutex(mutex);
                return Err(SingleInstanceError::CreateEvent(err));
            }
        };

        let show_handle = SendHandle(show_event);
        let stop_handle = SendHandle(stop_event);

        let listener = match thread::Builder::new()
            .name("deskduck-single-instance".to_owned())
            .spawn(move || {
                let handles = [show_handle.raw(), stop_handle.raw()];
                loop {
                    // SAFETY: Both handles remain valid until `SingleInstance::drop` joins this thread.
                    let status = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
                    if status == WAIT_OBJECT_0 {
                        on_show_requested();
                    } else {
                        break;
                    }
                }
            }) {
            Ok(handle) => handle,
            Err(err) => {
                // SAFETY: `stop_event` is a valid handle created above.
                let _ = unsafe { CloseHandle(stop_event) };
                // SAFETY: `show_event` is a valid handle created above.
                let _ = unsafe { CloseHandle(show_event) };
                release_and_close_mutex(mutex);
                return Err(SingleInstanceError::ThreadSpawn(err));
            }
        };

        Ok(Some(Self {
            mutex,
            show_event,
            stop_event,
            listener: Some(listener),
        }))
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        // SAFETY: `stop_event` is a valid event handle owned by `self`.
        let _ = unsafe { SetEvent(self.stop_event) };
        if let Some(handle) = self.listener.take() {
            let _ = handle.join();
        }
        // SAFETY: Listener thread has joined; `stop_event` is no longer referenced.
        let _ = unsafe { CloseHandle(self.stop_event) };
        // SAFETY: Listener thread has joined; `show_event` is no longer referenced.
        let _ = unsafe { CloseHandle(self.show_event) };
        release_and_close_mutex(self.mutex);
    }
}

fn release_and_close_mutex(mutex: HANDLE) {
    // SAFETY: `mutex` is owned by this process/thread.
    let _ = unsafe { ReleaseMutex(mutex) };
    // SAFETY: `mutex` is a valid handle owned by `SingleInstance`.
    let _ = unsafe { CloseHandle(mutex) };
}

fn signal_owner(event_name: &str) {
    let event_wide = HSTRING::from(event_name);
    for attempt in 0..2 {
        // SAFETY: `event_wide` is a valid null-terminated UTF-16 string.
        if let Ok(event) = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &event_wide) } {
            // SAFETY: `event` is a valid handle opened with `EVENT_MODIFY_STATE`.
            let _ = unsafe { SetEvent(event) };
            // SAFETY: `event` is a valid handle we opened above.
            let _ = unsafe { CloseHandle(event) };
            return;
        }
        if attempt == 0 {
            thread::sleep(SIGNAL_RETRY_DELAY);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    use crossbeam_channel::bounded;

    use super::SingleInstance;

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn unique_names() -> (String, String) {
        let pid = std::process::id();
        let seq = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        (
            format!(r"Local\DeskDuck.Test.Mutex.{pid}.{seq}"),
            format!(r"Local\DeskDuck.Test.Event.{pid}.{seq}"),
        )
    }

    #[test]
    fn second_instance_signals_first_and_returns_none() {
        let (mutex_name, event_name) = unique_names();
        let (tx, rx) = bounded::<()>(1);

        let first = SingleInstance::try_acquire_with_names(&mutex_name, &event_name, move || {
            let _ = tx.send(());
        })
        .expect("first acquire should succeed");
        assert!(first.is_some(), "first instance must acquire ownership");

        let second = SingleInstance::try_acquire_with_names(&mutex_name, &event_name, || {})
            .expect("second acquire should not error");
        assert!(second.is_none(), "second instance must return None");

        assert!(
            rx.recv_timeout(Duration::from_secs(2)).is_ok(),
            "first instance must receive show signal from second instance"
        );

        drop(first);
    }

    #[test]
    fn dropping_first_instance_allows_reacquire() {
        let (mutex_name, event_name) = unique_names();

        let first = SingleInstance::try_acquire_with_names(&mutex_name, &event_name, || {})
            .expect("first acquire should succeed");
        assert!(first.is_some(), "first instance must acquire ownership");
        drop(first);

        let next = SingleInstance::try_acquire_with_names(&mutex_name, &event_name, || {})
            .expect("re-acquire after drop should succeed");
        assert!(
            next.is_some(),
            "new instance must acquire ownership after previous owner drops"
        );
    }
}
