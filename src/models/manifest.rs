//! Manifest file handling for batch font installation.
//!
//! A manifest is a YAML file mapping font family names to lists of styles,
//! allowing users to declare required fonts for a project.

use std::{collections::HashMap, fs, path::Path};

use anyhow::{Context, Result};
use serde::Deserialize;

/// A manifest declaring fonts to install.
///
/// The structure is a map of font family names to lists of style names.
/// Example YAML:
/// ```yaml
/// Roboto:
///   - Regular
///   - Bold
/// Open Sans:
///   - Light
/// ```
#[derive(Debug, Deserialize, Clone)]
pub struct Manifest {
    #[serde(flatten)]
    pub fonts: HashMap<String, Vec<String>>,
}

/// Loads and parses a manifest YAML file.
pub fn load_manifest(path: &Path) -> Result<Manifest> {
    let data = fs::read_to_string(path)
        .with_context(|| format!("Unable to read manifest at {}", path.display()))?;
    let manifest: Manifest = serde_yaml::from_str(&data)
        .with_context(|| format!("Unable to parse manifest {}", path.display()))?;
    Ok(manifest)
}

/// Prints the expected install destinations for each font in a manifest.
pub fn show_locations(config: &crate::config::Config, path: &Path) -> Result<()> {
    let manifest = load_manifest(path)?;
    for (family, styles) in manifest.fonts {
        for style in styles {
            let name = format!("{} {}", family, style);
            let dest = config
                .fonts_path
                .join(format!("{}.ttf", name.replace(' ', "_")));
            println!("{} -> {}", name, dest.display());
        }
    }
    Ok(())
}
