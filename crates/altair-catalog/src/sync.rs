use crate::db::CatalogDb;
use anyhow::{Context, Result, anyhow};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_MANIFEST_BYTES: usize = 512 * 1024;
const MAX_COMPRESSED_BYTES: usize = 64 * 1024 * 1024;
const MAX_DECOMPRESSED_BYTES: usize = 256 * 1024 * 1024;
const HTTP_REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

static CATALOG_SYNC_LOCK: LazyLock<tokio::sync::Mutex<()>> =
    LazyLock::new(|| tokio::sync::Mutex::new(()));

/// Remote catalog release manifest (`manifest.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogManifest {
    pub version: String,
    pub sha256: String,
    pub catalog_url: String,
    pub app_count: usize,
    pub generated_at: String,
}

/// Default community catalog manifest URL (hosted by `dcryptoniun/altair-catalog`, overridable in Settings).
pub const DEFAULT_CATALOG_MANIFEST_URL: &str =
    "https://github.com/dcryptoniun/altair-catalog/releases/latest/download/manifest.json";

/// Result of checking & applying a remote `catalog.sqlite.zst` update.
#[derive(Debug, Clone)]
pub enum SyncOutcome {
    UpToDate(String),
    NoRemoteFeed(String),
    Updated { version: String, bytes: usize },
}

fn is_valid_sha256_hex(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.len() == 64 && trimmed.chars().all(|c| c.is_ascii_hexdigit())
}

/// Validates that catalog sync URLs strictly use HTTPS (allowing loopback HTTP only under unit tests).
pub fn validate_sync_url(raw_url: &str) -> Result<reqwest::Url> {
    let parsed = reqwest::Url::parse(raw_url.trim())
        .with_context(|| format!("Invalid catalog URL: {raw_url}"))?;
    match parsed.scheme() {
        "https" => Ok(parsed),
        #[cfg(test)]
        "http" if matches!(parsed.host_str(), Some("127.0.0.1" | "localhost")) => Ok(parsed),
        other => Err(anyhow!(
            "Unsupported catalog URL scheme '{other}' (HTTPS required)"
        )),
    }
}

async fn read_bounded_response(mut resp: reqwest::Response, max_bytes: usize) -> Result<Vec<u8>> {
    validate_sync_url(resp.url().as_str())?;
    if let Some(len) = resp.content_length()
        && len > max_bytes as u64
    {
        return Err(anyhow!(
            "Remote catalog payload exceeds size limit ({len} > {max_bytes} bytes)"
        ));
    }

    let mut out = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        if out.len().saturating_add(chunk.len()) > max_bytes {
            return Err(anyhow!(
                "Remote catalog payload exceeded maximum allowed size ({max_bytes} bytes)"
            ));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

fn unique_sibling_path(dest: &Path, suffix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("catalog.sqlite");
    let pid = std::process::id();
    dest.with_file_name(format!(".{file_name}.{pid}.{nanos}.{suffix}"))
}

fn remove_sqlite_sidecars(dest_sqlite: &Path) {
    let base = dest_sqlite.to_string_lossy();
    for suffix in ["-wal", "-shm", "-journal"] {
        let p = PathBuf::from(format!("{base}{suffix}"));
        if p.exists() {
            let _ = std::fs::remove_file(&p);
        }
    }
    for ext in ["sqlite-wal", "sqlite-shm", "sqlite-journal"] {
        let p = dest_sqlite.with_extension(ext);
        if p.exists() {
            let _ = std::fs::remove_file(&p);
        }
    }
}

fn is_stale_backup_name(fname: &str, base_name: &str) -> bool {
    let dot_prefix = format!(".{base_name}.");
    let legacy_prefix = format!("{base_name}.bak");
    (fname.starts_with(&dot_prefix) && fname.ends_with(".bak")) || fname.starts_with(&legacy_prefix)
}

fn parse_feed_version_tuple(raw: &str) -> Option<(u32, u32, u32, u64)> {
    let trimmed = raw.trim().trim_start_matches('v');
    let (date_part, build_part) = trimmed.split_once('-')?;
    let mut segs = date_part.split('.');
    let y = segs.next()?.parse::<u32>().ok()?;
    let m = segs.next()?.parse::<u32>().ok()?;
    let d = segs.next()?.parse::<u32>().ok()?;
    if segs.next().is_some() {
        return None;
    }
    let build = build_part.parse::<u64>().ok()?;
    Some((y, m, d, build))
}

struct TempCleanupGuard(Option<PathBuf>);

impl Drop for TempCleanupGuard {
    fn drop(&mut self) {
        if let Some(p) = self.0.take()
            && p.exists()
        {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn decompress_and_stage_sqlite(
    compressed_bytes: &[u8],
    expected_sha256: &str,
    dest_sqlite: &Path,
) -> Result<(PathBuf, usize)> {
    if compressed_bytes.len() > MAX_COMPRESSED_BYTES {
        return Err(anyhow!(
            "Compressed catalog exceeds limit ({} bytes)",
            compressed_bytes.len()
        ));
    }

    let expected = expected_sha256.trim();
    if !is_valid_sha256_hex(expected) {
        return Err(anyhow!(
            "Catalog manifest missing a valid 64-character SHA-256 checksum"
        ));
    }

    let mut hasher = Sha256::new();
    hasher.update(compressed_bytes);
    let actual_hex = hex::encode(hasher.finalize());
    if !actual_hex.eq_ignore_ascii_case(expected) {
        return Err(anyhow!(
            "Catalog checksum mismatch: expected {expected}, got {actual_hex}"
        ));
    }

    if let Some(parent) = dest_sqlite.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp_path = unique_sibling_path(dest_sqlite, "tmp");
    let mut tmp_guard = TempCleanupGuard(Some(tmp_path.clone()));

    let mut decoder = zstd::stream::read::Decoder::new(std::io::Cursor::new(compressed_bytes))
        .context("Failed to initialize zstd catalog stream")?;
    decoder
        .window_log_max(25)
        .context("Failed to configure zstd decompression memory limit")?;
    let mut limited = decoder.take((MAX_DECOMPRESSED_BYTES + 1) as u64);
    let mut out_file =
        std::fs::File::create(&tmp_path).context("Failed to create staged catalog file")?;

    let mut total_written = 0usize;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = limited
            .read(&mut buf)
            .context("Failed while decompressing catalog archive")?;
        if n == 0 {
            break;
        }
        total_written = total_written.saturating_add(n);
        if total_written > MAX_DECOMPRESSED_BYTES {
            return Err(anyhow!(
                "Decompressed catalog exceeded maximum allowed size ({MAX_DECOMPRESSED_BYTES} bytes)"
            ));
        }
        out_file.write_all(&buf[..n])?;
    }
    out_file.sync_all()?;
    drop(out_file);

    validate_staged_sqlite(&tmp_path)?;

    // Hand ownership of staged file back to caller.
    tmp_guard.0 = None;
    Ok((tmp_path, total_written))
}

fn validate_staged_sqlite(sqlite_path: &Path) -> Result<()> {
    let mut header = [0u8; 16];
    {
        let mut f = std::fs::File::open(sqlite_path)?;
        f.read_exact(&mut header)
            .context("Decompressed catalog is shorter than SQLite header")?;
    }
    if &header != b"SQLite format 3\0" {
        return Err(anyhow!(
            "Decompressed catalog is not a valid SQLite 3 database"
        ));
    }

    let conn = Connection::open_with_flags(sqlite_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .context("Failed to open staged catalog read-only")?;
    let _ = conn.execute_batch("PRAGMA trusted_schema = OFF;");

    let integrity: String = conn
        .query_row("PRAGMA integrity_check;", [], |r| r.get(0))
        .context("Failed to execute SQLite integrity_check")?;
    if !integrity.eq_ignore_ascii_case("ok") {
        return Err(anyhow!(
            "Staged catalog failed integrity_check: {integrity}"
        ));
    }

    let table_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('apps', 'apps_fts', 'starter_packs', 'meta');",
            [],
            |r| r.get(0),
        )
        .context("Failed to inspect catalog schema tables")?;
    if table_count < 4 {
        drop(conn);
        remove_sqlite_sidecars(sqlite_path);
        return Err(anyhow!(
            "Staged catalog is missing required Altair schema tables"
        ));
    }
    let app_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM apps;", [], |r| r.get(0))
        .context("Failed to count rows in staged catalog apps table")?;
    drop(conn);
    remove_sqlite_sidecars(sqlite_path);
    if app_count <= 0 {
        return Err(anyhow!("Staged catalog contains zero apps"));
    }
    Ok(())
}

/// Replaces `dest_sqlite` with `staged_path`, retaining a recoverable backup path if `dest_sqlite` existed.
fn install_staged_returning_backup(
    staged_path: &Path,
    dest_sqlite: &Path,
) -> Result<Option<PathBuf>> {
    remove_sqlite_sidecars(dest_sqlite);
    let backup_path = if dest_sqlite.exists() {
        let bak = unique_sibling_path(dest_sqlite, "bak");
        std::fs::rename(dest_sqlite, &bak)
            .with_context(|| format!("Failed to back up live catalog to {}", bak.display()))?;
        Some(bak)
    } else {
        None
    };

    if let Err(err) = std::fs::rename(staged_path, dest_sqlite) {
        if let Some(bak) = &backup_path {
            let _ = std::fs::rename(bak, dest_sqlite);
        }
        return Err(err).context("Failed to move validated catalog into place");
    }
    Ok(backup_path)
}

fn rollback_from_backup(dest_sqlite: &Path, backup_path: Option<PathBuf>) {
    remove_sqlite_sidecars(dest_sqlite);
    if dest_sqlite.exists() {
        let _ = std::fs::remove_file(dest_sqlite);
    }
    if let Some(bak) = backup_path
        && bak.exists()
    {
        let _ = std::fs::rename(&bak, dest_sqlite);
    }
}

/// Verifies a SHA-256 hex digest, validates SQLite integrity/schema, and installs a `.zst` catalog atomically.
pub fn verify_and_install_zst(
    compressed_bytes: &[u8],
    expected_sha256: &str,
    dest_sqlite: &Path,
) -> Result<usize> {
    let (tmp_path, total_written) =
        decompress_and_stage_sqlite(compressed_bytes, expected_sha256, dest_sqlite)?;
    let _tmp_guard = TempCleanupGuard(Some(tmp_path.clone()));
    let backup = install_staged_returning_backup(&tmp_path, dest_sqlite)?;
    if let Some(bak) = backup
        && bak.exists()
    {
        let _ = std::fs::remove_file(bak);
    }
    if let (Some(parent), Some(base_name)) = (
        dest_sqlite.parent(),
        dest_sqlite.file_name().and_then(|n| n.to_str()),
    ) && let Ok(entries) = std::fs::read_dir(parent)
    {
        for entry in entries.flatten() {
            if let Some(fname) = entry.file_name().to_str()
                && is_stale_backup_name(fname, base_name)
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    Ok(total_written)
}

async fn fetch_manifest_and_archive(
    client: &reqwest::Client,
    manifest_url: &str,
    current_version: Option<&str>,
) -> Result<Result<(CatalogManifest, Vec<u8>), SyncOutcome>> {
    let manifest_parsed = validate_sync_url(manifest_url)?;
    let resp = client
        .get(manifest_parsed)
        .timeout(HTTP_REQUEST_TIMEOUT)
        .send()
        .await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Err(SyncOutcome::NoRemoteFeed(
            current_version.unwrap_or("bundled").to_string(),
        )));
    }
    let resp = resp.error_for_status()?;
    let manifest_bytes = read_bounded_response(resp, MAX_MANIFEST_BYTES).await?;
    let manifest: CatalogManifest =
        serde_json::from_slice(&manifest_bytes).context("Invalid remote catalog manifest JSON")?;

    if manifest.version.trim().is_empty() {
        return Err(anyhow!("Remote catalog manifest missing version"));
    }
    if !is_valid_sha256_hex(&manifest.sha256) {
        return Err(anyhow!(
            "Remote catalog manifest missing valid SHA-256 checksum"
        ));
    }
    if let Some(cur) = current_version {
        if cur == manifest.version.as_str() {
            return Ok(Err(SyncOutcome::UpToDate(manifest.version)));
        }
        if let (Some(cur_v), Some(new_v)) = (
            parse_feed_version_tuple(cur),
            parse_feed_version_tuple(&manifest.version),
        ) && new_v < cur_v
        {
            return Err(anyhow!(
                "Refusing catalog downgrade from {cur} to older feed version {}",
                manifest.version
            ));
        }
    }

    let archive_url = validate_sync_url(&manifest.catalog_url)?;
    let archive_resp = client
        .get(archive_url)
        .timeout(HTTP_REQUEST_TIMEOUT)
        .send()
        .await?
        .error_for_status()?;
    let bytes = read_bounded_response(archive_resp, MAX_COMPRESSED_BYTES).await?;
    Ok(Ok((manifest, bytes)))
}

/// Fetches `manifest.json` and updates the local SQLite catalog if a newer version is available.
pub async fn sync_from_manifest(
    client: &reqwest::Client,
    manifest_url: &str,
    current_version: Option<&str>,
    dest_sqlite: &Path,
) -> Result<SyncOutcome> {
    let _flight = CATALOG_SYNC_LOCK.lock().await;
    let (manifest, bytes) =
        match fetch_manifest_and_archive(client, manifest_url, current_version).await? {
            Ok(pair) => pair,
            Err(outcome) => return Ok(outcome),
        };

    let installed_bytes = verify_and_install_zst(&bytes, &manifest.sha256, dest_sqlite)?;
    Ok(SyncOutcome::Updated {
        version: manifest.version,
        bytes: installed_bytes,
    })
}

/// Windows-safe remote catalog sync that releases the open SQLite handle only after validating
/// the staged candidate, rolls back on swap or reopen failure, and guarantees `guard.reopen` checks.
pub async fn sync_catalog_into_db(
    client: &reqwest::Client,
    manifest_url: &str,
    current_version: Option<&str>,
    db: &Mutex<CatalogDb>,
    dest_sqlite: &Path,
) -> Result<SyncOutcome> {
    let _flight = CATALOG_SYNC_LOCK.lock().await;
    let (manifest, bytes) =
        match fetch_manifest_and_archive(client, manifest_url, current_version).await? {
            Ok(pair) => pair,
            Err(outcome) => return Ok(outcome),
        };

    let expected_sha = manifest.sha256.clone();
    let dest_clone = dest_sqlite.to_path_buf();
    let (tmp_path, installed_bytes) = tokio::task::spawn_blocking(move || {
        decompress_and_stage_sqlite(&bytes, &expected_sha, &dest_clone)
    })
    .await
    .map_err(|e| anyhow!("Catalog decompression worker failed: {e}"))??;
    let _tmp_guard = TempCleanupGuard(Some(tmp_path.clone()));

    let mut guard = db
        .lock()
        .map_err(|_| anyhow!("Catalog database mutex was poisoned"))?;
    guard.release_for_swap()?;

    let backup = match install_staged_returning_backup(&tmp_path, dest_sqlite) {
        Ok(bak) => bak,
        Err(err) => {
            let _ = guard.reopen(dest_sqlite);
            return Err(err);
        }
    };

    if let Err(reopen_err) = guard.reopen(dest_sqlite) {
        rollback_from_backup(dest_sqlite, backup);
        let recovery_res = guard.reopen(dest_sqlite);
        return match recovery_res {
            Ok(()) => Err(anyhow!(
                "Failed to reopen synced catalog (restored previous catalog): {reopen_err}"
            )),
            Err(rec_err) => Err(anyhow!(
                "Catalog swap failed ({reopen_err}) and fallback reopen failed ({rec_err})"
            )),
        };
    }

    if let Some(bak) = backup
        && bak.exists()
    {
        let _ = std::fs::remove_file(bak);
    }
    if let (Some(parent), Some(base_name)) = (
        dest_sqlite.parent(),
        dest_sqlite.file_name().and_then(|n| n.to_str()),
    ) && let Ok(entries) = std::fs::read_dir(parent)
    {
        for entry in entries.flatten() {
            if let Some(fname) = entry.file_name().to_str()
                && is_stale_backup_name(fname, base_name)
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    Ok(SyncOutcome::Updated {
        version: manifest.version,
        bytes: installed_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_valid_zst_catalog(app_slug: &str) -> (Vec<u8>, String) {
        let dir = unique_sibling_path(&std::env::temp_dir().join("catalog.sqlite"), "gen");
        std::fs::create_dir_all(&dir).unwrap();
        let raw_db = dir.join("source.sqlite");
        {
            let mut db = CatalogDb::open(&raw_db).unwrap();
            let seeded = crate::tests::seed_test_catalog(&mut db);
            assert!(seeded > 0);
            let _ = app_slug;
        }
        let sql_bytes = std::fs::read(&raw_db).unwrap();
        let compressed = zstd::stream::encode_all(sql_bytes.as_slice(), 3).unwrap();
        let mut hasher = Sha256::new();
        hasher.update(&compressed);
        let sha = hex::encode(hasher.finalize());
        let _ = std::fs::remove_dir_all(dir);
        (compressed, sha)
    }

    #[test]
    fn rejects_empty_and_malformed_checksums() {
        let dir = std::env::temp_dir().join(format!("altair_sync_empty_{}", std::process::id()));
        let dest = dir.join("catalog.sqlite");
        let (zst, _) = build_valid_zst_catalog("vlc");

        assert!(verify_and_install_zst(&zst, "", &dest).is_err());
        assert!(verify_and_install_zst(&zst, "not-hex", &dest).is_err());
        assert!(!dest.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rejects_http_urls_in_production_check() {
        assert!(validate_sync_url("https://github.com/dcryptoniun/altair-catalog/releases/latest/download/manifest.json").is_ok());
        assert!(validate_sync_url("http://example.com/manifest.json").is_err());
        assert!(validate_sync_url("file:///C:/temp/manifest.json").is_err());
    }

    #[test]
    fn rejects_corrupt_sqlite_without_disturbing_existing_db() {
        let dir = std::env::temp_dir().join(format!("altair_sync_corrupt_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("catalog.sqlite");
        {
            let mut existing = CatalogDb::open(&dest).unwrap();
            crate::tests::seed_test_catalog(&mut existing);
        }
        let original_len = std::fs::metadata(&dest).unwrap().len();

        let bad_payload = b"SQLite format 3\0CORRUPT_DATABASE_BODY";
        let compressed = zstd::stream::encode_all(bad_payload.as_slice(), 3).unwrap();
        let mut hasher = Sha256::new();
        hasher.update(&compressed);
        let sha = hex::encode(hasher.finalize());

        assert!(verify_and_install_zst(&compressed, &sha, &dest).is_err());
        assert_eq!(std::fs::metadata(&dest).unwrap().len(), original_len);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn verifies_replaces_existing_and_removes_stale_sidecars() {
        let dir = std::env::temp_dir().join(format!("altair_sync_ok_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("catalog.sqlite");
        {
            let mut db = CatalogDb::open(&dest).unwrap();
            crate::tests::seed_test_catalog(&mut db);
        }
        let wal = PathBuf::from(format!("{}-wal", dest.to_string_lossy()));
        let shm = PathBuf::from(format!("{}-shm", dest.to_string_lossy()));
        std::fs::write(&wal, b"stale wal").unwrap();
        std::fs::write(&shm, b"stale shm").unwrap();

        let (zst, sha) = build_valid_zst_catalog("vlc");
        let bytes = verify_and_install_zst(&zst, &sha, &dest).unwrap();
        assert!(bytes > 1024);
        assert!(!wal.exists());
        assert!(!shm.exists());

        let reopened = CatalogDb::open(&dest).unwrap();
        assert_eq!(reopened.stats().unwrap().curated_count, 5);
        let _ = std::fs::remove_dir_all(dir);
    }
}
