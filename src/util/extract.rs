//! Archive extraction utilities for ZIP and tar.gz formats.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow};
use flate2::read::GzDecoder;
use tar::Archive as TarArchive;
use zip::ZipArchive;

/// Extracts an archive to a destination directory.
///
/// Supports ZIP and tar.gz formats. The format can be auto-detected from the
/// file extension or explicitly specified via `format_hint`.
///
/// # Arguments
/// * `archive` - Path to the archive file
/// * `dest` - Destination directory for extracted files
/// * `format_hint` - Optional format override ("zip", "tar.gz", "tgz")
///
/// # Returns
/// List of paths to extracted files.
pub fn extract_with_hint(
    archive: &Path,
    dest: &Path,
    format_hint: Option<&str>,
) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(dest)?;
    let file = fs::File::open(archive)?;
    let format = format_hint
        .map(|s| s.to_lowercase())
        .or_else(|| {
            archive
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_lowercase())
        })
        .unwrap_or_default();

    match format.as_str() {
        "zip" => extract_zip(file, dest),
        "tar.gz" | "tgz" | "gz"
            if archive.to_string_lossy().contains(".tar.") || format_hint.is_some() =>
        {
            extract_targz(file, dest)
        }
        _ if archive.to_string_lossy().ends_with(".tar.gz") => extract_targz(file, dest),
        _ => Err(anyhow!(
            "Unsupported archive format for {}",
            archive.display()
        )),
    }
}

/// Extracts a ZIP archive.
fn extract_zip(file: fs::File, dest: &Path) -> Result<Vec<PathBuf>> {
    let mut archive = ZipArchive::new(file)?;
    let mut paths = Vec::new();
    for i in 0..archive.len() {
        let mut zip_file = archive.by_index(i)?;
        let out_path = dest.join(zip_file.mangled_name());
        if zip_file.name().ends_with('/') {
            fs::create_dir_all(&out_path)?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out_file = fs::File::create(&out_path)?;
        std::io::copy(&mut zip_file, &mut out_file)?;
        paths.push(out_path);
    }
    Ok(paths)
}

/// Extracts a tar.gz archive.
fn extract_targz(file: fs::File, dest: &Path) -> Result<Vec<PathBuf>> {
    let mut archive = TarArchive::new(GzDecoder::new(file));
    let mut paths = Vec::new();
    archive
        .unpack(dest)
        .with_context(|| "Failed to unpack tar.gz")?;
    for entry in walkdir::WalkDir::new(dest) {
        let entry = entry?;
        if entry.file_type().is_file() {
            paths.push(entry.path().to_path_buf());
        }
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    #[test]
    fn extracts_zip_archive() {
        let dir = tempdir().unwrap();
        let zip_path = dir.path().join("test.zip");

        // Create a simple ZIP
        {
            let file = fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            zip.start_file::<_, ()>("hello.txt", zip::write::FileOptions::default())
                .unwrap();
            zip.write_all(b"hello world").unwrap();
            zip.finish().unwrap();
        }

        let out_dir = dir.path().join("out");
        let files = extract_with_hint(&zip_path, &out_dir, None).unwrap();

        assert_eq!(files.len(), 1);
        assert_eq!(fs::read_to_string(&files[0]).unwrap(), "hello world");
    }

    #[test]
    fn extracts_targz_archive() {
        let dir = tempdir().unwrap();
        let tar_path = dir.path().join("test.tar.gz");

        // Create a simple tar.gz
        {
            let file = fs::File::create(&tar_path).unwrap();
            let enc = flate2::write::GzEncoder::new(file, flate2::Compression::default());
            let mut tar = tar::Builder::new(enc);
            let mut header = tar::Header::new_gnu();
            let data = b"tar content";
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append_data(&mut header, "file.txt", &data[..]).unwrap();
            tar.finish().unwrap();
        }

        let out_dir = dir.path().join("out");
        let files = extract_with_hint(&tar_path, &out_dir, Some("tar.gz")).unwrap();

        assert_eq!(files.len(), 1);
        assert_eq!(fs::read_to_string(&files[0]).unwrap(), "tar content");
    }

    #[test]
    fn rejects_unsupported_format() {
        let dir = tempdir().unwrap();
        let txt_path = dir.path().join("file.txt");
        fs::write(&txt_path, "not an archive").unwrap();

        let out_dir = dir.path().join("out");
        let result = extract_with_hint(&txt_path, &out_dir, None);

        assert!(result.is_err());
    }
}
