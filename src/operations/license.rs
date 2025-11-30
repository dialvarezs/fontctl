//! License acceptance tracking.
//!
//! Tracks which font licenses the user has accepted by storing SHA256 hashes
//! of license texts. This avoids storing the full license text and allows
//! quick lookup of previously accepted licenses.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

const ACCEPTED_FILE: &str = "accepted_licenses.txt";

/// Tracks accepted font licenses using SHA256 hashes.
///
/// Licenses are identified by hashing their text content. Accepted licenses
/// are persisted to disk so they don't need to be re-accepted.
pub struct LicenseTracker {
    accepted: HashSet<String>,
    path: PathBuf,
}

impl LicenseTracker {
    /// Loads accepted licenses from the config directory.
    pub fn load(config_dir: &Path) -> Result<Self> {
        let path = config_dir.join(ACCEPTED_FILE);
        let accepted = if path.exists() {
            let data = fs::read_to_string(&path)?;
            data.lines().map(|s| s.trim().to_string()).collect()
        } else {
            HashSet::new()
        };
        Ok(Self { accepted, path })
    }

    /// Checks if a license text has been previously accepted.
    pub fn is_accepted(&self, text: &str) -> bool {
        let hash = hash_text(text);
        self.accepted.contains(&hash)
    }

    /// Records a license as accepted and persists to disk.
    pub fn record(&mut self, text: &str) -> Result<()> {
        let hash = hash_text(text);
        if self.accepted.insert(hash.clone()) {
            if let Some(parent) = self.path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut lines: Vec<_> = self.accepted.iter().cloned().collect();
            lines.sort();
            fs::write(&self.path, lines.join("\n"))
                .with_context(|| format!("Unable to write {}", self.path.display()))?;
        }
        Ok(())
    }
}

/// Computes SHA256 hash of license text.
fn hash_text(text: &str) -> String {
    let mut h = Sha256::new();
    h.update(text.as_bytes());
    hex::encode(h.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn loads_empty_tracker() {
        let dir = tempdir().unwrap();
        let tracker = LicenseTracker::load(dir.path()).unwrap();
        assert!(!tracker.is_accepted("any text"));
    }

    #[test]
    fn records_and_checks_license() {
        let dir = tempdir().unwrap();
        let mut tracker = LicenseTracker::load(dir.path()).unwrap();

        assert!(!tracker.is_accepted("MIT License"));
        tracker.record("MIT License").unwrap();
        assert!(tracker.is_accepted("MIT License"));
    }

    #[test]
    fn persists_across_loads() {
        let dir = tempdir().unwrap();

        {
            let mut tracker = LicenseTracker::load(dir.path()).unwrap();
            tracker.record("Apache License").unwrap();
        }

        let tracker = LicenseTracker::load(dir.path()).unwrap();
        assert!(tracker.is_accepted("Apache License"));
    }

    #[test]
    fn different_texts_have_different_hashes() {
        let hash1 = hash_text("License A");
        let hash2 = hash_text("License B");
        assert_ne!(hash1, hash2);
        assert_eq!(hash1.len(), 64); // SHA256 hex length
    }
}
