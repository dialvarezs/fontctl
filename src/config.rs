//! Application configuration management.
//!
//! Configuration is loaded from (in order of priority):
//! 1. `FONTXIDE_CONFIG` environment variable pointing to a TOML file
//! 2. `~/.config/fontxide/config.toml` (or platform equivalent)
//! 3. Built-in defaults
//!
//! Individual paths can be overridden via `FONTXIDE_FONTS` and `FONTXIDE_FORMULAS`.

use std::{fs, path::PathBuf};

use anyhow::{Context, Result};
use dirs::{config_dir, home_dir};
use serde::{Deserialize, Serialize};

use crate::util::paths;

const CONFIG_FILE: &str = "config.toml";
const ENV_CONFIG: &str = "FONTXIDE_CONFIG";
const ENV_FONTS: &str = "FONTXIDE_FONTS";
const ENV_FORMULAS: &str = "FONTXIDE_FORMULAS";

/// Application configuration holding paths and timeouts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Directory where fonts are installed.
    pub fonts_path: PathBuf,
    /// Directory containing formula definitions.
    pub formulas_path: PathBuf,
    /// HTTP connection timeout in seconds.
    pub open_timeout_secs: u64,
    /// HTTP read/download timeout in seconds.
    pub read_timeout_secs: u64,
}

impl Default for Config {
    fn default() -> Self {
        let fonts_path = paths::default_fonts_dir();
        let formulas_path = default_formulas_dir();

        Self {
            fonts_path,
            formulas_path,
            open_timeout_secs: 30,
            read_timeout_secs: 120,
        }
    }
}

impl Config {
    /// Loads configuration from environment or file system.
    ///
    /// # Priority
    /// 1. If `FONTXIDE_CONFIG` is set, loads from that path
    /// 2. Otherwise checks `~/.config/fontxide/config.toml`
    /// 3. Falls back to defaults if no config file exists
    ///
    /// After loading, applies any `FONTXIDE_FONTS` or `FONTXIDE_FORMULAS` overrides.
    pub fn load() -> Result<Self> {
        if let Ok(path) = std::env::var(ENV_CONFIG)
            && !path.is_empty()
        {
            return Self::from_path(PathBuf::from(path));
        }

        let cfg_dir = config_dir()
            .or_else(|| home_dir().map(|h| h.join(".config")))
            .context("Unable to determine config directory")?;
        let path = cfg_dir.join("fontxide").join(CONFIG_FILE);

        let mut cfg = if path.exists() {
            Self::from_path(path)?
        } else {
            Self::default()
        };
        cfg.apply_env_overrides();
        Ok(cfg)
    }

    /// Parses configuration from a TOML file.
    fn from_path(path: PathBuf) -> Result<Self> {
        let data = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read config file at {}", path.display()))?;
        let cfg: Config = toml::from_str(&data)
            .with_context(|| format!("Failed to parse config at {}", path.display()))?;
        Ok(cfg)
    }

    /// Creates the fonts and formulas directories if they don't exist.
    pub fn ensure_dirs(&self) -> Result<()> {
        fs::create_dir_all(&self.fonts_path)
            .with_context(|| format!("Unable to create fonts dir {}", self.fonts_path.display()))?;
        fs::create_dir_all(&self.formulas_path).with_context(|| {
            format!(
                "Unable to create formulas dir {}",
                self.formulas_path.display()
            )
        })?;
        Ok(())
    }

    /// Applies environment variable overrides for fonts and formulas paths.
    fn apply_env_overrides(&mut self) {
        if let Ok(p) = std::env::var(ENV_FONTS) {
            self.fonts_path = PathBuf::from(p);
        }
        if let Ok(p) = std::env::var(ENV_FORMULAS) {
            self.formulas_path = PathBuf::from(p);
        }
    }
}

/// Returns the default formulas directory path.
fn default_formulas_dir() -> PathBuf {
    config_dir()
        .or_else(|| home_dir().map(|h| h.join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"))
        .join("fontxide")
        .join("formulas")
}
