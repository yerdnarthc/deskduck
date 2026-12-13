//! Hidden top-level Win32 window for catching `WM_QUERYENDSESSION` / `WM_ENDSESSION`.
//!
//! Windows only broadcasts session-end messages to top-level windows (not `HWND_MESSAGE`
//! message-only windows), so this watcher runs a lightweight hidden `WS_OVERLAPPED`
//! window on its own dedicated Win32 message-loop thread.

use std::ffi::c_void;
use std::mem::size_of;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::{self, JoinHandle};

use crossbeam_channel::bounded;
use thiserror::Error;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Recovery::{
    RESTART_NO_CRASH, RESTART_NO_HANG, RegisterApplicationRestart,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetMessageW,
    GetWindowLongPtrW, MSG, PostMessageW, PostQuitMessage, RegisterClassExW, SetWindowLongPtrW,
    TranslateMessage, UnregisterClassW, WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY, WM_ENDSESSION,
    WM_NCDESTROY, WM_QUERYENDSESSION, WNDCLASSEXW, WS_OVERLAPPED,
};
use windows::core::{HSTRING, PCWSTR};

static CLASS_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Registers the process with Windows Restart Manager so installers and OS updates
/// that close `DeskDuck` cleanly can relaunch it automatically.
pub(crate) fn register_application_restart() -> windows::core::Result<()> {
    // SAFETY: Passing `PCWSTR::null()` registers a restart with no extra command-line
    // arguments; `RESTART_NO_CRASH | RESTART_NO_HANG` limits restarts to update/reboot
    // flows rather than crash or hang recovery.
    unsafe { RegisterApplicationRestart(PCWSTR::null(), RESTART_NO_CRASH | RESTART_NO_HANG) }
}

/// Errors returned while spawning [`SessionEndWatcher`].
#[derive(Debug, Error)]
pub(crate) enum SessionEndError {
    #[error("failed to spawn session-end watcher thread: {0}")]
    ThreadSpawn(#[source] std::io::Error),

    #[error("failed to create hidden session-end Win32 window: {0}")]
    WindowCreate(#[source] windows::core::Error),

    #[error("session-end watcher thread exited before window creation")]
    StartupChannelClosed,
}

struct WindowContext {
    on_session_ending: Arc<dyn Fn() + Send + Sync>,
}

/// Hidden top-level Win32 window watching for Windows logout/shutdown.
#[derive(Debug)]
pub(crate) struct SessionEndWatcher {
    hwnd_raw: isize,
    thread: Option<JoinHandle<()>>,
}

impl SessionEndWatcher {
    /// Spawns the hidden top-level Win32 window on a dedicated message-loop thread.
    ///
    /// `on_session_ending` is invoked synchronously inside `WM_ENDSESSION` when
    /// `wParam != 0`, before returning `0` to Windows.
    pub(crate) fn spawn<F>(on_session_ending: F) -> Result<Self, SessionEndError>
    where
        F: Fn() + Send + Sync + 'static,
    {
        let callback: Arc<dyn Fn() + Send + Sync> = Arc::new(on_session_ending);
        let (ready_tx, ready_rx) = bounded::<Result<isize, windows::core::Error>>(1);

        let thread = thread::Builder::new()
            .name("deskduck-session-watcher".to_owned())
            .spawn(move || {
                run_message_loop(callback, &ready_tx);
            })
            .map_err(SessionEndError::ThreadSpawn)?;

        match ready_rx.recv() {
            Ok(Ok(hwnd_raw)) => Ok(Self {
                hwnd_raw,
                thread: Some(thread),
            }),
            Ok(Err(err)) => {
                let _ = thread.join();
                Err(SessionEndError::WindowCreate(err))
            }
            Err(_) => {
                let _ = thread.join();
                Err(SessionEndError::StartupChannelClosed)
            }
        }
    }

    /// Returns the hidden top-level `HWND` owned by this watcher.
    #[expect(
        clippy::as_conversions,
        reason = "Win32 HWND wraps an opaque pointer stored as isize for Send safety"
    )]
    pub(crate) fn hwnd(&self) -> HWND {
        HWND(self.hwnd_raw as *mut c_void)
    }
}

impl Drop for SessionEndWatcher {
    fn drop(&mut self) {
        let hwnd = self.hwnd();
        // SAFETY: `hwnd` is a valid window owned by the watcher thread; `WM_CLOSE` asks it to destroy and quit.
        let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

fn run_message_loop(
    callback: Arc<dyn Fn() + Send + Sync>,
    ready_tx: &crossbeam_channel::Sender<Result<isize, windows::core::Error>>,
) {
    // SAFETY: Passing `None` retrieves the current executable's module handle.
    let hmodule = match unsafe { GetModuleHandleW(None) } {
        Ok(m) => m,
        Err(err) => {
            let _ = ready_tx.send(Err(err));
            return;
        }
    };
    let hinstance = HINSTANCE(hmodule.0);

    let seq = CLASS_COUNTER.fetch_add(1, Ordering::Relaxed);
    let class_name = HSTRING::from(format!("DeskDuck.SessionWatcher.{seq}"));
    let title = HSTRING::from("DeskDuck Session Watcher");

    let Ok(cb_size) = u32::try_from(size_of::<WNDCLASSEXW>()) else {
        let _ = ready_tx.send(Err(windows::core::Error::from_thread()));
        return;
    };

    let wc = WNDCLASSEXW {
        cbSize: cb_size,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance,
        lpszClassName: PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };

    // SAFETY: `wc` is properly initialized and `class_name` outlives `RegisterClassExW`.
    let atom = unsafe { RegisterClassExW(&raw const wc) };
    if atom == 0 {
        let _ = ready_tx.send(Err(windows::core::Error::from_thread()));
        return;
    }

    // Hidden top-level window (NOT `HWND_MESSAGE`, NOT `WS_VISIBLE`) so Windows
    // delivers `WM_QUERYENDSESSION` and `WM_ENDSESSION`.
    // SAFETY: `class_name` and `title` are valid UTF-16 strings; `lpParam` is `None` so
    // `WM_NCDESTROY` cannot reclaim `WindowContext` if creation fails.
    let hwnd = match unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinstance),
            None,
        )
    } {
        Ok(hwnd) => hwnd,
        Err(err) => {
            // SAFETY: `class_name` was registered above with `hinstance` and no windows exist for it.
            let _ = unsafe { UnregisterClassW(PCWSTR(class_name.as_ptr()), Some(hinstance)) };
            let _ = ready_tx.send(Err(err));
            return;
        }
    };

    let ctx_ptr = Box::into_raw(Box::new(WindowContext {
        on_session_ending: callback,
    }));
    #[expect(
        clippy::as_conversions,
        reason = "SetWindowLongPtrW stores pointer-sized user data as isize"
    )]
    let user_data = ctx_ptr as isize;
    // SAFETY: `hwnd` is a valid live window; `ctx_ptr` is reclaimed once in `WM_NCDESTROY`.
    let _ = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, user_data) };

    #[expect(
        clippy::as_conversions,
        reason = "Win32 HWND opaque pointer converted to isize for Send across channel"
    )]
    let hwnd_raw = hwnd.0 as isize;
    let _ = ready_tx.send(Ok(hwnd_raw));

    let mut msg = MSG::default();
    loop {
        // SAFETY: `msg` is a valid `MSG` buffer; passing `None` retrieves messages for this thread.
        let status = unsafe { GetMessageW(&raw mut msg, None, 0, 0) };
        if status.0 <= 0 {
            break;
        }
        // SAFETY: `msg` was populated by `GetMessageW`.
        let _ = unsafe { TranslateMessage(&raw const msg) };
        // SAFETY: `msg` was populated by `GetMessageW`.
        let _ = unsafe { DispatchMessageW(&raw const msg) };
    }

    // SAFETY: The window has been destroyed and the message loop exited; unregister the class atom.
    let _ = unsafe { UnregisterClassW(PCWSTR(class_name.as_ptr()), Some(hinstance)) };
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_QUERYENDSESSION => LRESULT(1),
        WM_ENDSESSION => {
            if wparam.0 != 0 {
                // SAFETY: `hwnd` is a valid window handle.
                let user_data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
                if user_data != 0 {
                    #[expect(
                        clippy::as_conversions,
                        reason = "GWLP_USERDATA holds the WindowContext pointer stored after CreateWindowExW"
                    )]
                    let ctx_ptr = user_data as *const WindowContext;
                    // SAFETY: `ctx_ptr` was boxed in `run_message_loop` and remains valid until `WM_NCDESTROY`.
                    let ctx = unsafe { &*ctx_ptr };
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        (ctx.on_session_ending)();
                    }));
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            // SAFETY: `hwnd` is a valid window handle.
            let _ = unsafe { DestroyWindow(hwnd) };
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: Posting `WM_QUIT` terminates this watcher thread's `GetMessageW` loop.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        WM_NCDESTROY => {
            // SAFETY: `hwnd` is a valid window handle being destroyed.
            let user_data = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            if user_data != 0 {
                #[expect(
                    clippy::as_conversions,
                    reason = "GWLP_USERDATA holds the Box<WindowContext> pointer stored in WM_NCCREATE"
                )]
                let ctx_ptr = user_data as *mut WindowContext;
                // SAFETY: Reclaiming the single `Box::into_raw` allocation created in `run_message_loop`.
                let _ = unsafe { Box::from_raw(ctx_ptr) };
            }
            // SAFETY: Forwarding `WM_NCDESTROY` to `DefWindowProcW`.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        _ => {
            // SAFETY: Standard Win32 default window procedure fallback.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        SendMessageW, WM_ENDSESSION, WM_QUERYENDSESSION,
    };

    use super::{SessionEndWatcher, register_application_restart};

    #[test]
    fn registers_with_windows_restart_manager() {
        assert!(
            register_application_restart().is_ok(),
            "RegisterApplicationRestart should succeed for a normal desktop process"
        );
    }

    #[test]
    fn handles_query_and_end_session_messages() {
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_cb = Arc::clone(&calls);

        let watcher = SessionEndWatcher::spawn(move || {
            calls_cb.fetch_add(1, Ordering::SeqCst);
        })
        .expect("session watcher should spawn");

        let hwnd = watcher.hwnd();

        // SAFETY: `hwnd` is a live window owned by `watcher`.
        let query =
            unsafe { SendMessageW(hwnd, WM_QUERYENDSESSION, Some(WPARAM(0)), Some(LPARAM(0))) };
        assert_eq!(query, LRESULT(1), "WM_QUERYENDSESSION must return TRUE (1)");
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "WM_QUERYENDSESSION must not trigger shutdown"
        );

        // SAFETY: `hwnd` is a live window owned by `watcher`.
        let cancelled =
            unsafe { SendMessageW(hwnd, WM_ENDSESSION, Some(WPARAM(0)), Some(LPARAM(0))) };
        assert_eq!(cancelled, LRESULT(0));
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "cancelled WM_ENDSESSION (wParam=0) must not trigger shutdown"
        );

        // SAFETY: `hwnd` is a live window owned by `watcher`.
        let ending = unsafe { SendMessageW(hwnd, WM_ENDSESSION, Some(WPARAM(1)), Some(LPARAM(0))) };
        assert_eq!(ending, LRESULT(0));
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "WM_ENDSESSION (wParam=1) must invoke shutdown callback synchronously"
        );

        drop(watcher);
    }
}
