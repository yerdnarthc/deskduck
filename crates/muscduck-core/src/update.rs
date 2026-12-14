//! Release update manifest schema, `SemVer` channel comparison, and GitHub Releases parsing.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

const MANIFEST_ASSET_NAME: &str = "update-manifest.json";

/// Inno Setup uninstall registry subkey for `MuscDuck` (`HKCU` or `HKLM`).
pub const INNO_APP_UNINSTALL_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{9C3F1E8A-4D7B-4A2E-B61C-7F8E2D5A9C41}_is1";

/// Errors returned when parsing release metadata or comparing versions.
#[derive(Debug, Error)]
pub enum UpdateError {
    /// A version string could not be parsed as strict `SemVer`.
    #[error("invalid semver version '{version}': {source}")]
    InvalidVersion {
        version: String,
        #[source]
        source: semver::Error,
    },

    /// Manifest or GitHub Releases JSON could not be deserialized.
    #[error("invalid update JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),

    /// Expected SHA-256 digest in the manifest was not 64 hexadecimal characters.
    #[error("invalid expected SHA-256 digest '{0}'")]
    InvalidChecksumFormat(String),

    /// Downloaded file digest did not match the manifest's expected SHA-256.
    #[error("SHA-256 checksum mismatch (expected {expected}, got {actual})")]
    ChecksumMismatch { expected: String, actual: String },

    /// Filesystem I/O error while reading a downloaded update file.
    #[error("update file I/O error: {0}")]
    Io(#[from] io::Error),
}

/// How `MuscDuck` is installed on the current machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallMode {
    /// Installed via the Inno Setup wizard (matching `InstallLocation`).
    Installed,
    /// Running as a standalone portable executable.
    Portable,
}

/// Release channel derived from the running application version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateChannel {
    /// Stable release without a `SemVer` prerelease identifier (e.g. `2.0.0`).
    Stable,
    /// Prerelease build with a `SemVer` prerelease identifier (e.g. `2.0.0-beta.3`).
    Prerelease,
}

/// Downloadable release binary metadata inside [`UpdateManifest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateAsset {
    pub name: String,
    pub url: String,
    pub sha256: String,
}

/// JSON manifest published alongside GitHub Releases by `scripts/generate-update-manifest.ps1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    pub prerelease: bool,
    pub release_url: String,
    pub published_at: String,
    pub installer: UpdateAsset,
    pub portable: UpdateAsset,
}

impl UpdateManifest {
    /// Deserializes an [`UpdateManifest`] from raw JSON.
    ///
    /// # Errors
    ///
    /// Returns [`UpdateError::InvalidJson`] if the JSON does not match the manifest contract.
    pub fn from_json(json: &str) -> Result<Self, UpdateError> {
        Ok(serde_json::from_str(json)?)
    }

    /// Selects the [`UpdateAsset`] matching the user's [`InstallMode`].
    #[must_use]
    pub const fn asset_for_mode(&self, mode: InstallMode) -> &UpdateAsset {
        match mode {
            InstallMode::Installed => &self.installer,
            InstallMode::Portable => &self.portable,
        }
    }
}

/// Distinguishes an Inno Setup installation from a portable copy by comparing
/// the running executable's directory against `InstallLocation` registry values.
#[must_use]
pub fn detect_install_mode_from_locations<'a>(
    exe_dir: &Path,
    install_locations: impl IntoIterator<Item = &'a str>,
) -> InstallMode {
    let Some(exe_str) = exe_dir.to_str() else {
        return InstallMode::Portable;
    };
    let normalized_exe = normalize_windows_dir(exe_str);
    if normalized_exe.is_empty() {
        return InstallMode::Portable;
    }

    for location in install_locations {
        let normalized_loc = normalize_windows_dir(location);
        if !normalized_loc.is_empty() && normalized_loc.eq_ignore_ascii_case(&normalized_exe) {
            return InstallMode::Installed;
        }
    }

    InstallMode::Portable
}

fn normalize_windows_dir(raw: &str) -> String {
    let mut normalized = raw.trim().replace('/', "\\");
    while normalized.len() > 3 && normalized.ends_with('\\') {
        normalized.pop();
    }
    normalized
}

/// Computes the lowercase 64-character SHA-256 hex digest of `reader`.
///
/// # Errors
///
/// Returns any I/O error encountered while reading `reader`.
pub fn sha256_hex_reader<R: Read>(reader: &mut R) -> io::Result<String> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 16 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}

/// Compares `actual_hex` case-insensitively against a 64-hex-char `expected_hex`.
///
/// # Errors
///
/// Returns [`UpdateError::InvalidChecksumFormat`] if `expected_hex` is not 64 ASCII hex chars,
/// or [`UpdateError::ChecksumMismatch`] if the digests differ.
pub fn verify_sha256_hex(actual_hex: &str, expected_hex: &str) -> Result<(), UpdateError> {
    let expected = expected_hex.trim();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(UpdateError::InvalidChecksumFormat(expected.to_owned()));
    }
    let actual = actual_hex.trim();
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(UpdateError::ChecksumMismatch {
            expected: expected.to_ascii_lowercase(),
            actual: actual.to_ascii_lowercase(),
        })
    }
}

/// Computes the SHA-256 digest of the file at `path` and verifies it against `expected_hex`.
///
/// # Errors
///
/// Returns [`UpdateError::Io`] if opening/reading `path` fails,
/// [`UpdateError::InvalidChecksumFormat`] if `expected_hex` is malformed, or
/// [`UpdateError::ChecksumMismatch`] if the file digest does not match.
pub fn verify_file_sha256(path: &Path, expected_hex: &str) -> Result<(), UpdateError> {
    let mut file = File::open(path)?;
    let actual = sha256_hex_reader(&mut file)?;
    verify_sha256_hex(&actual, expected_hex)
}

/// Determines whether `version` belongs to the stable or prerelease update channel.
///
/// # Errors
///
/// Returns [`UpdateError::InvalidVersion`] if `version` is not valid `SemVer`.
pub fn channel_for_version(version: &str) -> Result<UpdateChannel, UpdateError> {
    let parsed = parse_semver(version)?;
    if parsed.pre.is_empty() {
        Ok(UpdateChannel::Stable)
    } else {
        Ok(UpdateChannel::Prerelease)
    }
}

/// Returns `true` if `manifest` represents a strictly newer eligible release than `current_version`.
///
/// - Stable builds ignore prerelease manifests (`manifest.prerelease` or a non-empty prerelease tag)
///   and only accept strictly newer stable releases.
/// - Prerelease builds accept both strictly newer prereleases and graduation to stable.
///
/// # Errors
///
/// Returns [`UpdateError::InvalidVersion`] if either version string is not valid `SemVer`.
pub fn is_newer_release(
    current_version: &str,
    manifest: &UpdateManifest,
) -> Result<bool, UpdateError> {
    let current = parse_semver(current_version)?;
    let candidate = parse_semver(&manifest.version)?;

    if current.pre.is_empty() && (manifest.prerelease || !candidate.pre.is_empty()) {
        return Ok(false);
    }

    Ok(candidate > current)
}

#[derive(Deserialize)]
struct GitHubRelease {
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

/// Selects the `update-manifest.json` download URL from the newest non-draft release
/// in a GitHub Releases API response (`/repos/{owner}/{repo}/releases?per_page=5`).
///
/// # Errors
///
/// Returns [`UpdateError::InvalidJson`] if `releases_json` is not a valid JSON array of releases.
pub fn select_manifest_asset_url(releases_json: &str) -> Result<Option<String>, UpdateError> {
    let releases: Vec<GitHubRelease> = serde_json::from_str(releases_json)?;
    for release in releases {
        if release.draft {
            continue;
        }
        if let Some(asset) = release
            .assets
            .into_iter()
            .find(|asset| asset.name == MANIFEST_ASSET_NAME)
        {
            return Ok(Some(asset.browser_download_url));
        }
    }
    Ok(None)
}

fn parse_semver(raw: &str) -> Result<Version, UpdateError> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    Version::parse(trimmed).map_err(|source| UpdateError::InvalidVersion {
        version: raw.to_owned(),
        source,
    })
}
