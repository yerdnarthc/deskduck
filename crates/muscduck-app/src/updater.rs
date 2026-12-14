//! Background and on-demand GitHub Releases update discovery over `WinHTTP`.

use std::ffi::c_void;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{RecvTimeoutError, Sender};
use iced::futures::channel::mpsc::UnboundedSender;
use muscduck_core::{
    INNO_APP_UNINSTALL_SUBKEY, InstallMode, UpdateChannel, UpdateManifest, channel_for_version,
    detect_install_mode_from_locations, is_newer_release, select_manifest_asset_url,
    verify_file_sha256,
};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
    WINHTTP_FLAG_SECURE, WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_ETAG,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpAddRequestHeaders,
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts,
};
use windows::Win32::Security::WinTrust::{
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
    WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    WinVerifyTrust,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

use crate::app::DaemonEvent;

pub(crate) const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

const INNO_SILENT_ARGS: &[&str] = &["/SILENT", "/CLOSEAPPLICATIONS", "/RESTARTAPPLICATIONS"];

/// Deferred portable relaunch executed in `main` after audio shutdown and single-instance release.
#[derive(Debug, Clone)]
pub(crate) enum PendingLaunch {
    Portable {
        exe_path: PathBuf,
        release_url: String,
    },
}

const STABLE_MANIFEST_URL: &str =
    "https://github.com/yerdnarthc/muscduck/releases/latest/download/update-manifest.json";
const RELEASES_API_URL: &str =
    "https://api.github.com/repos/yerdnarthc/muscduck/releases?per_page=5";
const INITIAL_CHECK_DELAY: Duration = Duration::from_secs(15);
const BACKGROUND_CHECK_INTERVAL: Duration = Duration::from_hours(24);
const MAX_RESPONSE_BYTES: usize = 512 * 1024;
const MAX_DOWNLOAD_BYTES: u64 = 128 * 1024 * 1024;
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(100);

/// Whether automatic background update checks are enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AutoCheckState {
    Enabled,
    Disabled,
}

impl From<bool> for AutoCheckState {
    fn from(enabled: bool) -> Self {
        if enabled {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }
}

/// Whether an update check was triggered by the background schedule or manually by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CheckSource {
    Background,
    Manual,
}

/// Update check outcome sent from the background updater thread to the UI loop.
#[derive(Debug, Clone)]
pub(crate) enum UpdateEvent {
    Available {
        manifest: Box<UpdateManifest>,
        source: CheckSource,
    },
    UpToDate {
        source: CheckSource,
    },
    Failed {
        user_message: String,
        detail: String,
        source: CheckSource,
    },
    DownloadProgress {
        downloaded: u64,
        total: Option<u64>,
    },
    DownloadVerifying,
    DownloadReady {
        path: PathBuf,
        version: String,
        mode: InstallMode,
    },
    DownloadFailed {
        user_message: String,
        detail: String,
    },
}

/// Result of attempting to start an update download.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DownloadStart {
    Started,
    AlreadyInProgress,
}

enum UpdateCommand {
    CheckNow,
    SetAutoCheck(AutoCheckState),
    Shutdown,
}

/// Handle to the single background update-checking worker thread.
#[derive(Debug)]
pub(crate) struct UpdateChecker {
    tx: Sender<UpdateCommand>,
    daemon_tx: UnboundedSender<DaemonEvent>,
    downloading: Arc<AtomicBool>,
}

impl UpdateChecker {
    pub(crate) fn spawn(
        initial_state: AutoCheckState,
        daemon_tx: UnboundedSender<DaemonEvent>,
    ) -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        let worker_tx = daemon_tx.clone();
        let _ = thread::Builder::new()
            .name("muscduck-updater".to_owned())
            .spawn(move || run_worker(initial_state, &rx, &worker_tx));
        Self {
            tx,
            daemon_tx,
            downloading: Arc::new(AtomicBool::new(false)),
        }
    }

    pub(crate) fn set_auto_check(&self, state: AutoCheckState) {
        let _ = self.tx.send(UpdateCommand::SetAutoCheck(state));
    }

    pub(crate) fn check_now(&self) {
        let _ = self.tx.send(UpdateCommand::CheckNow);
    }

    pub(crate) fn start_download(&self, manifest: UpdateManifest) -> DownloadStart {
        if self
            .downloading
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return DownloadStart::AlreadyInProgress;
        }
        let downloading = Arc::clone(&self.downloading);
        let daemon_tx = self.daemon_tx.clone();
        let spawn_result = thread::Builder::new()
            .name("muscduck-download".to_owned())
            .spawn(move || {
                struct DownloadGuard(Arc<AtomicBool>);
                impl Drop for DownloadGuard {
                    fn drop(&mut self) {
                        self.0.store(false, Ordering::Release);
                    }
                }
                let _guard = DownloadGuard(downloading);
                run_download_and_verify(&manifest, &daemon_tx);
            });
        if spawn_result.is_err() {
            self.downloading.store(false, Ordering::Release);
            let _ =
                self.daemon_tx
                    .unbounded_send(DaemonEvent::Update(UpdateEvent::DownloadFailed {
                        user_message: "Could not start update download.".to_owned(),
                        detail: "failed to spawn muscduck-download thread".to_owned(),
                    }));
        }
        DownloadStart::Started
    }

    pub(crate) fn shutdown(&self) {
        let _ = self.tx.send(UpdateCommand::Shutdown);
    }
}

fn run_worker(
    initial_state: AutoCheckState,
    rx: &crossbeam_channel::Receiver<UpdateCommand>,
    daemon_tx: &UnboundedSender<DaemonEvent>,
) {
    let mut auto_check = initial_state;
    let mut next_background_check = match auto_check {
        AutoCheckState::Enabled => Some(Instant::now() + INITIAL_CHECK_DELAY),
        AutoCheckState::Disabled => None,
    };
    let mut last_background_check: Option<Instant> = None;
    let mut cached_etag: Option<String> = None;
    let mut last_available: Option<UpdateManifest> = None;

    loop {
        let cmd = if let Some(deadline) = next_background_check {
            let wait = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(wait) {
                Ok(cmd) => Some(cmd),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match rx.recv() {
                Ok(cmd) => Some(cmd),
                Err(_) => break,
            }
        };

        match cmd {
            Some(UpdateCommand::Shutdown) => break,
            Some(UpdateCommand::SetAutoCheck(state)) => {
                auto_check = state;
                next_background_check = match auto_check {
                    AutoCheckState::Disabled => None,
                    AutoCheckState::Enabled => {
                        let now = Instant::now();
                        Some(match last_background_check {
                            Some(prev) => prev + BACKGROUND_CHECK_INTERVAL,
                            None => now + INITIAL_CHECK_DELAY,
                        })
                    }
                };
            }
            Some(UpdateCommand::CheckNow) => {
                execute_check(
                    CheckSource::Manual,
                    &mut cached_etag,
                    &mut last_available,
                    daemon_tx,
                );
            }
            None => {
                // Scheduled background check fired.
                if auto_check == AutoCheckState::Enabled {
                    execute_check(
                        CheckSource::Background,
                        &mut cached_etag,
                        &mut last_available,
                        daemon_tx,
                    );
                    let now = Instant::now();
                    last_background_check = Some(now);
                    next_background_check = Some(now + BACKGROUND_CHECK_INTERVAL);
                } else {
                    next_background_check = None;
                }
            }
        }
    }
}

fn execute_check(
    source: CheckSource,
    cached_etag: &mut Option<String>,
    last_available: &mut Option<UpdateManifest>,
    daemon_tx: &UnboundedSender<DaemonEvent>,
) {
    match check_for_update(CURRENT_VERSION, cached_etag.as_deref()) {
        Ok(UpdateCheckOutcome::Available { manifest, etag }) => {
            if etag.is_some() {
                *cached_etag = etag;
            }
            *last_available = Some((*manifest).clone());
            let _ = daemon_tx.unbounded_send(DaemonEvent::Update(UpdateEvent::Available {
                manifest,
                source,
            }));
        }
        Ok(UpdateCheckOutcome::UpToDate { etag }) => {
            if etag.is_some() {
                *cached_etag = etag;
            }
            *last_available = None;
            let _ = daemon_tx.unbounded_send(DaemonEvent::Update(UpdateEvent::UpToDate { source }));
        }
        Ok(UpdateCheckOutcome::NotModified) => {
            if source == CheckSource::Manual {
                let event = if let Some(manifest) = last_available.clone() {
                    UpdateEvent::Available {
                        manifest: Box::new(manifest),
                        source,
                    }
                } else {
                    UpdateEvent::UpToDate { source }
                };
                let _ = daemon_tx.unbounded_send(DaemonEvent::Update(event));
            }
        }
        Err(detail) => {
            let user_message = user_facing_check_error(&detail).to_owned();
            let _ = daemon_tx.unbounded_send(DaemonEvent::Update(UpdateEvent::Failed {
                user_message,
                detail,
                source,
            }));
        }
    }
}

enum UpdateCheckOutcome {
    Available {
        manifest: Box<UpdateManifest>,
        etag: Option<String>,
    },
    UpToDate {
        etag: Option<String>,
    },
    NotModified,
}

fn check_for_update(
    current_version: &str,
    cached_etag: Option<&str>,
) -> Result<UpdateCheckOutcome, String> {
    let channel = channel_for_version(current_version).map_err(|err| err.to_string())?;
    let user_agent = format!("MuscDuck/{current_version}");

    match channel {
        UpdateChannel::Stable => {
            let resp = http_get(STABLE_MANIFEST_URL, &user_agent, &[])?;
            if resp.status != 200 {
                return Err(format!("unexpected HTTP status {}", resp.status));
            }
            let body = String::from_utf8(resp.body)
                .map_err(|err| format!("manifest is not valid UTF-8: {err}"))?;
            let manifest = UpdateManifest::from_json(&body).map_err(|err| err.to_string())?;
            if is_newer_release(current_version, &manifest).map_err(|err| err.to_string())? {
                Ok(UpdateCheckOutcome::Available {
                    manifest: Box::new(manifest),
                    etag: None,
                })
            } else {
                Ok(UpdateCheckOutcome::UpToDate { etag: None })
            }
        }
        UpdateChannel::Prerelease => {
            let mut headers = vec![("Accept", "application/vnd.github+json")];
            if let Some(etag) = cached_etag {
                headers.push(("If-None-Match", etag));
            }
            let list_resp = http_get(RELEASES_API_URL, &user_agent, &headers)?;
            if list_resp.status == 304 {
                return Ok(UpdateCheckOutcome::NotModified);
            }
            if list_resp.status != 200 {
                return Err(format!(
                    "unexpected GitHub API HTTP status {}",
                    list_resp.status
                ));
            }
            let list_body = String::from_utf8(list_resp.body)
                .map_err(|err| format!("releases response is not valid UTF-8: {err}"))?;
            let Some(manifest_url) =
                select_manifest_asset_url(&list_body).map_err(|err| err.to_string())?
            else {
                return Ok(UpdateCheckOutcome::UpToDate {
                    etag: list_resp.etag,
                });
            };
            let manifest_resp = http_get(&manifest_url, &user_agent, &[])?;
            if manifest_resp.status != 200 {
                return Err(format!(
                    "unexpected manifest HTTP status {}",
                    manifest_resp.status
                ));
            }
            let manifest_body = String::from_utf8(manifest_resp.body)
                .map_err(|err| format!("manifest is not valid UTF-8: {err}"))?;
            let manifest =
                UpdateManifest::from_json(&manifest_body).map_err(|err| err.to_string())?;
            if is_newer_release(current_version, &manifest).map_err(|err| err.to_string())? {
                Ok(UpdateCheckOutcome::Available {
                    manifest: Box::new(manifest),
                    etag: list_resp.etag,
                })
            } else {
                Ok(UpdateCheckOutcome::UpToDate {
                    etag: list_resp.etag,
                })
            }
        }
    }
}

/// Opens an `https://` URL in the user's default Windows browser via `ShellExecuteW`.
pub(crate) fn open_url_in_browser(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") || url.contains('\0') {
        return Err("refused to open non-HTTPS URL".to_owned());
    }
    let wide = to_wide_nul(url);
    // SAFETY: `wide` is NUL-terminated UTF-16 and lives for the duration of `ShellExecuteW`.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0.addr() > 32 {
        Ok(())
    } else {
        Err(format!("failed to open browser (code {})", result.0.addr()))
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedHttpsUrl {
    host: String,
    port: u16,
    path_and_query: String,
}

fn parse_https_url(url: &str) -> Result<ParsedHttpsUrl, String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "URL must use https://".to_owned())?;
    if rest.is_empty() || rest.chars().any(char::is_control) {
        return Err("URL contains invalid characters".to_owned());
    }
    let (authority, path_and_query) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => {
            let parsed_port = p
                .parse::<u16>()
                .map_err(|err| format!("invalid port in URL: {err}"))?;
            (h, parsed_port)
        }
        None => (authority, 443),
    };
    if host.is_empty() {
        return Err("URL host is empty".to_owned());
    }
    Ok(ParsedHttpsUrl {
        host: host.to_owned(),
        port,
        path_and_query: path_and_query.to_owned(),
    })
}

struct HttpResponse {
    status: u16,
    body: Vec<u8>,
    etag: Option<String>,
}

struct WinHttpHandle(*mut c_void);

impl WinHttpHandle {
    fn new(raw: *mut c_void, context: &str) -> Result<Self, String> {
        if raw.is_null() {
            Err(format!(
                "{context}: {}",
                windows::core::Error::from_thread().message()
            ))
        } else {
            Ok(Self(raw))
        }
    }

    const fn as_raw(&self) -> *mut c_void {
        self.0
    }
}

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` is a valid WinHTTP handle owned exclusively by this wrapper.
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

fn to_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn http_get(
    url: &str,
    user_agent: &str,
    extra_headers: &[(&str, &str)],
) -> Result<HttpResponse, String> {
    let parsed = parse_https_url(url)?;
    let ua_wide = to_wide_nul(user_agent);
    let host_wide = to_wide_nul(&parsed.host);
    let path_wide = to_wide_nul(&parsed.path_and_query);

    // SAFETY: `ua_wide` is NUL-terminated UTF-16; all other pointers are null as documented.
    let session_raw = unsafe {
        WinHttpOpen(
            PCWSTR(ua_wide.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    };
    let session = WinHttpHandle::new(session_raw, "WinHttpOpen")?;

    // SAFETY: `session` is a valid open WinHTTP session handle.
    unsafe { WinHttpSetTimeouts(session.as_raw(), 10_000, 10_000, 15_000, 15_000) }
        .map_err(|err| format!("WinHttpSetTimeouts: {err}"))?;

    // SAFETY: `session` is valid and `host_wide` is NUL-terminated UTF-16.
    let connect_raw =
        unsafe { WinHttpConnect(session.as_raw(), PCWSTR(host_wide.as_ptr()), parsed.port, 0) };
    let connect = WinHttpHandle::new(connect_raw, "WinHttpConnect")?;

    // SAFETY: `connect` is valid; `path_wide` and `"GET"` are NUL-terminated UTF-16.
    let request_raw = unsafe {
        WinHttpOpenRequest(
            connect.as_raw(),
            w!("GET"),
            PCWSTR(path_wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    };
    let request = WinHttpHandle::new(request_raw, "WinHttpOpenRequest")?;

    for (name, value) in extra_headers {
        let header_line: Vec<u16> = format!("{name}: {value}\r\n").encode_utf16().collect();
        // SAFETY: `request` is a valid WinHTTP request handle and `header_line` is valid UTF-16.
        unsafe {
            WinHttpAddRequestHeaders(
                request.as_raw(),
                &header_line,
                WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
            )
        }
        .map_err(|err| format!("WinHttpAddRequestHeaders: {err}"))?;
    }

    // SAFETY: `request` is a valid WinHTTP request handle with no optional request body.
    unsafe { WinHttpSendRequest(request.as_raw(), None, None, 0, 0, 0) }
        .map_err(|err| format!("WinHttpSendRequest: {err}"))?;

    // SAFETY: `request` was sent successfully and awaits response headers.
    unsafe { WinHttpReceiveResponse(request.as_raw(), ptr::null_mut()) }
        .map_err(|err| format!("WinHttpReceiveResponse: {err}"))?;

    let status = query_status_code(&request)?;
    let etag = query_etag(&request);

    if status == 304 {
        return Ok(HttpResponse {
            status,
            body: Vec::new(),
            etag,
        });
    }

    let body = read_response_body(&request)?;
    Ok(HttpResponse { status, body, etag })
}

fn query_status_code(request: &WinHttpHandle) -> Result<u16, String> {
    let mut status_code: u32 = 0;
    let mut size = u32::try_from(std::mem::size_of::<u32>())
        .map_err(|err| format!("status size overflow: {err}"))?;
    // SAFETY: `status_code` is a valid writable `u32` buffer matching `size`.
    unsafe {
        WinHttpQueryHeaders(
            request.as_raw(),
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(ptr::from_mut(&mut status_code).cast::<c_void>()),
            &raw mut size,
            ptr::null_mut(),
        )
    }
    .map_err(|err| format!("WinHttpQueryHeaders(status): {err}"))?;
    u16::try_from(status_code).map_err(|err| format!("invalid HTTP status {status_code}: {err}"))
}

fn query_etag(request: &WinHttpHandle) -> Option<String> {
    let mut size: u32 = 0;
    // SAFETY: passing `None` buffer queries required byte length for the ETag header.
    let _ = unsafe {
        WinHttpQueryHeaders(
            request.as_raw(),
            WINHTTP_QUERY_ETAG,
            PCWSTR::null(),
            None,
            &raw mut size,
            ptr::null_mut(),
        )
    };
    if size == 0 {
        return None;
    }
    let byte_len = usize::try_from(size).ok()?;
    let mut buf = vec![0u16; byte_len.div_ceil(2)];
    // SAFETY: `buf` has at least `size` bytes of writable memory.
    let ok = unsafe {
        WinHttpQueryHeaders(
            request.as_raw(),
            WINHTTP_QUERY_ETAG,
            PCWSTR::null(),
            Some(buf.as_mut_ptr().cast::<c_void>()),
            &raw mut size,
            ptr::null_mut(),
        )
    };
    if ok.is_err() {
        return None;
    }
    let written_units = usize::try_from(size).ok()? / 2;
    let slice = buf.get(..written_units).unwrap_or(&buf);
    let trimmed = slice.strip_suffix(&[0]).unwrap_or(slice);
    let value = String::from_utf16_lossy(trimmed).trim().to_owned();
    if value.is_empty() { None } else { Some(value) }
}

fn read_response_body(request: &WinHttpHandle) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    loop {
        let mut available: u32 = 0;
        // SAFETY: `request` is a valid WinHTTP request handle with response headers received.
        unsafe { WinHttpQueryDataAvailable(request.as_raw(), &raw mut available) }
            .map_err(|err| format!("WinHttpQueryDataAvailable: {err}"))?;
        if available == 0 {
            break;
        }
        let avail_usize =
            usize::try_from(available).map_err(|err| format!("response size overflow: {err}"))?;
        if body.len().saturating_add(avail_usize) > MAX_RESPONSE_BYTES {
            return Err("update response exceeded size limit".to_owned());
        }
        let mut chunk = vec![0u8; avail_usize];
        let mut bytes_read: u32 = 0;
        // SAFETY: `chunk` has `available` writable bytes.
        unsafe {
            WinHttpReadData(
                request.as_raw(),
                chunk.as_mut_ptr().cast::<c_void>(),
                available,
                &raw mut bytes_read,
            )
        }
        .map_err(|err| format!("WinHttpReadData: {err}"))?;
        let read_usize = usize::try_from(bytes_read)
            .map_err(|err| format!("read count overflow: {err}"))?
            .min(chunk.len());
        if read_usize == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read_usize]);
    }
    Ok(body)
}

fn run_download_and_verify(manifest: &UpdateManifest, daemon_tx: &UnboundedSender<DaemonEvent>) {
    let mode = detect_current_install_mode();
    let asset = manifest.asset_for_mode(mode);
    let dest = match update_temp_path(&std::env::temp_dir(), &manifest.version) {
        Ok(path) => path,
        Err(detail) => {
            let _ = daemon_tx.unbounded_send(DaemonEvent::Update(UpdateEvent::DownloadFailed {
                user_message: "Update version is invalid.".to_owned(),
                detail,
            }));
            return;
        }
    };

    let user_agent = format!("MuscDuck/{CURRENT_VERSION}");
    if let Err(detail) =
        http_download_to_file(&asset.url, &user_agent, &dest, |downloaded, total| {
            let _ = daemon_tx.unbounded_send(DaemonEvent::Update(UpdateEvent::DownloadProgress {
                downloaded,
                total,
            }));
        })
    {
        let _ = fs::remove_file(&dest);
        let user_message = user_facing_download_error(&detail).to_owned();
        let _ = daemon_tx.unbounded_send(DaemonEvent::Update(UpdateEvent::DownloadFailed {
            user_message,
            detail,
        }));
        return;
    }

    let _ = daemon_tx.unbounded_send(DaemonEvent::Update(UpdateEvent::DownloadVerifying));

    if let Err(err) = verify_file_sha256(&dest, &asset.sha256) {
        let _ = fs::remove_file(&dest);
        let _ = daemon_tx.unbounded_send(DaemonEvent::Update(UpdateEvent::DownloadFailed {
            user_message: "Downloaded update failed integrity check.".to_owned(),
            detail: err.to_string(),
        }));
        return;
    }

    if current_exe_signature_state() == SignatureCheck::Signed
        && let Err(code) = verify_authenticode(&dest)
    {
        let _ = fs::remove_file(&dest);
        let _ = daemon_tx.unbounded_send(DaemonEvent::Update(UpdateEvent::DownloadFailed {
            user_message: "Downloaded update failed signature verification.".to_owned(),
            detail: format!("WinVerifyTrust failed (0x{code:08X})"),
        }));
        return;
    }

    let _ = daemon_tx.unbounded_send(DaemonEvent::Update(UpdateEvent::DownloadReady {
        path: dest,
        version: manifest.version.clone(),
        mode,
    }));
}

pub(crate) fn update_temp_path(temp_dir: &Path, version: &str) -> Result<PathBuf, String> {
    let trimmed = version.trim();
    if trimmed.is_empty()
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
        || trimmed.contains("..")
    {
        return Err(format!("unsafe update version '{version}'"));
    }
    Ok(temp_dir.join(format!("MuscDuck-update-{trimmed}.exe")))
}

struct RegKeyHandle(HKEY);

impl Drop for RegKeyHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is an open registry key handle owned exclusively by this guard.
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }
}

fn read_registry_string(root: HKEY, subkey: &str, value_name: &str) -> Option<String> {
    let subkey_wide = to_wide_nul(subkey);
    let value_wide = to_wide_nul(value_name);
    let mut raw_key = HKEY::default();
    // SAFETY: `subkey_wide` is NUL-terminated UTF-16 and `raw_key` is a valid out-pointer.
    let opened = unsafe {
        RegOpenKeyExW(
            root,
            PCWSTR(subkey_wide.as_ptr()),
            Some(0),
            KEY_READ,
            &raw mut raw_key,
        )
    };
    if opened.is_err() {
        return None;
    }
    let key = RegKeyHandle(raw_key);

    let mut reg_type = REG_VALUE_TYPE::default();
    let mut byte_len: u32 = 0;
    // SAFETY: passing `None` queries the required buffer size for the registry value.
    let queried = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(value_wide.as_ptr()),
            None,
            Some(&raw mut reg_type),
            None,
            Some(&raw mut byte_len),
        )
    };
    if queried.is_err() || byte_len == 0 || (reg_type != REG_SZ && reg_type != REG_EXPAND_SZ) {
        return None;
    }

    let len_usize = usize::try_from(byte_len).ok()?;
    let mut buf = vec![0u16; len_usize.div_ceil(2)];
    // SAFETY: `buf` has at least `byte_len` writable bytes.
    let read = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(value_wide.as_ptr()),
            None,
            Some(&raw mut reg_type),
            Some(buf.as_mut_ptr().cast::<u8>()),
            Some(&raw mut byte_len),
        )
    };
    if read.is_err() {
        return None;
    }
    let units = usize::try_from(byte_len).ok()? / 2;
    let slice = buf.get(..units).unwrap_or(&buf);
    let trimmed = slice.strip_suffix(&[0]).unwrap_or(slice);
    let value = String::from_utf16_lossy(trimmed).trim().to_owned();
    if value.is_empty() { None } else { Some(value) }
}

pub(crate) fn detect_current_install_mode() -> InstallMode {
    let Ok(exe_path) = std::env::current_exe() else {
        return InstallMode::Portable;
    };
    let Some(exe_dir) = exe_path.parent() else {
        return InstallMode::Portable;
    };
    let mut locations = Vec::new();
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        if let Some(loc) = read_registry_string(root, INNO_APP_UNINSTALL_SUBKEY, "InstallLocation")
        {
            locations.push(loc);
        }
    }
    detect_install_mode_from_locations(exe_dir, locations.iter().map(String::as_str))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SignatureCheck {
    Signed,
    Unsigned,
}

fn current_exe_signature_state() -> SignatureCheck {
    let Ok(exe_path) = std::env::current_exe() else {
        return SignatureCheck::Unsigned;
    };
    if verify_authenticode(&exe_path).is_ok() {
        SignatureCheck::Signed
    } else {
        SignatureCheck::Unsigned
    }
}

fn verify_authenticode(path: &Path) -> Result<(), i32> {
    let path_str = path.to_str().ok_or(-1_i32)?;
    let path_wide = to_wide_nul(path_str);

    let mut file_info = WINTRUST_FILE_INFO {
        cbStruct: u32::try_from(std::mem::size_of::<WINTRUST_FILE_INFO>())
            .ok()
            .ok_or(-1_i32)?,
        pcwszFilePath: PCWSTR(path_wide.as_ptr()),
        hFile: HANDLE::default(),
        pgKnownSubject: ptr::null_mut(),
    };
    let mut action_guid = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let mut trust_data = WINTRUST_DATA {
        cbStruct: u32::try_from(std::mem::size_of::<WINTRUST_DATA>())
            .ok()
            .ok_or(-1_i32)?,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 {
            pFile: &raw mut file_info,
        },
        dwStateAction: WTD_STATEACTION_VERIFY,
        ..WINTRUST_DATA::default()
    };

    // SAFETY: `trust_data` and `file_info` remain live and valid for the duration of `WinVerifyTrust`.
    let status = unsafe {
        WinVerifyTrust(
            HWND(ptr::null_mut()),
            &raw mut action_guid,
            ptr::from_mut(&mut trust_data).cast::<c_void>(),
        )
    };

    trust_data.dwStateAction = WTD_STATEACTION_CLOSE;
    // SAFETY: closes the state data allocated by the `WTD_STATEACTION_VERIFY` call above.
    let _ = unsafe {
        WinVerifyTrust(
            HWND(ptr::null_mut()),
            &raw mut action_guid,
            ptr::from_mut(&mut trust_data).cast::<c_void>(),
        )
    };

    if status == 0 { Ok(()) } else { Err(status) }
}

fn query_content_length(request: &WinHttpHandle) -> Option<u64> {
    let mut size: u32 = 0;
    // SAFETY: passing `None` queries the required byte length for Content-Length.
    let _ = unsafe {
        WinHttpQueryHeaders(
            request.as_raw(),
            WINHTTP_QUERY_CONTENT_LENGTH,
            PCWSTR::null(),
            None,
            &raw mut size,
            ptr::null_mut(),
        )
    };
    if size == 0 {
        return None;
    }
    let byte_len = usize::try_from(size).ok()?;
    let mut buf = vec![0u16; byte_len.div_ceil(2)];
    // SAFETY: `buf` has at least `size` writable bytes.
    let ok = unsafe {
        WinHttpQueryHeaders(
            request.as_raw(),
            WINHTTP_QUERY_CONTENT_LENGTH,
            PCWSTR::null(),
            Some(buf.as_mut_ptr().cast::<c_void>()),
            &raw mut size,
            ptr::null_mut(),
        )
    };
    if ok.is_err() {
        return None;
    }
    let units = usize::try_from(size).ok()? / 2;
    let slice = buf.get(..units).unwrap_or(&buf);
    let trimmed = slice.strip_suffix(&[0]).unwrap_or(slice);
    String::from_utf16_lossy(trimmed).trim().parse::<u64>().ok()
}

fn http_download_to_file(
    url: &str,
    user_agent: &str,
    dest: &Path,
    mut on_progress: impl FnMut(u64, Option<u64>),
) -> Result<(), String> {
    let parsed = parse_https_url(url)?;
    let ua_wide = to_wide_nul(user_agent);
    let host_wide = to_wide_nul(&parsed.host);
    let path_wide = to_wide_nul(&parsed.path_and_query);

    // SAFETY: `ua_wide` is NUL-terminated UTF-16.
    let session_raw = unsafe {
        WinHttpOpen(
            PCWSTR(ua_wide.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    };
    let session = WinHttpHandle::new(session_raw, "WinHttpOpen")?;

    // SAFETY: `session` is a valid open WinHTTP session handle.
    unsafe { WinHttpSetTimeouts(session.as_raw(), 10_000, 10_000, 15_000, 30_000) }
        .map_err(|err| format!("WinHttpSetTimeouts: {err}"))?;

    // SAFETY: `session` is valid and `host_wide` is NUL-terminated UTF-16.
    let connect_raw =
        unsafe { WinHttpConnect(session.as_raw(), PCWSTR(host_wide.as_ptr()), parsed.port, 0) };
    let connect = WinHttpHandle::new(connect_raw, "WinHttpConnect")?;

    // SAFETY: `connect` is valid and `path_wide` is NUL-terminated UTF-16.
    let request_raw = unsafe {
        WinHttpOpenRequest(
            connect.as_raw(),
            w!("GET"),
            PCWSTR(path_wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    };
    let request = WinHttpHandle::new(request_raw, "WinHttpOpenRequest")?;

    // SAFETY: `request` is a valid WinHTTP request handle.
    unsafe { WinHttpSendRequest(request.as_raw(), None, None, 0, 0, 0) }
        .map_err(|err| format!("WinHttpSendRequest: {err}"))?;

    // SAFETY: `request` was sent successfully and awaits response headers.
    unsafe { WinHttpReceiveResponse(request.as_raw(), ptr::null_mut()) }
        .map_err(|err| format!("WinHttpReceiveResponse: {err}"))?;

    let status = query_status_code(&request)?;
    if status != 200 {
        return Err(format!("unexpected download HTTP status {status}"));
    }

    let total = query_content_length(&request);
    let mut file =
        File::create(dest).map_err(|err| format!("failed to create update temp file: {err}"))?;
    let mut downloaded: u64 = 0;
    let mut last_emit = Instant::now()
        .checked_sub(PROGRESS_EMIT_INTERVAL)
        .unwrap_or_else(Instant::now);

    let mut chunk = vec![0u8; 64 * 1024];
    let max_chunk_u32 =
        u32::try_from(chunk.len()).map_err(|err| format!("download chunk size overflow: {err}"))?;

    loop {
        let mut available: u32 = 0;
        // SAFETY: `request` is a valid WinHTTP request handle with response headers received.
        unsafe { WinHttpQueryDataAvailable(request.as_raw(), &raw mut available) }
            .map_err(|err| format!("WinHttpQueryDataAvailable: {err}"))?;
        if available == 0 {
            break;
        }
        let to_read = available.min(max_chunk_u32);
        let mut bytes_read: u32 = 0;
        // SAFETY: `chunk` has at least `to_read` writable bytes.
        unsafe {
            WinHttpReadData(
                request.as_raw(),
                chunk.as_mut_ptr().cast::<c_void>(),
                to_read,
                &raw mut bytes_read,
            )
        }
        .map_err(|err| format!("WinHttpReadData: {err}"))?;
        let read_usize = usize::try_from(bytes_read)
            .map_err(|err| format!("read count overflow: {err}"))?
            .min(chunk.len());
        if read_usize == 0 {
            break;
        }
        downloaded = downloaded.saturating_add(u64::from(bytes_read));
        if downloaded > MAX_DOWNLOAD_BYTES {
            return Err("downloaded update exceeded 128 MiB safety limit".to_owned());
        }
        file.write_all(&chunk[..read_usize])
            .map_err(|err| format!("failed writing update temp file: {err}"))?;
        if last_emit.elapsed() >= PROGRESS_EMIT_INTERVAL {
            on_progress(downloaded, total);
            last_emit = Instant::now();
        }
    }

    file.flush()
        .map_err(|err| format!("failed flushing update temp file: {err}"))?;
    on_progress(downloaded, total);
    Ok(())
}

fn user_facing_download_error(detail: &str) -> &'static str {
    let lower = detail.to_ascii_lowercase();
    if lower.contains("0x80072ee7") || lower.contains("0x80072efd") || lower.contains("0x80072efe")
    {
        "Could not download update. Check your internet connection."
    } else if lower.contains("0x80072ee2") {
        "Update download timed out. Try again later."
    } else {
        "Update download failed. See Log for details."
    }
}

fn old_portable_exe_path(exe_path: &Path) -> PathBuf {
    let mut name = exe_path.as_os_str().to_os_string();
    name.push(".old");
    PathBuf::from(name)
}

fn cleanup_old_portable_exe_at(exe_path: &Path) {
    let old_path = old_portable_exe_path(exe_path);
    if !old_path.exists() || fs::remove_file(&old_path).is_ok() {
        return;
    }
    let _ = thread::Builder::new()
        .name("muscduck-old-cleanup".to_owned())
        .spawn(move || {
            for _ in 0..10 {
                thread::sleep(Duration::from_millis(200));
                if !old_path.exists() || fs::remove_file(&old_path).is_ok() {
                    break;
                }
            }
        });
}

/// Silently removes any leftover `MuscDuck.exe.old` next to the running executable.
/// Retries briefly on a background thread if Windows is still releasing the previous process lock.
pub(crate) fn cleanup_old_portable_exe() {
    if let Ok(exe_path) = std::env::current_exe() {
        cleanup_old_portable_exe_at(&exe_path);
    }
}

fn move_file_with_copy_fallback(src: &Path, dst: &Path) -> std::io::Result<()> {
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    fs::copy(src, dst)?;
    let _ = fs::remove_file(src);
    Ok(())
}

/// Replaces `current_exe` with `verified_new_exe` by renaming `current_exe` to `.old` first.
/// On failure, restores `current_exe` from `.old` so the original executable remains intact.
pub(crate) fn replace_portable_exe(
    current_exe: &Path,
    verified_new_exe: &Path,
) -> Result<PathBuf, String> {
    let old_path = old_portable_exe_path(current_exe);
    let _ = fs::remove_file(&old_path);
    fs::rename(current_exe, &old_path)
        .map_err(|err| format!("failed to rename current executable: {err}"))?;

    if let Err(err) = move_file_with_copy_fallback(verified_new_exe, current_exe) {
        let _ = fs::remove_file(current_exe);
        let _ = fs::rename(&old_path, current_exe);
        return Err(format!("failed to place updated executable: {err}"));
    }

    Ok(current_exe.to_path_buf())
}

/// Spawns the verified Inno Setup installer silently while the current instance is still alive
/// so Inno Setup detects `SINGLE_INSTANCE_MUTEX`, closes `MuscDuck` cleanly via `WM_ENDSESSION`,
/// upgrades in place, and relaunches the new version automatically.
pub(crate) fn spawn_silent_installer(path: &Path) -> Result<(), String> {
    Command::new(path)
        .args(INNO_SILENT_ARGS)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("failed to launch installer: {err}"))
}

/// Spawns the replaced portable binary after the current instance has restored audio
/// and released its single-instance mutex.
pub(crate) fn launch_pending_update(pending: &PendingLaunch) {
    match pending {
        PendingLaunch::Portable {
            exe_path,
            release_url,
        } => {
            if Command::new(exe_path).spawn().is_err() {
                let _ = open_url_in_browser(release_url);
            }
        }
    }
}

fn user_facing_check_error(detail: &str) -> &'static str {
    let lower = detail.to_ascii_lowercase();
    if lower.contains("0x80072ee7") || lower.contains("0x80072efd") || lower.contains("0x80072efe")
    {
        "Could not reach GitHub. Check your internet connection."
    } else if lower.contains("0x80072ee2") {
        "Update check timed out. Try again later."
    } else if lower.contains("http status 403") || lower.contains("http status 429") {
        "GitHub rate limit reached. Try again later."
    } else {
        "Could not check for updates. See Log for details."
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{
        ParsedHttpsUrl, cleanup_old_portable_exe_at, old_portable_exe_path, parse_https_url,
        replace_portable_exe, update_temp_path, user_facing_check_error,
    };

    #[test]
    fn old_portable_exe_path_appends_old_suffix() {
        let exe = Path::new(r"C:\Apps\MuscDuck.exe");
        assert_eq!(
            old_portable_exe_path(exe),
            Path::new(r"C:\Apps\MuscDuck.exe.old")
        );
    }

    #[test]
    fn cleanup_old_portable_exe_removes_leftover_old_file() {
        let dir = std::env::temp_dir().join(format!("muscduck-cleanup-old-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        let exe = dir.join("MuscDuck.exe");
        let old = dir.join("MuscDuck.exe.old");
        fs::write(&exe, b"current").expect("write exe");
        fs::write(&old, b"previous").expect("write old");

        cleanup_old_portable_exe_at(&exe);
        assert!(exe.exists(), "current executable must remain intact");
        assert!(!old.exists(), "leftover .old executable must be removed");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn replace_portable_exe_swaps_and_rolls_back_on_failure() {
        let dir =
            std::env::temp_dir().join(format!("muscduck-portable-swap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        let exe = dir.join("MuscDuck.exe");
        let new_exe = dir.join("MuscDuck-update-2.0.0.exe");
        fs::write(&exe, b"old-binary").expect("write current exe");
        fs::write(&new_exe, b"new-binary").expect("write new exe");

        // Happy path swap
        let placed = replace_portable_exe(&exe, &new_exe).expect("swap should succeed");
        assert_eq!(placed, exe);
        assert_eq!(fs::read(&exe).expect("read swapped exe"), b"new-binary");
        assert_eq!(
            fs::read(old_portable_exe_path(&exe)).expect("read .old backup"),
            b"old-binary"
        );
        assert!(!new_exe.exists(), "source temp file should be moved");

        // Rollback path when new binary is missing
        let missing = dir.join("does-not-exist.exe");
        assert!(
            replace_portable_exe(&exe, &missing).is_err(),
            "missing new binary must return an error"
        );
        assert_eq!(
            fs::read(&exe).expect("original exe must be restored on rollback"),
            b"new-binary"
        );
        assert!(
            !old_portable_exe_path(&exe).exists(),
            ".old must be renamed back on rollback"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_temp_path_validates_version_and_builds_filename() {
        let temp = Path::new(r"C:\Temp");
        assert_eq!(
            update_temp_path(temp, "2.0.0-beta.4").unwrap(),
            temp.join("MuscDuck-update-2.0.0-beta.4.exe")
        );
        assert!(
            update_temp_path(temp, "../evil").is_err(),
            "path traversal in version must be rejected"
        );
        assert!(
            update_temp_path(temp, "").is_err(),
            "empty version must be rejected"
        );
    }

    #[test]
    fn user_facing_check_error_maps_network_timeout_rate_limit_and_fallback() {
        assert_eq!(
            user_facing_check_error("WinHttpSendRequest: 0x80072EE7"),
            "Could not reach GitHub. Check your internet connection."
        );
        assert_eq!(
            user_facing_check_error("WinHttpSendRequest: 0x80072EFD"),
            "Could not reach GitHub. Check your internet connection."
        );
        assert_eq!(
            user_facing_check_error("WinHttpReceiveResponse: 0x80072EE2"),
            "Update check timed out. Try again later."
        );
        assert_eq!(
            user_facing_check_error("unexpected GitHub API HTTP status 403"),
            "GitHub rate limit reached. Try again later."
        );
        assert_eq!(
            user_facing_check_error("unexpected GitHub API HTTP status 429"),
            "GitHub rate limit reached. Try again later."
        );
        assert_eq!(
            user_facing_check_error("invalid update JSON: EOF"),
            "Could not check for updates. See Log for details."
        );
    }

    #[test]
    fn parse_https_url_handles_default_and_explicit_ports() {
        assert_eq!(
            parse_https_url("https://api.github.com/repos/yerdnarthc/muscduck/releases?per_page=5")
                .unwrap(),
            ParsedHttpsUrl {
                host: "api.github.com".to_owned(),
                port: 443,
                path_and_query: "/repos/yerdnarthc/muscduck/releases?per_page=5".to_owned(),
            }
        );

        assert_eq!(
            parse_https_url("https://localhost:8443/update-manifest.json").unwrap(),
            ParsedHttpsUrl {
                host: "localhost".to_owned(),
                port: 8443,
                path_and_query: "/update-manifest.json".to_owned(),
            }
        );

        assert!(
            parse_https_url("http://example.com/manifest.json").is_err(),
            "non-HTTPS URLs must be rejected"
        );
        assert!(
            parse_https_url("https:///no-host").is_err(),
            "empty host must be rejected"
        );
    }
}
