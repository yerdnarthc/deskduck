//! Background and on-demand GitHub Releases update discovery over `WinHTTP`.

use std::ffi::c_void;
use std::ptr;
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{RecvTimeoutError, Sender};
use iced::futures::channel::mpsc::UnboundedSender;
use muscduck_core::{
    UpdateChannel, UpdateManifest, channel_for_version, is_newer_release, select_manifest_asset_url,
};
use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
    WINHTTP_FLAG_SECURE, WINHTTP_QUERY_ETAG, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetTimeouts,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

use crate::app::DaemonEvent;

pub(crate) const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

const STABLE_MANIFEST_URL: &str =
    "https://github.com/yerdnarthc/muscduck/releases/latest/download/update-manifest.json";
const RELEASES_API_URL: &str =
    "https://api.github.com/repos/yerdnarthc/muscduck/releases?per_page=5";
const INITIAL_CHECK_DELAY: Duration = Duration::from_secs(15);
const BACKGROUND_CHECK_INTERVAL: Duration = Duration::from_hours(24);
const MAX_RESPONSE_BYTES: usize = 512 * 1024;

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
}

impl UpdateChecker {
    pub(crate) fn spawn(
        initial_state: AutoCheckState,
        daemon_tx: UnboundedSender<DaemonEvent>,
    ) -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        let _ = thread::Builder::new()
            .name("muscduck-updater".to_owned())
            .spawn(move || run_worker(initial_state, &rx, &daemon_tx));
        Self { tx }
    }

    pub(crate) fn set_auto_check(&self, state: AutoCheckState) {
        let _ = self.tx.send(UpdateCommand::SetAutoCheck(state));
    }

    pub(crate) fn check_now(&self) {
        let _ = self.tx.send(UpdateCommand::CheckNow);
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
    use super::{ParsedHttpsUrl, parse_https_url, user_facing_check_error};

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
