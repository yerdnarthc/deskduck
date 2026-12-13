//! Cached Win32 `.exe` icon extraction into RGBA `iced` image handles with
//! strict RAII GDI cleanup (`DestroyIcon`, `DeleteObject`, `ReleaseDC`).

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use iced::widget::image;
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, HBITMAP, HDC, HGDIOBJ, ReleaseDC,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON, SHGetFileInfoW};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};
use windows::core::PCWSTR;

/// Caches extracted `.exe` icons (including negative `None` lookups) by lowercased path.
#[derive(Debug, Default)]
pub(crate) struct AppIconCache {
    entries: HashMap<String, Option<image::Handle>>,
}

impl AppIconCache {
    /// Returns the cached icon for `exe_path`, extracting and caching the result on first sight.
    pub(crate) fn get_or_load(&mut self, exe_path: &Path) -> Option<image::Handle> {
        let key = exe_path.to_string_lossy().to_ascii_lowercase();
        if key.trim().is_empty() {
            return None;
        }
        if let Some(cached) = self.entries.get(&key) {
            return cached.clone();
        }
        let handle = extract_exe_icon(exe_path);
        self.entries.insert(key, handle.clone());
        handle
    }

    /// Returns an already-cached icon without performing any Win32 I/O.
    pub(crate) fn get(&self, exe_path: &Path) -> Option<image::Handle> {
        let key = exe_path.to_string_lossy().to_ascii_lowercase();
        self.entries.get(&key).and_then(Clone::clone)
    }

    /// Prunes cached icons whose executable paths are no longer in `active`.
    pub(crate) fn retain_paths<'a>(&mut self, active: impl IntoIterator<Item = &'a Path>) {
        let keep: HashSet<String> = active
            .into_iter()
            .map(|p| p.to_string_lossy().to_ascii_lowercase())
            .collect();
        self.entries.retain(|key, _| keep.contains(key));
    }
}

/// Extracts the small shell icon for `exe_path` as an RGBA `iced::widget::image::Handle`.
///
/// Every Win32 handle (`HICON`, `HBITMAP`, `HDC`) is wrapped in an RAII drop guard
/// so all GDI/USER resources are released on every return path.
pub(crate) fn extract_exe_icon(exe_path: &Path) -> Option<image::Handle> {
    // MSDN requires COM initialization on the calling thread prior to `SHGetFileInfoW`.
    let _com = ComGuard::enter()?;
    let wide_path = encode_wide_null(exe_path.as_os_str());
    let mut file_info = SHFILEINFOW::default();
    let cb_file_info = u32::try_from(size_of::<SHFILEINFOW>()).ok()?;

    // SAFETY: `wide_path` is null-terminated UTF-16 and `file_info` is a valid out-pointer
    // of size `cb_file_info`.
    let result = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide_path.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&raw mut file_info),
            cb_file_info,
            SHGFI_ICON | SHGFI_SMALLICON,
        )
    };
    if result == 0 || file_info.hIcon.0.is_null() {
        return None;
    }
    let icon = OwnedIcon(file_info.hIcon);

    let mut icon_info = ICONINFO::default();
    // SAFETY: `icon.0` is a valid `HICON` returned by `SHGetFileInfoW`, and `icon_info`
    // is a valid out-pointer.
    let got_info = unsafe { GetIconInfo(icon.0, &raw mut icon_info) };
    if got_info.is_err() {
        return None;
    }
    let color_bmp = OwnedBitmap::new(icon_info.hbmColor);
    let _mask_bmp = OwnedBitmap::new(icon_info.hbmMask);

    let hbm_color = color_bmp.handle()?;
    let (width, height) = bitmap_dimensions(hbm_color)?;
    let pixel_count = usize::try_from(width)
        .ok()?
        .checked_mul(usize::try_from(height).ok()?)?;
    let byte_len = pixel_count.checked_mul(4)?;

    let screen_dc = OwnedScreenDc::acquire()?;

    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).ok()?,
            biWidth: i32::try_from(width).ok()?,
            biHeight: -i32::try_from(height).ok()?, // top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut bgra = vec![0u8; byte_len];
    // SAFETY: `screen_dc.0` is a valid screen DC, `hbm_color` is a valid `HBITMAP` not
    // selected into any DC, `bgra` has capacity for `width * height * 4` bytes, and
    // `bmi` describes a 32-bit top-down `BI_RGB` DIB of those exact dimensions.
    let scan_lines = unsafe {
        GetDIBits(
            screen_dc.0,
            hbm_color,
            0,
            height,
            Some(bgra.as_mut_ptr().cast()),
            &raw mut bmi,
            DIB_RGB_COLORS,
        )
    };
    if scan_lines == 0 {
        return None;
    }

    let rgba = bgra_to_rgba(&bgra);
    Some(image::Handle::from_rgba(width, height, rgba))
}

fn bitmap_dimensions(hbm: HBITMAP) -> Option<(u32, u32)> {
    let mut bmp = BITMAP::default();
    let cb = i32::try_from(size_of::<BITMAP>()).ok()?;
    // SAFETY: `hbm` is a valid `HBITMAP` and `bmp` is a valid `BITMAP` buffer of `cb` bytes.
    let bytes_written = unsafe { GetObjectW(HGDIOBJ(hbm.0), cb, Some((&raw mut bmp).cast())) };
    if bytes_written == 0 || bmp.bmWidth <= 0 || bmp.bmHeight <= 0 {
        return None;
    }
    let width = u32::try_from(bmp.bmWidth).ok()?;
    let height = u32::try_from(bmp.bmHeight).ok()?;
    Some((width, height))
}

/// Converts a 32-bit BGRA pixel buffer to RGBA8, promoting fully-zero alpha
/// (legacy 1bpp-mask icons) to opaque so they remain visible.
pub(crate) fn bgra_to_rgba(bgra: &[u8]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(bgra.len());
    let pixels = bgra.as_chunks::<4>().0;
    let has_any_alpha = pixels.iter().any(|px| px[3] != 0);

    for px in pixels {
        let alpha = if has_any_alpha {
            px[3]
        } else if px[0] != 0 || px[1] != 0 || px[2] != 0 {
            255
        } else {
            0
        };
        rgba.extend_from_slice(&[px[2], px[1], px[0], alpha]);
    }
    rgba
}

fn encode_wide_null(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn enter() -> Option<Self> {
        // SAFETY: `CoInitializeEx` with `None` and `COINIT_APARTMENTTHREADED` is safe
        // to call on any thread; `S_OK`/`S_FALSE` must be balanced with `CoUninitialize`,
        // while `RPC_E_CHANGED_MODE` means COM is already initialized on this thread.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if hr.is_ok() {
            Some(Self {
                should_uninit: true,
            })
        } else if hr == RPC_E_CHANGED_MODE {
            Some(Self {
                should_uninit: false,
            })
        } else {
            None
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            // SAFETY: Balances the successful `CoInitializeEx` call on this same thread.
            unsafe { CoUninitialize() };
        }
    }
}

struct OwnedIcon(HICON);

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            // SAFETY: `self.0` is an owned `HICON` returned by `SHGetFileInfoW`.
            let _ = unsafe { DestroyIcon(self.0) };
        }
    }
}

struct OwnedBitmap(Option<HBITMAP>);

impl OwnedBitmap {
    fn new(handle: HBITMAP) -> Self {
        if handle.0.is_null() {
            Self(None)
        } else {
            Self(Some(handle))
        }
    }

    fn handle(&self) -> Option<HBITMAP> {
        self.0
    }
}

impl Drop for OwnedBitmap {
    fn drop(&mut self) {
        if let Some(hbm) = self.0.take() {
            // SAFETY: `hbm` is an owned `HBITMAP` returned by `GetIconInfo`.
            let _ = unsafe { DeleteObject(HGDIOBJ(hbm.0)) };
        }
    }
}

struct OwnedScreenDc(HDC);

impl OwnedScreenDc {
    fn acquire() -> Option<Self> {
        // SAFETY: Passing `None` acquires the display device context for the entire screen.
        let hdc = unsafe { GetDC(None) };
        if hdc.0.is_null() {
            None
        } else {
            Some(Self(hdc))
        }
    }
}

impl Drop for OwnedScreenDc {
    fn drop(&mut self) {
        // SAFETY: `self.0` was acquired via `GetDC(None)` and must be released with `ReleaseDC`.
        let _ = unsafe { ReleaseDC(None, self.0) };
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::{Mutex, PoisonError};

    use windows::Win32::System::Threading::{GR_GDIOBJECTS, GetCurrentProcess, GetGuiResources};

    use super::{AppIconCache, bgra_to_rgba, extract_exe_icon};

    // Serialize Win32 SHGetFileInfoW / process-wide GR_GDIOBJECTS tests across parallel test threads.
    static SHELL_ICON_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn icon_cache_handles_empty_case_insensitive_and_negative_lookups() {
        let _guard = SHELL_ICON_TEST_LOCK
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut cache = AppIconCache::default();
        assert!(
            cache.get_or_load(Path::new("   ")).is_none(),
            "blank path should be rejected"
        );
        assert!(cache.entries.is_empty(), "blank path should not be cached");

        let missing = Path::new("C:\\NonExistent\\DeskDuckMissingApp.exe");
        assert!(
            cache.get_or_load(missing).is_none(),
            "missing exe should return None"
        );
        assert!(
            cache
                .entries
                .contains_key("c:\\nonexistent\\deskduckmissingapp.exe"),
            "missing exe should be negative-cached under lowercased key"
        );

        let exe = std::env::current_exe().expect("current_exe should resolve");
        let upper = Path::new(&exe.to_string_lossy().to_ascii_uppercase()).to_path_buf();
        assert!(
            cache.get_or_load(&exe).is_some(),
            "current test binary should extract an icon"
        );
        assert!(
            cache.get(&upper).is_some(),
            "cache lookup should be case-insensitive"
        );
    }

    #[test]
    fn bgra_to_rgba_swaps_red_and_blue_channels() {
        let bgra = [0x10, 0x20, 0x30, 0xFF, 0xAA, 0xBB, 0xCC, 0x80];
        let rgba = bgra_to_rgba(&bgra);
        assert_eq!(
            rgba,
            vec![0x30, 0x20, 0x10, 0xFF, 0xCC, 0xBB, 0xAA, 0x80],
            "B and R channels must be swapped while preserving G and A"
        );
    }

    #[test]
    fn bgra_to_rgba_promotes_zero_alpha_legacy_pixels() {
        let bgra = [0x43, 0xAC, 0xFA, 0x00, 0x00, 0x00, 0x00, 0x00];
        let rgba = bgra_to_rgba(&bgra);
        assert_eq!(
            rgba,
            vec![0xFA, 0xAC, 0x43, 0xFF, 0x00, 0x00, 0x00, 0x00],
            "non-black pixels in a zero-alpha icon should become opaque"
        );
    }

    #[test]
    fn extract_exe_icon_does_not_leak_gdi_handles() {
        let _guard = SHELL_ICON_TEST_LOCK
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let exe = std::env::current_exe().expect("current_exe should resolve");
        // Warm up any one-time shell/GDI initialization.
        let _ = extract_exe_icon(&exe);

        // SAFETY: `GetCurrentProcess` returns a pseudo-handle valid for `GetGuiResources`.
        let process = unsafe { GetCurrentProcess() };
        // SAFETY: `process` is the current process pseudo-handle.
        let before = unsafe { GetGuiResources(process, GR_GDIOBJECTS) };

        for _ in 0..50 {
            let icon = extract_exe_icon(&exe);
            assert!(icon.is_some(), "current test binary should yield an icon");
        }

        // SAFETY: `process` is the current process pseudo-handle.
        let after = unsafe { GetGuiResources(process, GR_GDIOBJECTS) };
        assert!(
            after <= before + 2,
            "GDI handle count grew after 50 icon extractions: before={before}, after={after}"
        );
    }

    #[test]
    fn retain_paths_prunes_departed_entries_case_insensitively() {
        let mut cache = AppIconCache::default();
        cache
            .entries
            .insert("c:\\apps\\spotify.exe".to_owned(), None);
        cache
            .entries
            .insert("c:\\apps\\discord.exe".to_owned(), None);

        cache.retain_paths([Path::new("C:\\Apps\\SPOTIFY.EXE")]);

        assert!(
            cache.entries.contains_key("c:\\apps\\spotify.exe"),
            "active path must be retained regardless of casing"
        );
        assert!(
            !cache.entries.contains_key("c:\\apps\\discord.exe"),
            "departed path must be evicted from icon cache"
        );
    }
}
