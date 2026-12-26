use anyhow::{Context, Result, anyhow};
use rusqlite::Connection;
use std::collections::HashSet;
use std::fs::File;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use zip::ZipArchive;

use crate::db::CatalogDb;

/// Official Microsoft WinGet CDN index package (`source2.msix`).
pub const WINGET_SOURCE2_URL: &str = "https://cdn.winget.microsoft.com/cache/source2.msix";
/// Bounded compressed MSIX download limit (`64 MiB`).
pub const MAX_SOURCE2_MSIX_BYTES: usize = 64 * 1024 * 1024;
/// Bounded extracted SQLite DB size limit (`256 MiB`).
pub const MAX_SOURCE2_DB_BYTES: u64 = 256 * 1024 * 1024;
const SOURCE2_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(120);

/// Minimal package record extracted from WinGet's SQLite index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WingetIndexPackage {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub moniker: String,
    pub tags: Vec<String>,
}

/// Locates Microsoft Desktop App Installer's already-cached local SQLite index if present.
pub fn find_local_winget_db() -> Option<PathBuf> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")?;
    let base = PathBuf::from(local_app_data)
        .join("Packages")
        .join("Microsoft.DesktopAppInstaller_8wekyb3d8bbwe")
        .join("LocalState")
        .join("Microsoft.Winget.Source_8wekyb3d8bbwe");
    for candidate in ["installed.db", "source.db", "index.db"] {
        let p = base.join(candidate);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

/// Extracts the inner SQLite index (`Public/index.db` or `*.db`) from a `source2.msix` ZIP archive.
/// Stages into `db.tmp`, enforces decompression caps, verifies SQLite integrity, and atomically replaces
/// `dest_db_path` so corrupted archives never overwrite the last known-good index.
pub fn extract_db_from_msix_bytes(bytes: &[u8], dest_db_path: &Path) -> Result<PathBuf> {
    if bytes.len() > MAX_SOURCE2_MSIX_BYTES {
        return Err(anyhow!(
            "WinGet source2.msix exceeds size limit ({} > {MAX_SOURCE2_MSIX_BYTES} bytes)",
            bytes.len()
        ));
    }
    if let Some(parent) = dest_db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let reader = Cursor::new(bytes);
    let mut archive = ZipArchive::new(reader).context("Invalid source2.msix zip archive")?;

    let mut target_index = None;
    for idx in 0..archive.len() {
        let file = archive.by_index(idx)?;
        if file.is_dir() || file.enclosed_name().is_none() {
            continue;
        }
        let name = file.name()?.to_ascii_lowercase();
        if name.ends_with("index.db") || name.ends_with(".db") {
            target_index = Some(idx);
            if name.ends_with("index.db") {
                break;
            }
        }
    }

    let idx = target_index.ok_or_else(|| anyhow!("No .db file found inside source2.msix"))?;
    let entry = archive.by_index(idx)?;
    if entry.size() > MAX_SOURCE2_DB_BYTES {
        return Err(anyhow!(
            "Extracted WinGet index.db exceeds size limit ({} > {MAX_SOURCE2_DB_BYTES} bytes)",
            entry.size()
        ));
    }

    let tmp_path = dest_db_path.with_extension("db.tmp");
    let extract_res: Result<()> = (|| {
        let mut bounded = entry.take(MAX_SOURCE2_DB_BYTES + 1);
        let mut out = File::create(&tmp_path)?;
        let copied = std::io::copy(&mut bounded, &mut out)?;
        if copied > MAX_SOURCE2_DB_BYTES || copied == 0 {
            return Err(anyhow!(
                "Extracted WinGet index.db had invalid size ({copied} bytes)"
            ));
        }
        out.flush()?;
        out.sync_all()?;

        let check_conn = Connection::open_with_flags(
            &tmp_path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        let status: String = check_conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if !status.eq_ignore_ascii_case("ok") {
            return Err(anyhow!(
                "Extracted WinGet SQLite failed integrity check: {status}"
            ));
        }
        Ok(())
    })();

    if let Err(err) = extract_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = altair_core::atomic_replace_file(&tmp_path, dest_db_path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    Ok(dest_db_path.to_path_buf())
}

/// Streams a bounded `source2.msix` payload over HTTPS with explicit size and timeout caps.
pub async fn download_bounded_winget_msix(client: &reqwest::Client) -> Result<Vec<u8>> {
    let mut resp = client
        .get(WINGET_SOURCE2_URL)
        .timeout(SOURCE2_DOWNLOAD_TIMEOUT)
        .send()
        .await
        .context("Failed to fetch WinGet source2.msix")?
        .error_for_status()
        .context("WinGet CDN returned HTTP error")?;

    if let Some(len) = resp.content_length()
        && len > MAX_SOURCE2_MSIX_BYTES as u64
    {
        return Err(anyhow!(
            "WinGet source2.msix content-length exceeds limit ({len} > {MAX_SOURCE2_MSIX_BYTES} bytes)"
        ));
    }

    let cap = resp
        .content_length()
        .map(|l| (l as usize).min(MAX_SOURCE2_MSIX_BYTES))
        .unwrap_or(8 * 1024 * 1024);
    let mut buf = Vec::with_capacity(cap);
    while let Some(chunk) = resp.chunk().await? {
        if buf.len().saturating_add(chunk.len()) > MAX_SOURCE2_MSIX_BYTES {
            return Err(anyhow!(
                "WinGet source2.msix download exceeded {MAX_SOURCE2_MSIX_BYTES} byte limit"
            ));
        }
        buf.extend_from_slice(&chunk);
    }
    if buf.is_empty() {
        return Err(anyhow!("Downloaded WinGet source2.msix is empty"));
    }
    Ok(buf)
}

/// Downloads `source2.msix` (bounded), extracts & validates `index.db`, and parses packages without touching `CatalogDb`.
pub async fn download_and_parse_source2(
    client: &reqwest::Client,
    dest_db_path: &Path,
    limit: Option<usize>,
) -> Result<Vec<WingetIndexPackage>> {
    let bytes = download_bounded_winget_msix(client).await?;
    let extracted_path = extract_db_from_msix_bytes(&bytes, dest_db_path)?;
    parse_winget_sqlite(&extracted_path, limit)
}

/// Parses WinGet packages from a WinGet index SQLite file (`source2.msix` or legacy `source.msix`).
pub fn parse_winget_sqlite(
    db_path: &Path,
    limit: Option<usize>,
) -> Result<Vec<WingetIndexPackage>> {
    let conn = Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .with_context(|| format!("Open WinGet SQLite DB at {db_path:?}"))?;

    let tables = list_tables(&conn)?;

    // WinGet v2 (`source2.msix`) flat `packages` table
    if tables.contains("packages") {
        let cols = list_columns(&conn, "packages")?;
        if cols.contains("id") && cols.contains("name") {
            let ver_col = if cols.contains("latest_version") {
                "latest_version"
            } else if cols.contains("version") {
                "version"
            } else {
                "''"
            };
            let pub_col = if cols.contains("publisher") {
                "publisher"
            } else {
                "''"
            };
            let mon_col = if cols.contains("moniker") {
                "moniker"
            } else {
                "''"
            };
            let tags_col = if cols.contains("tags") { "tags" } else { "''" };

            let mut sql = format!(
                "SELECT COALESCE(id, ''), COALESCE(name, ''), COALESCE({pub_col}, ''),
                        COALESCE({ver_col}, ''), COALESCE({mon_col}, ''), COALESCE({tags_col}, '')
                 FROM packages
                 WHERE id IS NOT NULL AND id != ''"
            );
            if let Some(max) = limit {
                sql.push_str(&format!(" LIMIT {max}"));
            }

            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map([], |row| {
                let tags_raw: String = row.get(5)?;
                let tags = tags_raw
                    .split([',', ';', ' '])
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .map(str::to_string)
                    .collect();
                Ok(WingetIndexPackage {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    publisher: row.get(2)?,
                    version: row.get(3)?,
                    moniker: row.get(4)?,
                    tags,
                })
            })?;

            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            return Ok(out);
        }
    }

    // Legacy WinGet v1 normalized tables (`ids`, `names`, `manifest`, `versions`)
    if tables.contains("ids") && tables.contains("names") && tables.contains("manifest") {
        let mut sql = String::from(
            "SELECT i.id, n.name, COALESCE(v.version, '')
             FROM manifest m
             JOIN ids i ON m.id = i.rowid
             JOIN names n ON m.name = n.rowid
             LEFT JOIN versions v ON m.version = v.rowid
             GROUP BY i.id",
        );
        if let Some(max) = limit {
            sql.push_str(&format!(" LIMIT {max}"));
        }

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let publisher = id.split('.').next().unwrap_or("WinGet").to_string();
            Ok(WingetIndexPackage {
                id,
                name: row.get(1)?,
                publisher,
                version: row.get(2)?,
                moniker: String::new(),
                tags: Vec::new(),
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        return Ok(out);
    }

    Err(anyhow!(
        "Unrecognized WinGet index schema (tables: {:?})",
        tables
    ))
}

/// Downloads `source2.msix`, extracts `index.db`, parses packages, and merges into `CatalogDb`.
pub async fn download_and_import_source2(
    client: &reqwest::Client,
    dest_db_path: &Path,
    catalog_db: &mut CatalogDb,
    limit: Option<usize>,
) -> Result<usize> {
    let packages = download_and_parse_source2(client, dest_db_path, limit).await?;
    catalog_db.upsert_winget_packages(&packages)
}

fn list_tables(conn: &Connection) -> Result<HashSet<String>> {
    let mut stmt =
        conn.prepare("SELECT name FROM sqlite_master WHERE type IN ('table', 'view')")?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    let mut set = HashSet::new();
    for r in rows {
        set.insert(r?.to_ascii_lowercase());
    }
    Ok(set)
}

fn list_columns(conn: &Connection, table: &str) -> Result<HashSet<String>> {
    if table.is_empty()
        || !table
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(anyhow!("Invalid SQLite table identifier: '{table}'"));
    }
    let mut stmt = conn.prepare(&format!("PRAGMA table_info(\"{table}\")"))?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(1))?;
    let mut set = HashSet::new();
    for r in rows {
        set.insert(r?.to_ascii_lowercase());
    }
    Ok(set)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_msix_preserves_existing_winget_db_without_leftover_tmp() {
        let dir = std::env::temp_dir().join(format!(
            "altair_msix_preserve_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("winget_source2.db");
        std::fs::write(&db_path, b"known-good-placeholder").unwrap();

        assert!(extract_db_from_msix_bytes(b"not-a-zip", &db_path).is_err());
        assert_eq!(std::fs::read(&db_path).unwrap(), b"known-good-placeholder");
        assert!(!db_path.with_extension("db.tmp").exists());

        // Zip with invalid sqlite file must fail integrity check and leave existing DB untouched
        let cursor = Cursor::new(Vec::new());
        let mut zw = zip::ZipWriter::new(cursor);
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("Public/index.db", opts).unwrap();
        zw.write_all(b"corrupt sqlite bytes").unwrap();
        let bad_zip = zw.finish().unwrap().into_inner();

        assert!(extract_db_from_msix_bytes(&bad_zip, &db_path).is_err());
        assert_eq!(std::fs::read(&db_path).unwrap(), b"known-good-placeholder");
        assert!(!db_path.with_extension("db.tmp").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn list_columns_rejects_invalid_identifiers() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE packages (id TEXT, name TEXT);")
            .unwrap();
        let cols = list_columns(&conn, "packages").unwrap();
        assert!(cols.contains("id"));
        assert!(cols.contains("name"));
        assert!(list_columns(&conn, "packages); DROP TABLE packages; --").is_err());
        assert!(list_columns(&conn, "").is_err());
        assert!(list_columns(&conn, "packages\"extra").is_err());
    }
}
