//! Formula data structures for font package definitions.
//!
//! Formulas are YAML files that describe how to download and install fonts,
//! compatible with the Fontist formula format.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// A font formula describing how to download and install a font package.
///
/// Formulas contain resource URLs, font metadata, extraction instructions,
/// and licensing information.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Formula {
    /// Human-readable name of the font package.
    pub name: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub description: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub homepage: Option<String>,
    /// Download resources keyed by platform or "default".
    pub resources: HashMap<String, Resource>,
    /// Font definitions within this package.
    pub fonts: Vec<Font>,
    /// Named collections grouping fonts together.
    #[serde(default)]
    pub font_collections: Vec<FontCollection>,
    /// Archive extraction settings.
    pub extract: Option<Extract>,
    /// License information for the fonts.
    pub license: Option<License>,
    #[serde(default)]
    #[allow(dead_code)]
    pub license_url: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub min_fontist: Option<String>,
}

/// A downloadable resource containing font files.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Resource {
    /// URLs to download the resource from.
    #[serde(default)]
    pub urls: Vec<String>,
    /// Direct file URLs (used for multi-file downloads).
    #[serde(default)]
    pub files: Vec<String>,
    /// Expected SHA256 checksum of the downloaded file.
    pub sha256: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub file_size: Option<String>,
}

/// Metadata for a single font within a formula.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Font {
    /// Font family name.
    pub name: String,
    /// Available styles (Regular, Bold, Italic, etc.).
    #[serde(default)]
    pub styles: Vec<StyleSpec>,
    #[serde(default)]
    #[allow(dead_code)]
    pub family_name: Option<String>,
    #[serde(default, rename = "type")]
    #[allow(dead_code)]
    pub type_: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub full_name: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub post_script_name: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub version: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub copyright: Option<String>,
}

/// Font style specification - either a simple name or detailed mapping.
#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(untagged)]
pub enum StyleSpec {
    /// Simple style name like "Regular" or "Bold".
    #[allow(dead_code)]
    Name(String),
    /// Detailed style mapping with file paths and metadata.
    Map(std::collections::HashMap<String, serde_yaml_ng::Value>),
}

/// A named collection of fonts within a formula.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct FontCollection {
    /// Collection name.
    #[allow(dead_code)]
    pub name: String,
    /// Font names belonging to this collection.
    pub fonts: Vec<String>,
}

/// Archive extraction settings.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Extract {
    /// Archive format hint (zip, tar.gz, etc.).
    pub format: Option<String>,
    /// Specific file to extract from archive.
    pub file: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub options: HashMap<String, String>,
}

/// License information for fonts.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct License {
    /// Full license text.
    pub text: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub url: Option<String>,
}

/// Index mapping font names to formula file paths.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct FormulaIndex(pub HashMap<String, String>);

/// Index mapping font filenames to formula file paths.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct FilenameIndex(pub HashMap<String, String>);
