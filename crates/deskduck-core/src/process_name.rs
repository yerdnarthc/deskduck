//! Canonical Windows process name type.

use std::fmt;
use std::hash::{Hash, Hasher};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A normalized Windows process name (trimmed, trailing `.exe` stripped).
///
/// Preserves the original casing for display and serialization, while
/// comparing and hashing case-insensitively (`"Spotify.exe" == "spotify"`).
#[derive(Debug, Clone)]
pub struct ProcessName(String);

impl ProcessName {
    /// Normalizes `raw` by trimming whitespace and stripping a single trailing
    /// `.exe` suffix (case-insensitive). Returns `None` if the result is empty.
    #[must_use]
    pub fn new(raw: impl AsRef<str>) -> Option<Self> {
        let trimmed = raw.as_ref().trim();
        if trimmed.is_empty() {
            return None;
        }
        let stripped = strip_exe_suffix(trimmed).trim();
        if stripped.is_empty() {
            return None;
        }
        Some(Self(stripped.to_owned()))
    }

    /// Creates a `ProcessName` from a compile-time constant that is already normalized.
    pub(crate) fn from_normalized(name: &'static str) -> Self {
        Self(name.to_owned())
    }

    /// Returns the normalized process name as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn strip_exe_suffix(s: &str) -> &str {
    if s.len() >= 4 && s[s.len() - 4..].eq_ignore_ascii_case(".exe") {
        &s[..s.len() - 4]
    } else {
        s
    }
}

impl fmt::Display for ProcessName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for ProcessName {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl PartialEq for ProcessName {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_lowercase() == other.0.to_lowercase()
    }
}

impl Eq for ProcessName {}

impl Hash for ProcessName {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.to_lowercase().hash(state);
    }
}

impl Serialize for ProcessName {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ProcessName {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::new(raw).ok_or_else(|| serde::de::Error::custom("process name cannot be empty"))
    }
}
