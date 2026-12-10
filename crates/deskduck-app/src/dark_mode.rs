//! Windows dark-mode opt-in for native Win32 context menus via `uxtheme.dll`.

use std::mem::size_of;

use windows::Win32::System::LibraryLoader::{
    GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows::core::{PCSTR, s, w};

const WIN10_MAJOR: u32 = 10;
const WIN10_1903_BUILD: u32 = 18362;
const ALLOW_DARK_MODE: i32 = 1;
const ORDINAL_SET_PREFERRED_APP_MODE: usize = 135;
const ORDINAL_FLUSH_MENU_THEMES: usize = 136;

type RtlGetVersionFn = unsafe extern "system" fn(*mut OSVERSIONINFOW) -> i32;
type SetPreferredAppModeFn = unsafe extern "system" fn(i32) -> i32;
type FlushMenuThemesFn = unsafe extern "system" fn();

/// Opts the current process into Windows dark mode for native popup/tray menus.
///
/// Uses undocumented `uxtheme.dll` ordinals `135` (`SetPreferredAppMode(AllowDark)`)
/// and `136` (`FlushMenuThemes()`) on Windows 10 build 18362 (1903) and newer.
/// Best-effort: silently no-ops if unavailable.
pub(crate) fn enable_dark_menus() {
    if !is_win10_1903_or_newer() {
        return;
    }

    // SAFETY: `LoadLibraryExW` with `LOAD_LIBRARY_SEARCH_SYSTEM32` loads the system
    // `uxtheme.dll` from System32 only; the handle stays loaded for process lifetime.
    let Ok(uxtheme) =
        (unsafe { LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) })
    else {
        return;
    };

    #[expect(
        clippy::as_conversions,
        reason = "Win32 GetProcAddress encodes integer ordinals in the low word of a PCSTR pointer"
    )]
    let set_mode_ordinal = PCSTR(ORDINAL_SET_PREFERRED_APP_MODE as *const u8);
    // SAFETY: `uxtheme` is a valid loaded HMODULE and `set_mode_ordinal` is an integer ordinal.
    let set_mode_proc = unsafe { GetProcAddress(uxtheme, set_mode_ordinal) };

    #[expect(
        clippy::as_conversions,
        reason = "Win32 GetProcAddress encodes integer ordinals in the low word of a PCSTR pointer"
    )]
    let flush_ordinal = PCSTR(ORDINAL_FLUSH_MENU_THEMES as *const u8);
    // SAFETY: `uxtheme` is a valid loaded HMODULE and `flush_ordinal` is an integer ordinal.
    let flush_proc = unsafe { GetProcAddress(uxtheme, flush_ordinal) };

    if let (Some(set_mode_raw), Some(flush_raw)) = (set_mode_proc, flush_proc) {
        // SAFETY: On Windows 10 1903+, uxtheme ordinal 135 has signature `extern "system" fn(i32) -> i32`.
        let set_preferred_app_mode: SetPreferredAppModeFn =
            unsafe { std::mem::transmute(set_mode_raw) };
        // SAFETY: On Windows 10 1903+, uxtheme ordinal 136 has signature `extern "system" fn()`.
        let flush_menu_themes: FlushMenuThemesFn = unsafe { std::mem::transmute(flush_raw) };

        // SAFETY: `SetPreferredAppMode(AllowDark)` is safe to call on the UI thread before creating menus.
        let _ = unsafe { set_preferred_app_mode(ALLOW_DARK_MODE) };
        // SAFETY: `FlushMenuThemes()` refreshes cached Win32 menu theme brushes process-wide.
        unsafe { flush_menu_themes() };
    }
}

fn is_win10_1903_or_newer() -> bool {
    // SAFETY: `ntdll.dll` is always loaded in every Win32 process.
    let Ok(ntdll) = (unsafe { GetModuleHandleW(w!("ntdll.dll")) }) else {
        return false;
    };
    // SAFETY: `ntdll` is a valid HMODULE and `"RtlGetVersion"` is a null-terminated ASCII name.
    let Some(proc) = (unsafe { GetProcAddress(ntdll, s!("RtlGetVersion")) }) else {
        return false;
    };
    // SAFETY: `RtlGetVersion` has signature `extern "system" fn(*mut OSVERSIONINFOW) -> NTSTATUS`.
    let rtl_get_version: RtlGetVersionFn = unsafe { std::mem::transmute(proc) };

    let Ok(struct_size) = u32::try_from(size_of::<OSVERSIONINFOW>()) else {
        return false;
    };
    let mut info = OSVERSIONINFOW {
        dwOSVersionInfoSize: struct_size,
        ..Default::default()
    };

    // SAFETY: `info` is a valid, properly sized `OSVERSIONINFOW` struct.
    let status = unsafe { rtl_get_version(&raw mut info) };
    if status != 0 {
        return false;
    }

    info.dwMajorVersion > WIN10_MAJOR
        || (info.dwMajorVersion == WIN10_MAJOR && info.dwBuildNumber >= WIN10_1903_BUILD)
}
