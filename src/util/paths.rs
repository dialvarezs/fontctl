//! Path utilities for platform-specific font directories.

use std::path::PathBuf;

#[cfg(target_os = "windows")]
use dirs::data_local_dir;
use dirs::home_dir;

/// Returns the default user fonts directory for the current platform.
///
/// - **macOS**: `~/Library/Fonts`
/// - **Windows**: `%LOCALAPPDATA%/Microsoft/Windows/Fonts`
/// - **Linux**: `$XDG_DATA_HOME/fonts` or `~/.local/share/fonts`
pub fn default_fonts_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        home_dir()
            .map(|h| h.join("Library/Fonts"))
            .unwrap_or_else(|| PathBuf::from("Library/Fonts"))
    }

    #[cfg(target_os = "windows")]
    {
        data_local_dir()
            .or_else(|| home_dir())
            .map(|d| d.join("Microsoft").join("Windows").join("Fonts"))
            .unwrap_or_else(|| PathBuf::from("Fonts"))
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            PathBuf::from(xdg).join("fonts")
        } else {
            home_dir()
                .map(|h| h.join(".local").join("share").join("fonts"))
                .unwrap_or_else(|| PathBuf::from(".local/share/fonts"))
        }
    }
}

/// Checks if a target string looks like a manifest file path.
pub fn looks_like_manifest(target: &str) -> bool {
    target.ends_with(".yml")
        || target.ends_with(".yaml")
        || target.eq_ignore_ascii_case("manifest.yml")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_like_manifest_detects_yml() {
        assert!(looks_like_manifest("file.yml"));
        assert!(looks_like_manifest("/path/to/manifest.yml"));
        assert!(looks_like_manifest("fonts.yaml"));
    }

    #[test]
    fn looks_like_manifest_rejects_non_manifest() {
        assert!(!looks_like_manifest("roboto"));
        assert!(!looks_like_manifest("font-name"));
        assert!(!looks_like_manifest("file.txt"));
    }

    #[test]
    fn default_fonts_dir_returns_path() {
        let path = default_fonts_dir();
        assert!(!path.as_os_str().is_empty());
    }
}
