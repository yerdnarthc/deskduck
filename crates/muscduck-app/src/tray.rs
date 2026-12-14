//! Native Windows system tray icon, dark context menu, live tooltip, and
//! one-time hide-to-tray notification balloon.

use std::io::Cursor;
use std::mem::size_of;
use std::path::Path;
use std::ptr;

use muscduck_core::DuckState;
use tray_icon::menu::{CheckMenuItem, Menu, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_GUID, NIF_INFO, NIIF_LARGE_ICON, NIIF_NONE, NIIF_USER, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HICON, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, LoadImageW,
};
use windows::core::{GUID, PCWSTR};

/// Win32 tray tooltip cap (matching `v1.0.1-beta` `TrayManager.cs`).
pub(crate) const MAX_TOOLTIP_UTF16: usize = 63;

const MENU_OPEN_ID: &str = "open";
const MENU_UPDATE_ID: &str = "update_available";
const MENU_ENABLED_ID: &str = "enabled";
const MENU_TEST_DUCK_ID: &str = "test_duck";
const MENU_SESSIONS_ID: &str = "sessions";
const MENU_LOG_ID: &str = "log";
const MENU_HELP_ID: &str = "help";
const MENU_EXIT_ID: &str = "exit";

const BALLOON_TITLE: &str = "MuscDuck keeps running";
const BALLOON_BODY: &str = "Right-click the tray icon to bring MuscDuck back or exit.";

static EMBEDDED_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

/// Explicit enabled state (avoids bare `bool` function parameters).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EnabledState {
    Enabled,
    Disabled,
}

impl From<bool> for EnabledState {
    fn from(enabled: bool) -> Self {
        if enabled {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }
}

/// Main window tabs reachable from both the top tab strip and the tray menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Tab {
    Controls,
    Sessions,
    Log,
    Help,
}

/// Actions dispatched when a tray menu item is activated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrayAction {
    Open,
    UpdateAvailable,
    ToggleEnabled,
    TestDuck,
    ShowTab(Tab),
    Exit,
}

/// Maps a `muda` [`MenuId`] to a [`TrayAction`].
pub(crate) fn parse_menu_action(id: &MenuId) -> Option<TrayAction> {
    match id.0.as_str() {
        MENU_OPEN_ID => Some(TrayAction::Open),
        MENU_UPDATE_ID => Some(TrayAction::UpdateAvailable),
        MENU_ENABLED_ID => Some(TrayAction::ToggleEnabled),
        MENU_TEST_DUCK_ID => Some(TrayAction::TestDuck),
        MENU_SESSIONS_ID => Some(TrayAction::ShowTab(Tab::Sessions)),
        MENU_LOG_ID => Some(TrayAction::ShowTab(Tab::Log)),
        MENU_HELP_ID => Some(TrayAction::ShowTab(Tab::Help)),
        MENU_EXIT_ID => Some(TrayAction::Exit),
        _ => None,
    }
}

/// Returns the uppercase status label matching `v1.0.1-beta` (`MainViewModel.StatusText`).
pub(crate) const fn status_label(state: DuckState) -> &'static str {
    match state {
        DuckState::Normal => "READY",
        DuckState::Ducking => "DUCKING",
        DuckState::Ducked => "DUCKED",
        DuckState::Holding => "HOLDING",
        DuckState::Releasing => "RELEASING",
        DuckState::Disabled => "DISABLED",
    }
}

/// Formats the tray tooltip (`"MuscDuck: STATUS"` or `"MuscDuck: STATUS (reason)"`)
/// and truncates safely so its UTF-16 length never exceeds [`MAX_TOOLTIP_UTF16`] (63 code units).
pub(crate) fn format_tray_tooltip(state: DuckState, reason: &str) -> String {
    let trimmed = reason.trim();
    let full = if trimmed.is_empty() {
        format!("MuscDuck: {}", status_label(state))
    } else {
        format!("MuscDuck: {} ({trimmed})", status_label(state))
    };

    truncate_utf16(&full, MAX_TOOLTIP_UTF16)
}

fn truncate_utf16(input: &str, max_units: usize) -> String {
    let mut out = String::new();
    let mut units = 0usize;
    for ch in input.chars() {
        let ch_units = ch.len_utf16();
        if units + ch_units > max_units {
            break;
        }
        out.push(ch);
        units += ch_units;
    }
    out
}

/// Computes a deterministic 128-bit tray GUID scoped to the executable path so
/// debug and release builds do not collide in Windows Shell's GUID cache.
pub(crate) fn tray_guid_for_path(path: &Path) -> u128 {
    let normalized = path.to_string_lossy().to_ascii_lowercase();
    let hi = fnv1a_64(
        0xcbf2_9ce4_8422_2325,
        b"muscduck.tray.hi:",
        normalized.as_bytes(),
    );
    let lo = fnv1a_64(
        0x8422_2325_cbf2_9ce4,
        b"muscduck.tray.lo:",
        normalized.as_bytes(),
    );
    (u128::from(hi) << 64) | u128::from(lo)
}

fn fnv1a_64(seed: u64, prefix: &[u8], data: &[u8]) -> u64 {
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = seed;
    for &byte in prefix.iter().chain(data.iter()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

fn current_exe_tray_guid() -> u128 {
    let path = std::env::current_exe().unwrap_or_else(|_| Path::new("muscduck.exe").to_path_buf());
    tray_guid_for_path(&path)
}

/// Decodes the embedded `MuscDuck` logo PNG into RGBA8 `(bytes, width, height)`,
/// falling back to a 16x16 `#FAAC43` amber square on any decode error.
pub(crate) fn decode_embedded_icon() -> (Vec<u8>, u32, u32) {
    decode_png_rgba(EMBEDDED_ICON_PNG).unwrap_or_else(fallback_amber_icon)
}

fn decode_png_rgba(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let buffer_size = reader.output_buffer_size()?;
    let mut raw = vec![0u8; buffer_size];
    let info = reader.next_frame(&mut raw).ok()?;
    let frame_len = info.buffer_size();

    let rgba = match info.color_type {
        png::ColorType::Rgba => {
            raw.truncate(frame_len);
            raw
        }
        png::ColorType::Rgb => {
            let frame = &raw[..frame_len];
            let mut out = Vec::with_capacity((frame.len() / 3) * 4);
            for px in frame.as_chunks::<3>().0 {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let frame = &raw[..frame_len];
            let mut out = Vec::with_capacity((frame.len() / 2) * 4);
            for px in frame.as_chunks::<2>().0 {
                out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let frame = &raw[..frame_len];
            let mut out = Vec::with_capacity(frame.len() * 4);
            for &g in frame {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::Indexed => return None,
    };

    Some((rgba, info.width, info.height))
}

fn fallback_amber_icon() -> (Vec<u8>, u32, u32) {
    const SIZE: u32 = 16;
    const PIXELS: usize = 16 * 16;
    let mut rgba = Vec::with_capacity(PIXELS * 4);
    for _ in 0..PIXELS {
        rgba.extend_from_slice(&[0xFA, 0xAC, 0x43, 0xFF]);
    }
    (rgba, SIZE, SIZE)
}

/// Owns the live Windows notification-area icon and its context menu.
///
/// Dropping `TrayController` removes the tray icon immediately with no ghost icon.
pub(crate) struct TrayController {
    tray: TrayIcon,
    enabled_item: CheckMenuItem,
    enabled_state: EnabledState,
    guid: u128,
    session_hwnd: HWND,
    balloon_shown: bool,
}

impl std::fmt::Debug for TrayController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrayController")
            .field("balloon_shown", &self.balloon_shown)
            .finish_non_exhaustive()
    }
}

impl TrayController {
    pub(crate) fn new(
        initial_enabled: EnabledState,
        initial_state: DuckState,
        initial_reason: &str,
        icon_rgba: &(Vec<u8>, u32, u32),
        session_hwnd: HWND,
    ) -> Result<Self, tray_icon::Error> {
        let (menu, enabled_item) = build_tray_menu(initial_enabled, None);

        let icon =
            Icon::from_rgba(icon_rgba.0.clone(), icon_rgba.1, icon_rgba.2).unwrap_or_else(|_| {
                let (fallback, w, h) = fallback_amber_icon();
                Icon::from_rgba(fallback, w, h).unwrap_or_else(|_| unreachable!())
            });

        let guid = current_exe_tray_guid();
        let tooltip = format_tray_tooltip(initial_state, initial_reason);

        let tray = TrayIconBuilder::new()
            .with_guid(guid)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_icon(icon)
            .with_tooltip(tooltip)
            .build()?;

        Ok(Self {
            tray,
            enabled_item,
            enabled_state: initial_enabled,
            guid,
            session_hwnd,
            balloon_shown: false,
        })
    }

    pub(crate) fn update_tooltip(&self, state: DuckState, reason: &str) {
        let tooltip = format_tray_tooltip(state, reason);
        let _ = self.tray.set_tooltip(Some(tooltip));
    }

    pub(crate) fn set_enabled(&mut self, enabled: EnabledState) {
        self.enabled_state = enabled;
        self.enabled_item
            .set_checked(enabled == EnabledState::Enabled);
    }

    pub(crate) fn set_available_update(&mut self, version: Option<&str>) {
        let (menu, enabled_item) = build_tray_menu(self.enabled_state, version);
        self.tray.set_menu(Some(Box::new(menu)));
        self.enabled_item = enabled_item;
    }

    /// Displays the one-time hide-to-tray notification balloon the first time
    /// the main window closes to the tray.
    pub(crate) fn notify_hidden_to_tray(&mut self) {
        if self.balloon_shown {
            return;
        }
        self.balloon_shown = true;

        let Ok(cb_size) = u32::try_from(size_of::<NOTIFYICONDATAW>()) else {
            return;
        };

        let (dw_info_flags, h_balloon_icon) = match load_app_balloon_icon() {
            Some(hicon) => (NIIF_USER | NIIF_LARGE_ICON, hicon),
            None => (NIIF_NONE, HICON::default()),
        };

        let mut nid = NOTIFYICONDATAW {
            cbSize: cb_size,
            hWnd: self.session_hwnd,
            uFlags: NIF_GUID | NIF_INFO,
            guidItem: GUID::from_u128(self.guid),
            dwInfoFlags: dw_info_flags,
            hBalloonIcon: h_balloon_icon,
            ..Default::default()
        };

        write_utf16_fixed(&mut nid.szInfoTitle, BALLOON_TITLE);
        write_utf16_fixed(&mut nid.szInfo, BALLOON_BODY);

        // SAFETY: `nid` is a properly sized `NOTIFYICONDATAW` with null-terminated UTF-16 buffers.
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &raw const nid) };
    }
}

fn load_app_balloon_icon() -> Option<HICON> {
    // SAFETY: passing `None` retrieves the handle of the current executable module.
    let module = unsafe { GetModuleHandleW(None) }.ok()?;
    // SAFETY: resource ID 1 is the embedded `assets/app.ico` icon; `LR_SHARED` returns a
    // system-managed shared handle that must not be destroyed by the caller.
    let handle = unsafe {
        LoadImageW(
            Some(module.into()),
            PCWSTR(ptr::without_provenance(1)),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        )
    }
    .ok()?;
    if handle.is_invalid() {
        None
    } else {
        Some(HICON(handle.0))
    }
}

fn build_tray_menu(
    enabled_state: EnabledState,
    available_version: Option<&str>,
) -> (Menu, CheckMenuItem) {
    let menu = Menu::new();
    let open_item = MenuItem::with_id(MENU_OPEN_ID, "Open MuscDuck", true, None);
    let enabled_item = CheckMenuItem::with_id(
        MENU_ENABLED_ID,
        "Auto ducking",
        true,
        enabled_state == EnabledState::Enabled,
        None,
    );
    let test_duck_item = MenuItem::with_id(MENU_TEST_DUCK_ID, "Test Duck", true, None);
    let sessions_item = MenuItem::with_id(MENU_SESSIONS_ID, "Sessions", true, None);
    let log_item = MenuItem::with_id(MENU_LOG_ID, "Log", true, None);
    let help_item = MenuItem::with_id(MENU_HELP_ID, "Help", true, None);
    let exit_item = MenuItem::with_id(MENU_EXIT_ID, "Exit MuscDuck", true, None);

    let sep1 = PredefinedMenuItem::separator();
    let sep2 = PredefinedMenuItem::separator();
    let sep3 = PredefinedMenuItem::separator();

    let _ = menu.append(&open_item);
    if let Some(version) = available_version {
        let update_item = MenuItem::with_id(
            MENU_UPDATE_ID,
            format!("Update available (v{version})"),
            true,
            None,
        );
        let _ = menu.append(&update_item);
    }
    let _ = menu.append_items(&[
        &sep1,
        &enabled_item,
        &test_duck_item,
        &sep2,
        &sessions_item,
        &log_item,
        &help_item,
        &sep3,
        &exit_item,
    ]);

    (menu, enabled_item)
}

fn write_utf16_fixed<const N: usize>(dst: &mut [u16; N], text: &str) {
    dst.fill(0);
    for (slot, unit) in dst
        .iter_mut()
        .take(N.saturating_sub(1))
        .zip(text.encode_utf16())
    {
        *slot = unit;
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use muscduck_core::DuckState;
    use tray_icon::menu::MenuId;

    use super::{
        MAX_TOOLTIP_UTF16, Tab, TrayAction, decode_embedded_icon, format_tray_tooltip,
        parse_menu_action, tray_guid_for_path,
    };

    #[test]
    fn tooltip_formats_without_and_with_reason() {
        let ready = format_tray_tooltip(DuckState::Normal, "");
        assert_eq!(ready, "MuscDuck: READY");
        assert!(
            !ready.contains('\u{2014}'),
            "tooltip must not use em-dashes"
        );
        assert_eq!(
            format_tray_tooltip(DuckState::Normal, "   "),
            "MuscDuck: READY"
        );
        let ducked = format_tray_tooltip(DuckState::Ducked, "Discord");
        assert_eq!(ducked, "MuscDuck: DUCKED (Discord)");
        assert!(
            !ducked.contains('\u{2014}'),
            "tooltip must not use em-dashes"
        );
    }

    #[test]
    fn tooltip_truncates_safely_at_63_utf16_units() {
        let long_reason = "A".repeat(100);
        let tip = format_tray_tooltip(DuckState::Ducking, &long_reason);
        assert_eq!(tip.encode_utf16().count(), MAX_TOOLTIP_UTF16);

        let emoji_reason = "\u{1F986}".repeat(40);
        let emoji_tip = format_tray_tooltip(DuckState::Ducked, &emoji_reason);
        assert!(emoji_tip.encode_utf16().count() <= MAX_TOOLTIP_UTF16);
    }

    #[test]
    fn menu_ids_map_to_expected_actions() {
        assert_eq!(
            parse_menu_action(&MenuId::new("open")),
            Some(TrayAction::Open)
        );
        assert_eq!(
            parse_menu_action(&MenuId::new("update_available")),
            Some(TrayAction::UpdateAvailable)
        );
        assert_eq!(
            parse_menu_action(&MenuId::new("enabled")),
            Some(TrayAction::ToggleEnabled)
        );
        assert_eq!(
            parse_menu_action(&MenuId::new("test_duck")),
            Some(TrayAction::TestDuck)
        );
        assert_eq!(
            parse_menu_action(&MenuId::new("sessions")),
            Some(TrayAction::ShowTab(Tab::Sessions))
        );
        assert_eq!(
            parse_menu_action(&MenuId::new("log")),
            Some(TrayAction::ShowTab(Tab::Log))
        );
        assert_eq!(
            parse_menu_action(&MenuId::new("help")),
            Some(TrayAction::ShowTab(Tab::Help))
        );
        assert_eq!(
            parse_menu_action(&MenuId::new("exit")),
            Some(TrayAction::Exit)
        );
        assert_eq!(parse_menu_action(&MenuId::new("unknown")), None);
    }

    #[test]
    fn tray_guid_is_deterministic_and_distinct_per_exe_path() {
        let debug = Path::new(r"C:\repo\target\debug\muscduck.exe");
        let release = Path::new(r"C:\repo\target\release\muscduck.exe");
        assert_eq!(tray_guid_for_path(debug), tray_guid_for_path(debug));
        assert_ne!(tray_guid_for_path(debug), tray_guid_for_path(release));
    }

    #[test]
    fn embedded_icon_decodes_to_valid_rgba() {
        let (rgba, width, height) = decode_embedded_icon();
        assert!(width > 0 && height > 0, "icon dimensions must be non-zero");
        assert!(
            width <= 256 && height <= 256,
            "embedded icon should stay compact (<=256x256) to avoid multi-MiB RGBA buffers"
        );
        assert_eq!(
            rgba.len(),
            usize::try_from(width * height * 4).expect("size fits usize"),
            "RGBA buffer must match width * height * 4"
        );
    }
}
