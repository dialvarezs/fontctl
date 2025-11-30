//! fontxide - A Rust reimplementation of Fontist essentials.
//!
//! This CLI tool provides font management capabilities including:
//! - Installing fonts from formulas or manifest files
//! - Managing a local formula repository
//! - Querying installed fonts and their locations

mod cli;
mod config;
mod models;
mod operations;
mod repository;
mod util;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};
use config::Config;
use operations::InstallOptions;

/// Application entry point.
///
/// Parses command-line arguments, loads configuration, and dispatches
/// to the appropriate subcommand handler.
fn main() -> Result<()> {
    let cli = Cli::parse();
    let config = Config::load()?;

    match cli.command {
        Commands::Where => println!("{}", config.fonts_path.display()),
        Commands::UpdateIndex { source } => {
            repository::index::update_index(&config, source.as_deref())?
        }
        Commands::Install {
            target,
            force,
            accept_all,
            dry_run,
            refresh_font_cache,
            dest,
        } => {
            let mut cfg = config.clone();
            if let Some(d) = dest {
                let abs = if d.is_absolute() {
                    d
                } else {
                    std::env::current_dir()?.join(d)
                };
                cfg.fonts_path = abs;
            }

            let options = InstallOptions {
                force,
                accept_all,
                dry_run,
                verbose: cli.verbose,
                refresh_font_cache,
            };

            operations::install::install_entry(&cfg, &target, &options)?
        }
        Commands::List { installed } => operations::install::list_fonts(&config, installed)?,
        Commands::Status { font } => operations::install::status(&config, &font)?,
        Commands::ManifestLocations { manifest } => {
            models::manifest::show_locations(&config, &manifest)?
        }
    }

    Ok(())
}
