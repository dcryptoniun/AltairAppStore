use anyhow::{Context, Result, anyhow};
use rusqlite::Connection;
use std::collections::HashSet;
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use zip::ZipArchive;

use crate::db::CatalogDb;

/// Official Microsoft WinGet CDN index package (`source2.msix`).
pub const WINGET_SOURCE2_URL: &str = "https://cdn.winget.microsoft.com/cache/source2.msix";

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
pub fn extract_db_from_msix_bytes(bytes: &[u8], dest_db_path: &Path) -> Result<PathBuf> {
    if let Some(parent) = dest_db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let reader = Cursor::new(bytes);
    let mut archive = ZipArchive::new(reader).context("Invalid source2.msix zip archive")?;

    let mut target_index = None;
    for idx in 0..archive.len() {
        let file = archive.by_index(idx)?;
        let name = file.name()?.to_ascii_lowercase();
        if name.ends_with("index.db") || name.ends_with(".db") {
            target_index = Some(idx);
            if name.ends_with("index.db") {
                break;
            }
        }
    }

    let idx = target_index.ok_or_else(|| anyhow!("No .db file found inside source2.msix"))?;
    let mut entry = archive.by_index(idx)?;
    let tmp_path = dest_db_path.with_extension("db.tmp");
    {
        let mut out = File::create(&tmp_path)?;
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf)?;
        std::io::Write::write_all(&mut out, &buf)?;
    }
    std::fs::rename(&tmp_path, dest_db_path)?;
    Ok(dest_db_path.to_path_buf())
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
    let resp = client
        .get(WINGET_SOURCE2_URL)
        .send()
        .await
        .context("Failed to fetch WinGet source2.msix")?
        .error_for_status()
        .context("WinGet CDN returned HTTP error")?;
    let bytes = resp.bytes().await?;
    let extracted_path = extract_db_from_msix_bytes(&bytes, dest_db_path)?;
    let packages = parse_winget_sqlite(&extracted_path, limit)?;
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
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(1))?;
    let mut set = HashSet::new();
    for r in rows {
        set.insert(r?.to_ascii_lowercase());
    }
    Ok(set)
}
