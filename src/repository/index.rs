//! Formula index management and resolution.
//!
//! Handles cloning/updating the formulas repository and building/loading
//! indexes that map font names to formula files.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, anyhow};
use serde::de::DeserializeOwned;

use crate::{
    config::Config,
    models::formula::{FilenameIndex, Formula, FormulaIndex},
};

const DEFAULT_FORMULAS_GIT: &str = "https://github.com/fontist/formulas.git";

/// Clones or updates the formulas repository.
///
/// If the repository already exists (has .git), performs a pull.
/// Otherwise clones fresh from the source URL.
///
/// # Arguments
/// * `config` - Application configuration
/// * `source` - Optional custom git URL (defaults to official fontist/formulas)
pub fn update_index(config: &Config, source: Option<&str>) -> Result<()> {
    config.ensure_dirs()?;
    let url = source.unwrap_or(DEFAULT_FORMULAS_GIT);
    let path = &config.formulas_path;

    if path.join(".git").exists() {
        let path_str = path
            .to_str()
            .ok_or_else(|| anyhow!("Invalid UTF-8 in formulas path"))?;
        Command::new("git")
            .args(["-C", path_str, "pull", "--ff-only"])
            .status()
            .with_context(|| "Failed running git pull")?;
    } else {
        if path.exists() {
            fs::remove_dir_all(path)
                .with_context(|| format!("Unable to clear formulas dir {}", path.display()))?;
        }
        let path_str = path
            .to_str()
            .ok_or_else(|| anyhow!("Invalid UTF-8 in formulas path"))?;
        Command::new("git")
            .args(["clone", "--depth", "1", url, path_str])
            .status()
            .with_context(|| "Failed cloning formulas repo")?;
    }

    println!("Updated formulas from {}", url);
    Ok(())
}

/// Loaded formula and filename indexes.
#[derive(Debug, Clone)]
pub struct Indexes {
    /// Maps font names to formula file paths.
    pub formula_index: FormulaIndex,
    /// Maps font filenames to formula file paths.
    pub filename_index: FilenameIndex,
}

/// Loads formula indexes from the formulas directory.
///
/// If index files don't exist, attempts to build them by scanning
/// the Formulas directory.
pub fn load_indexes(config: &Config) -> Result<Indexes> {
    let fi_path = config.formulas_path.join("formula_index.yml");
    let fni_path = config.formulas_path.join("formula_filename_index.yml");

    if !fi_path.exists() || !fni_path.exists() {
        build_indexes(config)?;
    }

    let fi = load_yaml::<FormulaIndex>(&fi_path)?;
    let fni = load_yaml::<FilenameIndex>(&fni_path)?;
    Ok(Indexes {
        formula_index: fi,
        filename_index: fni,
    })
}

/// Loads and parses a YAML file.
fn load_yaml<T: DeserializeOwned>(path: &Path) -> Result<T> {
    if !path.exists() {
        return Err(anyhow!(
            "{} missing; run fontxide update-index",
            path.display()
        ));
    }
    let data =
        fs::read_to_string(path).with_context(|| format!("Unable to read {}", path.display()))?;
    let value = serde_yaml_ng::from_str(&data)
        .with_context(|| format!("Unable to parse {}", path.display()))?;
    Ok(value)
}

/// Resolves a font name to its formula file path.
///
/// Tries multiple candidate names (e.g., "roboto_bold" -> "roboto")
/// against both filename and formula indexes.
pub fn formula_path(config: &Config, indexes: &Indexes, name: &str) -> Option<PathBuf> {
    let candidates = formula_candidates(name);
    for cand in candidates {
        if let Some(rel) = indexes.filename_index.0.get(&cand) {
            return Some(config.formulas_path.join(rel));
        }
        if let Some(rel) = indexes.formula_index.0.get(&cand) {
            return Some(config.formulas_path.join(rel));
        }
    }
    None
}

/// Generates candidate names for formula lookup.
///
/// For "roboto_bold_italic", generates: ["roboto", "roboto_bold", "roboto_bold_italic"]
fn formula_candidates(name: &str) -> Vec<String> {
    let norm = normalize_name(name);
    let mut cands = vec![norm.clone()];

    let tokens: Vec<_> = norm.split('_').collect();
    if tokens.len() > 1 {
        // drop last token (e.g., "roboto_bold" -> "roboto")
        let base1 = tokens[..tokens.len() - 1].join("_");
        cands.push(base1);

        // drop last two if style pair like bold_italic
        if tokens.len() > 2 {
            let base2 = tokens[..tokens.len() - 2].join("_");
            cands.push(base2);
        }
    }
    cands.sort();
    cands.dedup();
    cands
}

/// Normalizes a font name for index lookup.
fn normalize_name(name: &str) -> String {
    name.to_lowercase().replace([' ', '-'], "_")
}

/// Loads and parses a formula YAML file.
pub fn load_formula(path: &Path) -> Result<Formula> {
    let data = fs::read_to_string(path)
        .with_context(|| format!("Unable to read formula {}", path.display()))?;
    let formula: Formula = serde_yaml_ng::from_str(&data)
        .with_context(|| format!("Unable to parse formula {}", path.display()))?;
    Ok(formula)
}

/// Builds indexes by scanning the Formulas directory.
///
/// Creates formula_index.yml and formula_filename_index.yml files
/// by scanning all .yml/.yaml files in the Formulas subdirectory.
pub fn build_indexes(config: &Config) -> Result<()> {
    let formulas_dir = config.formulas_path.join("Formulas");
    if !formulas_dir.exists() {
        return Err(anyhow!(
            "Formulas directory missing; run fontxide update-index"
        ));
    }

    let mut map = std::collections::HashMap::new();
    for entry in walkdir::WalkDir::new(&formulas_dir)
        .into_iter()
        .filter_map(Result::ok)
    {
        let path = entry.path();
        if path.is_file()
            && let Some(ext) = path.extension().and_then(|s| s.to_str())
            && (ext.eq_ignore_ascii_case("yml") || ext.eq_ignore_ascii_case("yaml"))
            && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
        {
            let rel = path.strip_prefix(&config.formulas_path).unwrap_or(path);
            map.insert(stem.to_lowercase(), rel.to_string_lossy().to_string());
        }
    }

    if map.is_empty() {
        return Err(anyhow!("No formulas found to build index"));
    }

    let fi = FormulaIndex(map.clone());
    let fni = FilenameIndex(map);

    let fi_path = config.formulas_path.join("formula_index.yml");
    let fni_path = config.formulas_path.join("formula_filename_index.yml");
    let fi_contents = serde_yaml_ng::to_string(&fi)?;
    let fni_contents = serde_yaml_ng::to_string(&fni)?;
    fs::write(fi_path, fi_contents)?;
    fs::write(fni_path, fni_contents)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    fn setup_test_formulas(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(
            dir.join("formula_index.yml"),
            "roboto: Formulas/roboto.yml\n",
        )
        .unwrap();
        fs::write(
            dir.join("formula_filename_index.yml"),
            "roboto: Formulas/roboto.yml\n",
        )
        .unwrap();

        let formulas_dir = dir.join("Formulas");
        fs::create_dir_all(&formulas_dir).unwrap();
        let mut file = fs::File::create(formulas_dir.join("roboto.yml")).unwrap();
        writeln!(
            file,
            "name: Roboto\nresources:\n  default:\n    urls: ['https://example.com']\nfonts: []"
        )
        .unwrap();
    }

    #[test]
    fn loads_indexes_from_files() {
        let dir = tempdir().unwrap();
        setup_test_formulas(dir.path());

        let config = crate::config::Config {
            fonts_path: dir.path().join("fonts"),
            formulas_path: dir.path().to_path_buf(),
            open_timeout_secs: 1,
            read_timeout_secs: 1,
        };

        let indexes = load_indexes(&config).unwrap();
        assert!(indexes.formula_index.0.contains_key("roboto"));
    }

    #[test]
    fn resolves_formula_path() {
        let dir = tempdir().unwrap();
        setup_test_formulas(dir.path());

        let config = crate::config::Config {
            fonts_path: dir.path().join("fonts"),
            formulas_path: dir.path().to_path_buf(),
            open_timeout_secs: 1,
            read_timeout_secs: 1,
        };

        let indexes = load_indexes(&config).unwrap();
        let path = formula_path(&config, &indexes, "roboto");

        assert!(path.is_some());
        assert!(path.unwrap().ends_with("roboto.yml"));
    }

    #[test]
    fn loads_formula_file() {
        let dir = tempdir().unwrap();
        setup_test_formulas(dir.path());

        let formula_file = dir.path().join("Formulas/roboto.yml");
        let formula = load_formula(&formula_file).unwrap();

        assert_eq!(formula.name, Some("Roboto".to_string()));
        assert_eq!(formula.resources.len(), 1);
    }

    #[test]
    fn formula_path_returns_none_for_unknown() {
        let dir = tempdir().unwrap();
        setup_test_formulas(dir.path());

        let config = crate::config::Config {
            fonts_path: dir.path().join("fonts"),
            formulas_path: dir.path().to_path_buf(),
            open_timeout_secs: 1,
            read_timeout_secs: 1,
        };

        let indexes = load_indexes(&config).unwrap();
        let path = formula_path(&config, &indexes, "nonexistent_font");

        assert!(path.is_none());
    }
}
