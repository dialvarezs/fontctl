# CLAUDE.md - fontxide

## Project Overview

**fontxide** is a CLI font manager for installing fonts from formulas (similar to Homebrew). It downloads fonts from various sources (Google Fonts, GitHub releases, direct URLs), extracts archives, and installs fonts to the user's font directory.

## Build & Test Commands

```bash
cargo build --release    # Build release binary
cargo check              # Quick compilation check
cargo clippy             # Lint
cargo test               # Run all tests (36 tests)
cargo tarpaulin --out Stdout --skip-clean  # Coverage report
```

## Architecture

```
src/
├── main.rs              # CLI entry point (clap)
├── config.rs            # Config loading (env vars, defaults)
├── models/
│   ├── formula.rs       # Formula YAML schema
│   └── manifest.rs      # Manifest YAML (batch install)
├── operations/
│   ├── install.rs       # Core install logic, style filtering, caching
│   ├── download.rs      # HTTP download with retries
│   ├── font_files.rs    # Filename mapping, sanitization
│   └── license.rs       # License acceptance tracking (SHA256 hashes)
├── repository/
│   └── index.rs         # Formula index loading, resolution
└── util/
    ├── extract.rs       # ZIP/tar.gz extraction
    └── paths.rs         # Platform font directories
```

## Key Concepts

### Formulas
YAML files defining how to download/install a font:
- Located in `~/.config/fontxide/formulas/Formulas/`
- Indexed by `formula_index.yml` and `formula_filename_index.yml`
- Contain URLs, font metadata, style mappings

### Manifests
User-created YAML files for batch installation:
```yaml
Roboto:
  - Regular
  - Bold
Fira Sans Light:
  - Regular
  - Italic
```

### Style Computation
When manifest specifies "Fira Sans Light" with styles ["Regular", "Italic"]:
- Extracts weight suffix ("Light") from family name
- Transforms "Regular" → "light", "Italic" → "light_italic"
- Matches against formula's style definitions

### Caching
- Downloads are cached by URL signature during a session
- Same font formula downloaded once even for multiple variants
- Cache key: `urls|sha256|format_hint`

## Recent Changes (Nov 2025)

1. **Fixed multi-file caching** - Google Fonts (direct .ttf downloads) now cached properly
2. **Fixed style filtering** - Exact style matching instead of substring contains
3. **Added manifest sorting** - Font variants grouped together in output
4. **Added weight suffix extraction** - "Fira Sans Light" + "Regular" → "light"

## Test Coverage

Current: **25.77%** (158/613 lines)

Well covered:
- `license.rs` (100%) - License tracking
- `extract.rs` (97.6%) - Archive extraction

Not covered (needs mocking):
- `download.rs` - HTTP downloads
- `install.rs` - Core install flow
- `config.rs` - Config loading

## Environment Variables

```bash
FONTXIDE_FONTS=/path/to/fonts      # Font install directory
FONTXIDE_FORMULAS=/path/to/formulas # Formula repository
FONTXIDE_CONFIG=/path/to/config    # Config file path
```

## Example Usage

```bash
# Install single font
fontxide install Roboto

# Install from manifest
fontxide install manifest.yml -d ./fonts -y

# Dry run
fontxide install Roboto --dry-run

# Check status
fontxide status Roboto

# List available fonts
fontxide list

# Show font directory
fontxide where
```

## Test Fixtures

Located in `tests/fixtures/`:
- `test_formula.yml` - Minimal formula for tests
- `test_manifest.yml` - Minimal manifest for tests
