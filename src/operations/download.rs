//! HTTP download functionality with checksum verification.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};
use reqwest::blocking::Client;
use sha2::{Digest, Sha256};

/// HTTP client wrapper for downloading font resources.
#[derive(Clone)]
pub struct Downloader {
    client: Client,
}

impl Downloader {
    /// Creates a new downloader with specified timeouts.
    ///
    /// # Arguments
    /// * `connect_timeout` - Maximum time to establish connection
    /// * `timeout` - Maximum time for the entire request
    pub fn with_timeouts(connect_timeout: Duration, timeout: Duration) -> Result<Self> {
        let client = Client::builder()
            .connect_timeout(connect_timeout)
            .timeout(timeout)
            .build()?;
        Ok(Self { client })
    }

    /// Downloads a file from one of the provided URLs.
    ///
    /// Tries each URL in order until one succeeds. If `expected_sha` is provided,
    /// verifies the downloaded file's SHA256 checksum.
    ///
    /// # Arguments
    /// * `urls` - List of URLs to try in order
    /// * `expected_sha` - Optional SHA256 hex digest for verification
    ///
    /// # Returns
    /// Path to the downloaded temporary file.
    pub fn download(&self, urls: &[String], expected_sha: Option<&str>) -> Result<PathBuf> {
        let mut last_err = None;
        for url in urls {
            match self.fetch_single(url, expected_sha) {
                Ok(p) => return Ok(p),
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or_else(|| anyhow::anyhow!("No URL attempted")))
    }

    /// Downloads a single URL to a temporary file.
    fn fetch_single(&self, url: &str, expected_sha: Option<&str>) -> Result<PathBuf> {
        let filename = url
            .split('/')
            .next_back()
            .filter(|s| !s.is_empty())
            .unwrap_or("download.bin");
        let ts = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let dir = std::env::temp_dir().join(format!("fontxide-{}-{}", std::process::id(), ts));
        fs::create_dir_all(&dir)?;
        let dest = dir.join(filename);

        let mut resp = self
            .client
            .get(url)
            .send()
            .with_context(|| format!("Failed downloading {}", url))?;
        let mut file = fs::File::create(&dest)
            .with_context(|| format!("Unable to create {}", dest.display()))?;
        resp.copy_to(&mut file)?;

        if let Some(exp) = expected_sha
            && !verify_sha(&dest, exp)?
        {
            return Err(anyhow::anyhow!("Checksum mismatch for {}", url));
        }

        Ok(dest)
    }
}

/// Verifies a file's SHA256 checksum against an expected hex digest.
fn verify_sha(path: &Path, expected: &str) -> Result<bool> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)?;
    let digest = hasher.finalize();
    Ok(hex::encode(digest) == expected.to_lowercase())
}
