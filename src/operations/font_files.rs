//! Font filename generation and mapping utilities.
//!
//! Handles converting source font filenames to standardized destination names
//! based on formula metadata or TTF/OTF internal name tables.

use std::{collections::HashMap, path::PathBuf};

use crate::models::formula::{Formula, StyleSpec};

/// Builds a mapping from original font filenames to standardized output names.
///
/// Extracts filename mappings from formula style specifications, using
/// preferred family/type names when available.
///
/// # Arguments
/// * `formula` - The font formula containing style specifications
///
/// # Returns
/// A map from original filenames (e.g., "Roboto-Regular.ttf") to
/// standardized names (e.g., "roboto-regular.ttf").
pub fn build_filename_map(formula: &Formula) -> HashMap<String, String> {
    let mut map = HashMap::new();

    for font in &formula.fonts {
        for style in &font.styles {
            if let StyleSpec::Map(m) = style
                && let Some(serde_yaml_ng::Value::String(file)) = m.get("font")
            {
                let family = m
                    .get("preferred_family_name")
                    .or_else(|| m.get("family_name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or(&font.name);

                let sub = m
                    .get("preferred_type")
                    .or_else(|| m.get("type"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("regular");

                let ext = file.rsplit('.').next().unwrap_or("ttf");
                let fname = format!("{}-{}.{}", sanitize_name(family), sanitize_name(sub), ext);
                map.insert(file.clone(), fname);
            }
        }
    }

    map
}

/// Sanitizes a name for use in filenames.
///
/// Trims whitespace, replaces spaces with underscores, and lowercases.
pub fn sanitize_name(name: &str) -> String {
    name.trim().replace(' ', "_").to_lowercase()
}

/// Strips the fontxide download prefix from a filename.
///
/// Downloaded files have format: `fontxide-{pid}-{timestamp}-{original_name}`
fn strip_fontxide_prefix(filename: &str) -> Option<String> {
    if !filename.starts_with("fontxide-") {
        return None;
    }
    let mut parts = filename.splitn(4, '-');
    let _first = parts.next()?; // fontxide
    let _pid = parts.next()?;
    let _ts = parts.next()?;
    let rest = parts.next()?;
    Some(rest.to_string())
}

/// Generates a destination filename from font name and source filename.
pub fn dest_filename(font_name: &str, source: &str, ext: &str) -> String {
    let base = strip_fontxide_prefix(source).unwrap_or_else(|| source.to_string());
    let stem = base.trim_end_matches(&format!(".{}", ext));
    format!("{}-{}.{}", sanitize_name(font_name), stem, ext)
}

/// Generates a target filename using formula mappings or TTF/OTF metadata.
///
/// First checks the filename_map for an explicit mapping. If not found,
/// attempts to parse the font file's internal name tables to extract
/// family and subfamily names.
///
/// # Arguments
/// * `font_name` - Fallback font name if metadata extraction fails
/// * `path` - Path to the font file
/// * `ext` - File extension (ttf, otf)
/// * `filename_map` - Pre-built mapping from formula
///
/// # Returns
/// `Some(filename)` if a name could be determined, `None` otherwise.
pub fn generate_target_name(
    font_name: &str,
    path: &PathBuf,
    ext: &str,
    filename_map: &HashMap<String, String>,
) -> Option<String> {
    // If filename matches an entry in the formula styles map, use that.
    if let Some(name) = path.file_name().and_then(|f| f.to_str())
        && let Some(mapped) = filename_map.get(name)
    {
        return Some(mapped.clone());
    }

    // Try to read name table from TTF/OTF
    if let Ok(mut file) = std::fs::File::open(path) {
        let mut buf = Vec::new();
        if std::io::Read::read_to_end(&mut file, &mut buf).is_ok()
            && let Ok(face) = ttf_parser::Face::parse(&buf, 0)
        {
            let family = face
                .names()
                .into_iter()
                .find_map(|name| match name.name_id {
                    ttf_parser::name_id::TYPOGRAPHIC_FAMILY
                    | ttf_parser::name_id::FULL_NAME
                    | ttf_parser::name_id::FAMILY => name.to_string(),
                    _ => None,
                });

            let subfamily =
                face.names()
                    .into_iter()
                    .find_map(|name| match name.name_id {
                        ttf_parser::name_id::TYPOGRAPHIC_SUBFAMILY
                        | ttf_parser::name_id::SUBFAMILY => name.to_string(),
                        _ => None,
                    });

            let fam = family.unwrap_or_else(|| font_name.to_string());
            let sub = subfamily.unwrap_or_else(|| "Regular".to_string());
            let clean = format!("{}-{}", sanitize_name(&fam), sanitize_name(&sub));
            return Some(format!("{}.{}", clean, ext));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_name_handles_spaces() {
        assert_eq!(sanitize_name("Font Name"), "font_name");
        assert_eq!(sanitize_name("Open Sans"), "open_sans");
    }

    #[test]
    fn sanitize_name_lowercases() {
        assert_eq!(sanitize_name("UPPERCASE"), "uppercase");
        assert_eq!(sanitize_name("MixedCase"), "mixedcase");
    }

    #[test]
    fn sanitize_name_trims_whitespace() {
        assert_eq!(sanitize_name("  spaced  "), "spaced");
    }

    #[test]
    fn dest_filename_generates_correct_name() {
        assert_eq!(
            dest_filename("Roboto", "font.ttf", "ttf"),
            "roboto-font.ttf"
        );
        assert_eq!(
            dest_filename("Open Sans", "regular.otf", "otf"),
            "open_sans-regular.otf"
        );
    }

    #[test]
    fn dest_filename_strips_fontxide_prefix() {
        assert_eq!(
            dest_filename("Roboto", "fontxide-123-456-font.ttf", "ttf"),
            "roboto-font.ttf"
        );
    }

    #[test]
    fn generate_target_name_uses_map() {
        let mut map = HashMap::new();
        map.insert("source.ttf".to_string(), "mapped.ttf".to_string());

        let path = PathBuf::from("source.ttf");
        let result = generate_target_name("Font", &path, "ttf", &map);

        assert_eq!(result, Some("mapped.ttf".to_string()));
    }

    #[test]
    fn generate_target_name_returns_none_for_missing() {
        let map = HashMap::new();
        let path = PathBuf::from("/nonexistent/file.ttf");

        let result = generate_target_name("Font", &path, "ttf", &map);
        assert!(result.is_none());
    }
}
