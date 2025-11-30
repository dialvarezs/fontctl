//! CLI integration tests for basic commands.

use assert_cmd::cargo::cargo_bin_cmd;
use predicates::str::contains;
use std::fs;
use std::io::Write;
use tempfile::tempdir;

#[test]
fn where_command_prints_path() {
    let dir = tempdir().unwrap();

    cargo_bin_cmd!("fontxide")
        .arg("where")
        .env(
            "FONTXIDE_FONTS",
            dir.path().join("fonts").to_string_lossy().to_string(),
        )
        .env(
            "FONTXIDE_FORMULAS",
            dir.path().join("formulas").to_string_lossy().to_string(),
        )
        .assert()
        .success()
        .stdout(contains("fonts"));
}

#[test]
fn status_reports_not_installed() {
    let dir = tempdir().unwrap();

    cargo_bin_cmd!("fontxide")
        .arg("status")
        .arg("nonexistent_font")
        .env(
            "FONTXIDE_FONTS",
            dir.path().join("fonts").to_string_lossy().to_string(),
        )
        .env(
            "FONTXIDE_FORMULAS",
            dir.path().join("formulas").to_string_lossy().to_string(),
        )
        .assert()
        .success()
        .stdout(contains("not installed"));
}

#[test]
fn list_with_empty_index_shows_nothing() {
    let dir = tempdir().unwrap();
    let formulas = dir.path().join("formulas");
    fs::create_dir_all(&formulas).unwrap();

    // Create empty indexes
    fs::write(formulas.join("formula_index.yml"), "{}\n").unwrap();
    fs::write(formulas.join("formula_filename_index.yml"), "{}\n").unwrap();

    cargo_bin_cmd!("fontxide")
        .arg("list")
        .env(
            "FONTXIDE_FONTS",
            dir.path().join("fonts").to_string_lossy().to_string(),
        )
        .env("FONTXIDE_FORMULAS", formulas.to_string_lossy().to_string())
        .assert()
        .success();
}

#[test]
fn dry_run_shows_download_plan() {
    let dir = tempdir().unwrap();
    let formulas = dir.path().join("formulas");
    fs::create_dir_all(&formulas).unwrap();

    // Create minimal index
    fs::write(
        formulas.join("formula_index.yml"),
        "testfont: Formulas/testfont.yml\n",
    )
    .unwrap();
    fs::write(
        formulas.join("formula_filename_index.yml"),
        "testfont: Formulas/testfont.yml\n",
    )
    .unwrap();

    // Create formula directory and file
    let formulas_dir = formulas.join("Formulas");
    fs::create_dir_all(&formulas_dir).unwrap();
    let mut f = fs::File::create(formulas_dir.join("testfont.yml")).unwrap();
    writeln!(f, "name: TestFont\nresources:\n  default:\n    urls: ['https://example.com/font.zip']\nfonts: []").unwrap();

    cargo_bin_cmd!("fontxide")
        .arg("install")
        .arg("testfont")
        .arg("--dry-run")
        .arg("--accept-all")
        .arg("--dest")
        .arg(dir.path().join("fonts").to_string_lossy().to_string())
        .env("FONTXIDE_FORMULAS", formulas.to_string_lossy().to_string())
        .assert()
        .success()
        .stdout(contains("[dry-run] would download"));
}

#[test]
fn help_shows_usage() {
    cargo_bin_cmd!("fontxide")
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("install"))
        .stdout(contains("list"))
        .stdout(contains("status"));
}
