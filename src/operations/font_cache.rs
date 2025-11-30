//! Extraction cache for reusing downloaded and extracted font archives.

use std::path::PathBuf;

/// Cache entry holding extracted files and the temporary directory.
///
/// The `_holder` field keeps the temporary directory alive for as long
/// as this entry exists. When dropped, the temporary files are cleaned up.
pub struct ExtractCacheEntry {
    /// Paths to extracted font files.
    pub files: Vec<PathBuf>,
    /// Temporary directory owner - keeps files alive.
    pub _holder: tempfile::TempDir,
}
