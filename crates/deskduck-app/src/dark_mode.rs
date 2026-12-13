//! Windows dark-mode opt-in for native Win32 context menus (`uxtheme.dll`)
//! and Windows 11 DWM titlebar / border tinting (`dwmapi.dll`).

use std::ffi::c_void;
use std::mem::size_of;

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWINDOWATTRIBUTE, DwmSetWindowAttribute,
};
use windows::Win32::System::LibraryLoader::{
    GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows::core::{PCSTR, s, w};

const WIN10_MAJOR: u32 = 10;
const WIN10_1903_BUILD: u32 = 18362;
const WIN11_BUILD: u32 = 22000;
const ALLOW_DARK_MODE: i32 = 1;
const ORDINAL_SET_PREFERRED_APP_MODE: usize = 135;
const ORDINAL_FLUSH_MENU_THEMES: usize = 136;
const DWMWA_USE_IMMERSIVE_DARK_MODE_PRE_20H1: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(19);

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

/// Converts RGB bytes into a Win32 `COLORREF` (`0x00BBGGRR`).
pub(crate) fn rgb_to_colorref(r: u8, g: u8, b: u8) -> u32 {
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

/// Applies dark titlebar and Gruvbox Dark caption/border/text tinting to `hwnd`.
///
/// Sets `DWMWA_USE_IMMERSIVE_DARK_MODE` (`19` and `20`) on Windows 10 1903+, and
/// `DWMWA_CAPTION_COLOR` (`35`), `DWMWA_BORDER_COLOR` (`34`), and `DWMWA_TEXT_COLOR`
/// (`36`) on Windows 11+. Best-effort: silently ignores any OS rejection.
pub(crate) fn tint_window_chrome(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }
    let Some((major, build)) = os_version() else {
        return;
    };
    let is_win10_1903 = major > WIN10_MAJOR || (major == WIN10_MAJOR && build >= WIN10_1903_BUILD);
    if !is_win10_1903 {
        return;
    }

    let dark: i32 = 1;
    let Ok(i32_size) = u32::try_from(size_of::<i32>()) else {
        return;
    };
    // SAFETY: `hwnd` is a non-null top-level window handle and `dark` is a valid `BOOL`-sized value.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE_PRE_20H1,
            (&raw const dark).cast::<c_void>(),
            i32_size,
        )
    };
    // SAFETY: `hwnd` is a non-null top-level window handle and `dark` is a valid `BOOL`-sized value.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark).cast::<c_void>(),
            i32_size,
        )
    };

    let is_win11 = major > WIN10_MAJOR || (major == WIN10_MAJOR && build >= WIN11_BUILD);
    if !is_win11 {
        return;
    }

    let caption_bg = rgb_to_colorref(0x1D, 0x20, 0x21); // Gruvbox Dark hard #1D2021
    let border = rgb_to_colorref(0x3C, 0x38, 0x36); // Gruvbox Dark card #3C3836
    let caption_text = rgb_to_colorref(0xEB, 0xDB, 0xB2); // Gruvbox Dark primary text #EBDBB2
    let Ok(u32_size) = u32::try_from(size_of::<u32>()) else {
        return;
    };

    // SAFETY: `hwnd` is a non-null top-level window handle and `caption_bg` is a valid `COLORREF`.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            (&raw const caption_bg).cast::<c_void>(),
            u32_size,
        )
    };
    // SAFETY: `hwnd` is a non-null top-level window handle and `border` is a valid `COLORREF`.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&raw const border).cast::<c_void>(),
            u32_size,
        )
    };
    // SAFETY: `hwnd` is a non-null top-level window handle and `caption_text` is a valid `COLORREF`.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR,
            (&raw const caption_text).cast::<c_void>(),
            u32_size,
        )
    };
}

fn is_win10_1903_or_newer() -> bool {
    os_version().is_some_and(|(major, build)| {
        major > WIN10_MAJOR || (major == WIN10_MAJOR && build >= WIN10_1903_BUILD)
    })
}

fn os_version() -> Option<(u32, u32)> {
    // SAFETY: `ntdll.dll` is always loaded in every Win32 process.
    let ntdll = unsafe { GetModuleHandleW(w!("ntdll.dll")) }.ok()?;
    // SAFETY: `ntdll` is a valid HMODULE and `"RtlGetVersion"` is a null-terminated ASCII name.
    let proc = unsafe { GetProcAddress(ntdll, s!("RtlGetVersion")) }?;
    // SAFETY: `RtlGetVersion` has signature `extern "system" fn(*mut OSVERSIONINFOW) -> NTSTATUS`.
    let rtl_get_version: RtlGetVersionFn = unsafe { std::mem::transmute(proc) };

    let struct_size = u32::try_from(size_of::<OSVERSIONINFOW>()).ok()?;
    let mut info = OSVERSIONINFOW {
        dwOSVersionInfoSize: struct_size,
        ..Default::default()
    };

    // SAFETY: `info` is a valid, properly sized `OSVERSIONINFOW` struct.
    let status = unsafe { rtl_get_version(&raw mut info) };
    if status != 0 {
        return None;
    }

    Some((info.dwMajorVersion, info.dwBuildNumber))
}

#[cfg(test)]
mod tests {
    use super::rgb_to_colorref;

    #[test]
    fn rgb_to_colorref_packs_bbggrr() {
        assert_eq!(
            rgb_to_colorref(0x1D, 0x20, 0x21),
            0x0021_201D,
            "#1D2021 must pack as 0x0021201D"
        );
        assert_eq!(
            rgb_to_colorref(0xEB, 0xDB, 0xB2),
            0x00B2_DBEB,
            "#EBDBB2 must pack as 0x00B2DBEB"
        );
    }
}
