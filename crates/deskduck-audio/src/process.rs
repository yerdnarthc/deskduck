//! Win32 process metadata resolution for audio sessions.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use deskduck_core::ProcessName;
use windows::Win32::Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, HANDLE};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::PWSTR;

const INITIAL_PATH_CAP: usize = 512;
const MAX_PATH_CAP: usize = 32_768;

/// Origin of an audio session for metadata resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SessionOrigin {
    /// Regular process identified by its Win32 PID.
    Process(u32),
    /// Windows System Sounds session (or PID 0).
    SystemSounds,
}

/// Resolved process name and optional full executable path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProcessMetadata {
    pub process_name: ProcessName,
    pub exe_path: Option<PathBuf>,
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is a valid process handle owned exclusively by this guard.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
}

/// Resolves the canonical [`ProcessName`] and executable path for an audio session.
///
/// Uses `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` + `QueryFullProcessImageNameW`
/// so elevated processes resolve cleanly without requiring administrator privileges.
pub(crate) fn resolve_process_metadata(origin: SessionOrigin) -> ProcessMetadata {
    let pid = match origin {
        SessionOrigin::SystemSounds | SessionOrigin::Process(0) => {
            return ProcessMetadata {
                process_name: system_process_name(),
                exe_path: None,
            };
        }
        SessionOrigin::Process(pid) => pid,
    };

    if let Some(exe_path) = query_process_image_path(pid) {
        if let Some(stem) = exe_path.file_stem() {
            let raw = stem.to_string_lossy();
            if let Some(process_name) = ProcessName::new(raw.as_ref()) {
                return ProcessMetadata {
                    process_name,
                    exe_path: Some(exe_path),
                };
            }
        }
    }

    ProcessMetadata {
        process_name: fallback_pid_name(pid),
        exe_path: None,
    }
}

fn query_process_image_path(pid: u32) -> Option<PathBuf> {
    // SAFETY: `OpenProcess` is a standard Win32 call taking a plain integer PID and flags.
    let raw_handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let handle = OwnedHandle(raw_handle);

    let mut capacity = INITIAL_PATH_CAP;
    while capacity <= MAX_PATH_CAP {
        let mut buf = vec![0u16; capacity];
        let Ok(mut len) = u32::try_from(buf.len()) else {
            return None;
        };

        // SAFETY: `handle.0` is a valid open process handle, `buf` is a writable UTF-16
        // buffer of length `len`, and `QueryFullProcessImageNameW` writes at most `len` code units.
        let result = unsafe {
            QueryFullProcessImageNameW(
                handle.0,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                std::ptr::from_mut(&mut len),
            )
        };

        match result {
            Ok(()) => {
                let written = usize::try_from(len).ok()?;
                let path_os = OsString::from_wide(&buf[..written]);
                return Some(PathBuf::from(path_os));
            }
            Err(err) if err.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() => {
                capacity = capacity.saturating_mul(2);
            }
            Err(_) => return None,
        }
    }

    None
}

fn system_process_name() -> ProcessName {
    ProcessName::new("System").unwrap_or_else(|| unreachable!("'System' is always a valid name"))
}

fn fallback_pid_name(pid: u32) -> ProcessName {
    ProcessName::new(format!("PID {pid}"))
        .unwrap_or_else(|| unreachable!("'PID <u32>' is always a valid name"))
}

#[cfg(test)]
mod tests {
    use super::{SessionOrigin, resolve_process_metadata};

    #[test]
    fn system_sounds_and_pid_zero_resolve_to_system() {
        let sys = resolve_process_metadata(SessionOrigin::SystemSounds);
        assert_eq!(sys.process_name.as_str(), "System");
        assert!(sys.exe_path.is_none());

        let zero = resolve_process_metadata(SessionOrigin::Process(0));
        assert_eq!(zero.process_name.as_str(), "System");
        assert!(zero.exe_path.is_none());
    }

    #[test]
    fn current_process_resolves_name_and_existing_exe_path() {
        let pid = std::process::id();
        let meta = resolve_process_metadata(SessionOrigin::Process(pid));
        assert!(
            !meta.process_name.as_str().starts_with("PID "),
            "expected resolved process name, got {}",
            meta.process_name
        );
        let exe_path = meta
            .exe_path
            .expect("current process should resolve an executable path");
        assert!(
            exe_path.exists(),
            "resolved exe path should exist: {exe_path:?}"
        );
    }
}
