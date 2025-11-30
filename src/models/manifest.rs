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
    let manifest: Manifest = serde_yaml_ng::from_str(&data)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn parses_valid_manifest() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            "Roboto:\n  - Regular\n  - Bold\nOpen Sans:\n  - Light"
        )
        .unwrap();

        let manifest = load_manifest(file.path()).unwrap();

        assert_eq!(manifest.fonts.len(), 2);
        assert_eq!(
            manifest.fonts.get("Roboto").unwrap(),
            &vec!["Regular".to_string(), "Bold".to_string()]
        );
        assert_eq!(
            manifest.fonts.get("Open Sans").unwrap(),
            &vec!["Light".to_string()]
        );
    }

    #[test]
    fn errors_on_invalid_yaml() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "not: valid: yaml: {{}}").unwrap();

        let result = load_manifest(file.path());
        assert!(result.is_err());
    }

    #[test]
    fn errors_on_missing_file() {
        let result = load_manifest(Path::new("/nonexistent/manifest.yml"));
        assert!(result.is_err());
    }
}
