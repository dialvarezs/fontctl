//! Font installation operations.
//!
//! This module handles the core font installation workflow:
//! 1. Resolving font names to formula files
//! 2. Downloading font archives from URLs
//! 3. Extracting and copying font files to the destination
//! 4. License acceptance tracking

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    time::Duration,
};

use anyhow::{Context, Result, anyhow};
use walkdir::WalkDir;

use super::InstallOptions;
use crate::{
    config::Config,
    models::{formula::Formula, manifest},
    operations::{download::Downloader, font_cache::ExtractCacheEntry, font_files, license},
    repository::index,
    util::{extract, paths},
};

/// Normalizes a style name to lowercase with underscores.
fn normalize_style(s: &str) -> String {
    s.to_lowercase().replace([' ', '-'], "_")
}

/// Known font weight names that can appear as suffixes in font family names.
const WEIGHT_SUFFIXES: &[&str] = &[
    "thin",
    "hairline",
    "extralight",
    "ultralight",
    "light",
    "regular",
    "medium",
    "semibold",
    "demibold",
    "bold",
    "extrabold",
    "ultrabold",
    "black",
    "heavy",
];

/// Extracts the weight suffix from a font family name.
/// Returns (base_name, weight) where weight is None for base families.
fn extract_weight_suffix(family: &str) -> (String, Option<String>) {
    let normalized = normalize_style(family);
    let parts: Vec<&str> = normalized.rsplitn(2, '_').collect();

    if parts.len() == 2 {
        let potential_weight = parts[0];
        if WEIGHT_SUFFIXES.contains(&potential_weight) && potential_weight != "regular" {
            return (parts[1].to_string(), Some(potential_weight.to_string()));
        }
    }
    (normalized, None)
}

/// Converts requested styles to actual style names, accounting for weight in family name.
///
/// For "Fira Sans Light" with styles ["Regular", "Italic"]:
/// - "Regular" becomes "light" (the weight itself)
/// - "Italic" becomes "light_italic" (weight + italic)
fn compute_actual_styles(family: &str, styles: Vec<String>) -> Vec<String> {
    let (_, weight) = extract_weight_suffix(family);

    match weight {
        Some(w) => styles
            .into_iter()
            .map(|s| {
                let norm = normalize_style(&s);
                if norm == "regular" {
                    w.clone()
                } else {
                    format!("{}_{}", w, norm)
                }
            })
            .collect(),
        None => styles.into_iter().map(|s| normalize_style(&s)).collect(),
    }
}

/// Main entry point for font installation.
///
/// Processes a list of targets which can be font names or manifest file paths.
/// For manifest files, installs all fonts listed within. For font names,
/// looks up the corresponding formula and installs.
///
/// # Arguments
/// * `config` - Application configuration
/// * `targets` - Font names or manifest file paths to install
/// * `options` - Installation options (force, dry_run, etc.)
pub fn install_entry(config: &Config, targets: &[String], options: &InstallOptions) -> Result<()> {
    config.ensure_dirs()?;
    let indexes = index::load_indexes(config)?;
    let mut license_tracker = license::LicenseTracker::load(&config.formulas_path)?;
    let mut extract_cache: HashMap<String, ExtractCacheEntry> = HashMap::new();

    for target in targets {
        if paths::looks_like_manifest(target) {
            let manifest = manifest::load_manifest(&PathBuf::from(target))?;

            // Collect entries with their resolved formula paths for sorting
            let mut entries: Vec<_> = manifest
                .fonts
                .into_iter()
                .map(|(family, styles)| {
                    let formula_path = index::formula_path(config, &indexes, &family)
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_default();
                    (formula_path, family, styles)
                })
                .collect();

            // Sort by formula path so variants of the same font are processed together
            entries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

            for (_, family, styles) in entries {
                let requested_styles = if styles.is_empty() {
                    None
                } else {
                    Some(compute_actual_styles(&family, styles))
                };
                install_font(
                    config,
                    &indexes,
                    &family,
                    requested_styles.as_deref(),
                    options,
                    &mut extract_cache,
                    &mut license_tracker,
                )?;
            }
        } else {
            install_font(
                config,
                &indexes,
                target,
                None,
                options,
                &mut extract_cache,
                &mut license_tracker,
            )?;
        }
    }

    if options.refresh_font_cache {
        refresh_cache()?;
    }

    Ok(())
}

/// Lists available formulas or installed fonts.
pub fn list_fonts(config: &Config, installed: bool) -> Result<()> {
    if installed {
        if !config.fonts_path.exists() {
            println!("No installed fonts");
            return Ok(());
        }
        for entry in fs::read_dir(&config.fonts_path)? {
            let entry = entry?;
            let path = entry.path();
            if let Some(ext) = path.extension().and_then(|s| s.to_str())
                && matches!(ext, "ttf" | "otf")
                && let Some(name) = path.file_name()
            {
                println!("{} -> {}", name.to_string_lossy(), path.display());
            }
        }
    } else {
        let idx = index::load_indexes(config)?;
        let mut names: Vec<_> = idx.formula_index.0.keys().cloned().collect();
        names.sort();
        for name in names {
            println!("{}", name);
        }
    }
    Ok(())
}

/// Checks if a font appears to be installed by searching for matching filenames.
pub fn status(config: &Config, font: &str) -> Result<()> {
    let stem = font.replace(' ', "_").to_lowercase();
    if !config.fonts_path.exists() {
        println!("{}: not installed", font);
        return Ok(());
    }
    let mut found = false;
    for entry in fs::read_dir(&config.fonts_path)? {
        let entry = entry?;
        let path = entry.path();
        if let Some(name) = path.file_stem().and_then(|s| s.to_str())
            && name.to_lowercase().contains(&stem)
        {
            println!("{}: installed at {}", font, path.display());
            found = true;
        }
    }
    if !found {
        println!("{}: not installed", font);
    }
    Ok(())
}

/// Context passed to resource processing functions.
struct ProcessContext<'a> {
    config: &'a Config,
    downloader: &'a Downloader,
    formula: &'a Formula,
    font_name: &'a str,
    requested_styles: Option<&'a [String]>,
    options: &'a InstallOptions,
    filename_map: &'a HashMap<String, String>,
}

/// Installs a single font by resolving its formula and processing resources.
///
/// # Arguments
/// * `config` - Application configuration
/// * `indexes` - Loaded formula indexes
/// * `font_name` - Name of the font to install
/// * `requested_styles` - Optional list of specific styles to install
/// * `options` - Installation options
/// * `extract_cache` - Cache for reusing extracted archives
/// * `license_tracker` - Tracks accepted licenses
fn install_font(
    config: &Config,
    indexes: &index::Indexes,
    font_name: &str,
    requested_styles: Option<&[String]>,
    options: &InstallOptions,
    extract_cache: &mut HashMap<String, ExtractCacheEntry>,
    license_tracker: &mut license::LicenseTracker,
) -> Result<()> {
    let formula_path = index::formula_path(config, indexes, font_name)
        .ok_or_else(|| anyhow!("No formula found for {}", font_name))?;

    let formula = index::load_formula(&formula_path)?;
    if formula.resources.is_empty() {
        return Err(anyhow!("Formula missing resources"));
    }

    maybe_prompt_license(&formula, options.accept_all, license_tracker)?;

    fs::create_dir_all(&config.fonts_path)?;
    let downloader = Downloader::with_timeouts(
        Duration::from_secs(config.open_timeout_secs),
        Duration::from_secs(config.read_timeout_secs),
    )?;
    let filename_map = font_files::build_filename_map(&formula);

    let ctx = ProcessContext {
        config,
        downloader: &downloader,
        formula: &formula,
        font_name,
        requested_styles,
        options,
        filename_map: &filename_map,
    };

    // Pick resources in platform-preferred order, fall back to any.
    let ordered_resources = ordered_resources(&formula.resources);

    let mut last_err: Option<anyhow::Error> = None;
    for resource in ordered_resources {
        match process_resource(&ctx, resource, extract_cache) {
            Ok(true) => return Ok(()), // Installed fonts or planned in dry-run
            Ok(false) => {
                last_err = Some(anyhow!("Resource had no usable font files"));
            }
            Err(e) => last_err = Some(e),
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow!("No resources succeeded for {}", font_name)))
}

/// Downloads, extracts, and installs fonts from a single resource.
///
/// Handles both single archive downloads and multi-file direct downloads.
/// Uses caching to avoid re-extracting the same archive multiple times.
///
/// # Returns
/// `Ok(true)` if fonts were installed (or would be in dry-run mode),
/// `Ok(false)` if no usable font files were found.
fn process_resource(
    ctx: &ProcessContext<'_>,
    resource: &crate::models::formula::Resource,
    extract_cache: &mut HashMap<String, ExtractCacheEntry>,
) -> Result<bool> {
    let urls = if !resource.urls.is_empty() {
        resource.urls.clone()
    } else if !resource.files.is_empty() {
        resource.files.clone()
    } else {
        return Err(anyhow!("Resource has no urls or files"));
    };

    if ctx.options.dry_run {
        println!("[dry-run] would download from {:?}", urls);
        return Ok(true);
    }

    let mut font_paths = Vec::new();
    let mut extract_dir: Option<PathBuf> = None;

    let format_hint = ctx
        .formula
        .extract
        .as_ref()
        .and_then(|e| e.format.as_deref());
    let signature = format!(
        "{}|{}|{}",
        urls.join(";"),
        resource.sha256.clone().unwrap_or_default(),
        format_hint.unwrap_or("")
    );

    // Check cache first for any resource type
    if let Some(entry) = extract_cache.get(&signature) {
        font_paths.extend(entry.files.clone());
    } else if resource.files.len() > 1 || (resource.files.len() == 1 && resource.urls.is_empty()) {
        // Multi-file resource (like Google direct font files), download each file.
        println!("Downloading {}...", ctx.font_name);
        let tempdir = tempfile::tempdir()?;
        for url in &urls {
            let path = ctx.downloader.download(std::slice::from_ref(url), None)?;
            font_paths.push(path);
        }
        // Cache the downloaded files
        if !font_paths.is_empty() {
            extract_cache.insert(
                signature.clone(),
                ExtractCacheEntry {
                    files: font_paths.clone(),
                    _holder: tempdir,
                },
            );
        }
    } else {
        // Single archive or single file
        println!("Downloading {}...", ctx.font_name);
        let archive = ctx.downloader.download(&urls, resource.sha256.as_deref())?;
        let tempdir = tempfile::tempdir()?;
        let dest = tempdir.path().join("extract");
        extract_dir = Some(dest.clone());
        match extract::extract_with_hint(&archive, &dest, format_hint) {
            Ok(list) => font_paths.extend(list),
            Err(_) => {
                // fallback to unzip CLI
                if let (Some(archive_str), Some(dest_str)) = (archive.to_str(), dest.to_str())
                    && let Ok(status) = std::process::Command::new("unzip")
                        .args(["-qq", archive_str, "-d", dest_str])
                        .status()
                    && status.success()
                {
                    for entry in WalkDir::new(&dest) {
                        let entry = entry?;
                        if entry.file_type().is_file() {
                            font_paths.push(entry.path().to_path_buf());
                        }
                    }
                }
                // if still empty, keep archive path to allow failure reporting
                if font_paths.is_empty() {
                    font_paths.push(archive.clone());
                }
            }
        }
        // store in cache if we have extracted files
        if !font_paths.is_empty() {
            extract_cache.insert(
                signature.clone(),
                ExtractCacheEntry {
                    files: font_paths.clone(),
                    _holder: tempdir,
                },
            );
        }
    }

    let mut file_list = Vec::new();
    if ctx.options.verbose {
        eprintln!("debug: gathered {} paths", font_paths.len());
    }
    for path in font_paths {
        if path.is_dir() {
            for entry in WalkDir::new(&path) {
                let entry = entry?;
                if entry.file_type().is_file() {
                    file_list.push(entry.path().to_path_buf());
                }
            }
        } else if path.exists() {
            file_list.push(path);
        }
    }
    if file_list.is_empty() {
        if ctx.options.verbose {
            eprintln!("debug: file_list empty after walk");
        }
    } else if ctx.options.verbose {
        eprintln!(
            "debug: sample file {:?}",
            file_list.first().map(|p| p.display().to_string())
        );
    }

    if file_list.is_empty()
        && let Some(dir) = &extract_dir
        && dir.exists()
    {
        for entry in WalkDir::new(dir) {
            let entry = entry?;
            if entry.file_type().is_file() {
                file_list.push(entry.path().to_path_buf());
            }
        }
    }

    // If extract.file is specified, filter to matching basename
    let font_paths: Vec<PathBuf> = if let Some(extract) = &ctx.formula.extract {
        if let Some(file_match) = extract.file.as_ref() {
            file_list
                .into_iter()
                .filter(|p| {
                    p.file_name()
                        .map(|n| n.to_string_lossy() == *file_match)
                        .unwrap_or(false)
                })
                .collect()
        } else {
            file_list
        }
    } else {
        file_list
    };

    // If font_collections are defined, restrict to named fonts in those collections.
    let font_paths: Vec<PathBuf> = if !ctx.formula.font_collections.is_empty() {
        let allowed: HashSet<String> = ctx
            .formula
            .font_collections
            .iter()
            .flat_map(|c| c.fonts.iter())
            .cloned()
            .map(|s| s.to_lowercase())
            .collect();
        font_paths
            .into_iter()
            .filter(|p| {
                p.file_stem()
                    .and_then(|s| s.to_str())
                    .map(|stem| allowed.contains(&stem.to_lowercase()))
                    .unwrap_or(false)
            })
            .collect()
    } else {
        font_paths
    };

    // If specific styles were requested, keep files whose mapped dest filenames include those styles.
    let font_paths: Vec<PathBuf> = if let Some(styles) = ctx.requested_styles {
        let set: HashSet<_> = styles.iter().map(|s| s.to_string()).collect();
        if ctx.options.verbose {
            eprintln!("debug: filtering for styles {:?}", set);
            eprintln!("debug: filename_map has {} entries", ctx.filename_map.len());
        }
        font_paths
            .into_iter()
            .filter(|p| {
                if let Some(fname) = p.file_name().and_then(|s| s.to_str())
                    && let Some(dest) = ctx.filename_map.get(fname)
                {
                    // Extract style part from dest filename (e.g., "fira_sans-bold_italic.ttf" -> "bold_italic")
                    let style_part = dest
                        .rsplit('.')
                        .nth(1) // get part before extension
                        .and_then(|s| s.rsplit('-').next()) // get part after last dash
                        .unwrap_or("");
                    let matches = set.contains(style_part);
                    if ctx.options.verbose {
                        eprintln!(
                            "debug: {} -> {} (style={}) matches={}",
                            fname, dest, style_part, matches
                        );
                    }
                    return matches;
                }
                if ctx.options.verbose
                    && let Some(fname) = p.file_name().and_then(|s| s.to_str())
                {
                    eprintln!("debug: {} not in filename_map", fname);
                }
                false
            })
            .collect()
    } else {
        font_paths
    };

    let mut copied = 0usize;
    for path in font_paths {
        if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
            if matches!(ext.to_lowercase().as_str(), "ttf" | "otf") {
                let source_name = path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "unknown".to_string());

                let filename =
                    font_files::generate_target_name(ctx.font_name, &path, ext, ctx.filename_map)
                        .unwrap_or_else(|| {
                            font_files::dest_filename(ctx.font_name, &source_name, ext)
                        });
                let target_path = ctx.config.fonts_path.join(&filename);
                if let Some(parent) = target_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                if target_path.exists() && !ctx.options.force {
                    copied += 1; // count as satisfied
                    continue;
                }
                fs::copy(&path, &target_path).with_context(|| {
                    format!("Copy {} -> {}", path.display(), target_path.display())
                })?;
                copied += 1;
            } else if ctx.options.verbose {
                eprintln!("debug: skipping non-font {}", path.display());
            }
        } else if ctx.options.verbose {
            eprintln!("debug: path without ext {}", path.display());
        }
    }

    if copied > 0 {
        println!("Installed {} ({} file(s))", ctx.font_name, copied);
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Prompts user to accept license if not already accepted.
///
/// If `accept_all` is true, automatically accepts. Otherwise shows the
/// license text and prompts for confirmation.
fn maybe_prompt_license(
    formula: &Formula,
    accept_all: bool,
    tracker: &mut license::LicenseTracker,
) -> Result<()> {
    let Some(lic) = &formula.license else {
        return Ok(());
    };
    let Some(text) = &lic.text else {
        return Ok(());
    };

    if tracker.is_accepted(text) {
        return Ok(());
    }

    if accept_all {
        tracker.record(text)?;
        return Ok(());
    }

    println!("License:");
    println!("{}", text);
    println!("Accept? [y/N]");
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    if line.trim().eq_ignore_ascii_case("y") {
        tracker.record(text)?;
        Ok(())
    } else {
        Err(anyhow!("License not accepted"))
    }
}

/// Orders resources by platform preference.
///
/// Priority: platform-specific > "default" > others (sorted alphabetically).
fn ordered_resources(
    resources: &std::collections::HashMap<String, crate::models::formula::Resource>,
) -> Vec<&crate::models::formula::Resource> {
    let platform = current_platform_key();
    let mut exact = Vec::new();
    let mut default = Vec::new();
    let mut others = Vec::new();

    for (name, res) in resources.iter() {
        if name.eq_ignore_ascii_case(platform) {
            exact.push(res);
        } else if name.eq_ignore_ascii_case("default") {
            default.push(res);
        } else {
            others.push((name.clone(), res));
        }
    }

    others.sort_by(|a, b| a.0.cmp(&b.0));

    exact
        .into_iter()
        .chain(default)
        .chain(others.into_iter().map(|(_, r)| r))
        .collect()
}

/// Returns the platform key for resource selection.
fn current_platform_key() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "windows"
    }
    #[cfg(target_os = "macos")]
    {
        "macos"
    }
    #[cfg(target_os = "linux")]
    {
        "linux"
    }
}

/// Refreshes the system font cache (Linux only, runs fc-cache).
fn refresh_cache() -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        let status = Command::new("fc-cache").args(["-f"]).status();
        match status {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(anyhow!("fc-cache failed with status {}", s)),
            Err(e) => Err(anyhow!("fc-cache failed: {}", e)),
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_style_lowercases_and_underscores() {
        assert_eq!(normalize_style("Bold Italic"), "bold_italic");
        assert_eq!(normalize_style("Semi-Bold"), "semi_bold");
        assert_eq!(normalize_style("REGULAR"), "regular");
    }

    #[test]
    fn extract_weight_suffix_finds_light() {
        let (base, weight) = extract_weight_suffix("Fira Sans Light");
        assert_eq!(base, "fira_sans");
        assert_eq!(weight, Some("light".to_string()));
    }

    #[test]
    fn extract_weight_suffix_finds_medium() {
        let (base, weight) = extract_weight_suffix("Roboto Medium");
        assert_eq!(base, "roboto");
        assert_eq!(weight, Some("medium".to_string()));
    }

    #[test]
    fn extract_weight_suffix_none_for_base() {
        let (base, weight) = extract_weight_suffix("Fira Sans");
        assert_eq!(base, "fira_sans");
        assert!(weight.is_none());
    }

    #[test]
    fn compute_actual_styles_base_family() {
        let styles = vec![
            "Regular".to_string(),
            "Bold".to_string(),
            "Italic".to_string(),
        ];
        let actual = compute_actual_styles("Roboto", styles);
        assert_eq!(actual, vec!["regular", "bold", "italic"]);
    }

    #[test]
    fn compute_actual_styles_with_weight() {
        let styles = vec!["Regular".to_string(), "Italic".to_string()];
        let actual = compute_actual_styles("Fira Sans Light", styles);
        assert_eq!(actual, vec!["light", "light_italic"]);
    }

    #[test]
    fn compute_actual_styles_medium_weight() {
        let styles = vec!["Regular".to_string(), "Italic".to_string()];
        let actual = compute_actual_styles("Noto Sans Medium", styles);
        assert_eq!(actual, vec!["medium", "medium_italic"]);
    }
}
