//! Font installation operations and related utilities.

pub mod download;
pub mod font_cache;
pub mod font_files;
pub mod install;
pub mod license;

/// Options controlling font installation behavior.
#[derive(Debug, Clone, Default)]
pub struct InstallOptions {
    /// Overwrite existing font files.
    pub force: bool,
    /// Automatically accept all licenses without prompting.
    pub accept_all: bool,
    /// Show what would be done without actually installing.
    pub dry_run: bool,
    /// Print detailed progress information.
    pub verbose: bool,
    /// Run fc-cache after installation (Linux only).
    pub refresh_font_cache: bool,
}
