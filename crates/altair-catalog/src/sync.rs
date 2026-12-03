use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

/// Remote catalog release manifest (`manifest.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogManifest {
    pub version: String,
    pub sha256: String,
    pub catalog_url: String,
    pub app_count: usize,
    pub generated_at: String,
}

/// Default community catalog manifest URL (can be overridden in Settings).
pub const DEFAULT_CATALOG_MANIFEST_URL: &str = "https://raw.githubusercontent.com/dcryptoniun/AltairAppStore/main/assets/catalog/manifest.json";

/// Result of checking & applying a remote `catalog.sqlite.zst` update.
#[derive(Debug, Clone)]
pub enum SyncOutcome {
    UpToDate(String),
    NoRemoteFeed(String),
    Updated { version: String, bytes: usize },
}

/// Verifies a SHA-256 hex digest and decompresses a `.zst` SQLite catalog atomically to `dest_sqlite`.
pub fn verify_and_install_zst(
    compressed_bytes: &[u8],
    expected_sha256: &str,
    dest_sqlite: &Path,
) -> Result<usize> {
    let mut hasher = Sha256::new();
    hasher.update(compressed_bytes);
    let actual_hex = hex::encode(hasher.finalize());

    if !expected_sha256.trim().is_empty()
        && !actual_hex.eq_ignore_ascii_case(expected_sha256.trim())
    {
        return Err(anyhow!(
            "Catalog checksum mismatch: expected {expected_sha256}, got {actual_hex}"
        ));
    }

    let decompressed =
        zstd::stream::decode_all(compressed_bytes).context("Failed to zstd-decompress catalog")?;
    if !decompressed.starts_with(b"SQLite format 3\0") {
        return Err(anyhow!(
            "Decompressed catalog is not a valid SQLite 3 database"
        ));
    }

    if let Some(parent) = dest_sqlite.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp_path = dest_sqlite.with_extension("sqlite.tmp");
    std::fs::write(&tmp_path, &decompressed)?;
    std::fs::rename(&tmp_path, dest_sqlite)?;
    Ok(decompressed.len())
}

/// Fetches `manifest.json` and updates the local SQLite catalog if a newer version is available.
pub async fn sync_from_manifest(
    client: &reqwest::Client,
    manifest_url: &str,
    current_version: Option<&str>,
    dest_sqlite: &Path,
) -> Result<SyncOutcome> {
    let resp = client.get(manifest_url).send().await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(SyncOutcome::NoRemoteFeed(
            current_version.unwrap_or("bundled").to_string(),
        ));
    }
    let manifest: CatalogManifest = resp.error_for_status()?.json().await?;

    if current_version == Some(manifest.version.as_str()) {
        return Ok(SyncOutcome::UpToDate(manifest.version));
    }

    let bytes = client
        .get(&manifest.catalog_url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;

    let installed_bytes = verify_and_install_zst(&bytes, &manifest.sha256, dest_sqlite)?;
    Ok(SyncOutcome::Updated {
        version: manifest.version,
        bytes: installed_bytes,
    })
}
