//! Command-line interface definitions using clap.

use clap::{Parser, Subcommand};

/// Main CLI structure parsed from command-line arguments.
#[derive(Parser, Debug)]
#[command(
    name = "fontxide",
    about = "Rust reimplementation of Fontist essentials"
)]
pub struct Cli {
    /// Verbose output
    #[arg(short, long, global = true, default_value_t = false)]
    pub verbose: bool,

    #[command(subcommand)]
    pub command: Commands,
}

/// Available subcommands for the fontxide CLI.
#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Install a single font or a manifest.yml
    Install {
        /// One or more font names or manifest paths
        #[arg(value_name = "FONT_OR_MANIFEST", required = true)]
        target: Vec<String>,
        #[arg(short, long)]
        force: bool,
        #[arg(
            short = 'y',
            long,
            default_value_t = false,
            help = "Accept all licenses"
        )]
        accept_all: bool,
        /// Dry run without downloading/installing
        #[arg(short = 'n', long, default_value_t = false)]
        dry_run: bool,
        /// Refresh font cache (Linux fc-cache -f)
        #[arg(long, default_value_t = false)]
        refresh_font_cache: bool,
        /// Override destination fonts directory
        #[arg(short, long, value_name = "PATH")]
        dest: Option<std::path::PathBuf>,
    },

    /// Update formula index from the official repo or a custom source
    UpdateIndex {
        /// Optional git URL or path to a formulas repo
        #[arg(short, long)]
        source: Option<String>,
    },

    /// List available or installed fonts
    List {
        /// When true, list installed fonts, otherwise available
        #[arg(short, long, default_value_t = false)]
        installed: bool,
    },

    /// Show the font installation directory
    Where,

    /// Check if a font looks installed
    Status { font: String },

    /// Show locations that would be installed for a manifest
    ManifestLocations { manifest: std::path::PathBuf },
}
