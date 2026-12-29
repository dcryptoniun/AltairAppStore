use altair_core::{
    AppFootprint, AppMedia, AttributedPath, BadgeKind, CatalogApp, CatalogQuery, CatalogSort,
    CatalogTaxonomy, FootprintConfidence, PackageSourceKind, PackageSources, StarterPack,
};
use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params, types::Value};
use std::collections::HashMap;
use std::path::Path;

use crate::seed::{load_bundled_curated_apps, load_bundled_starter_packs};
use crate::winget_index::WingetIndexPackage;

/// Aggregate counts exposed to the UI shell.
#[derive(Debug, Clone, Default)]
pub struct CatalogStats {
    pub curated_count: usize,
    pub total_count: usize,
    pub last_winget_sync: Option<String>,
}

/// SQLite + FTS5 local catalog store.
pub struct CatalogDb {
    conn: Connection,
}

impl CatalogDb {
    /// Applies SQLite performance pragmas shared across disk-backed connections.
    fn configure_pragmas(conn: &Connection) -> Result<()> {
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "temp_store", "MEMORY")?;
        conn.pragma_update(None, "mmap_size", 67_108_864_i64)?;
        Ok(())
    }

    /// Opens (or creates) the catalog SQLite database at `path` and ensures schema migrations.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path).with_context(|| format!("Open SQLite at {path:?}"))?;
        Self::configure_pragmas(&conn)?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    /// Reopens the SQLite connection after an atomic catalog file swap.
    pub fn reopen(&mut self, path: &Path) -> Result<()> {
        let conn = Connection::open(path).with_context(|| format!("Reopen SQLite at {path:?}"))?;
        Self::configure_pragmas(&conn)?;
        self.conn = conn;
        self.init_schema()?;
        Ok(())
    }

    /// Releases the active disk SQLite handle (replaced with an in-memory DB) so Windows
    /// can atomically overwrite `catalog.sqlite` during remote catalog sync.
    pub fn release_for_swap(&mut self) -> Result<()> {
        self.conn = Connection::open_in_memory()?;
        self.init_schema()?;
        Ok(())
    }

    /// Opens an isolated in-memory catalog database (for unit tests).
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS apps (
                slug TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                publisher TEXT NOT NULL,
                summary TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                categories_json TEXT NOT NULL DEFAULT '[]',
                tags_json TEXT NOT NULL DEFAULT '[]',
                badges_json TEXT NOT NULL DEFAULT '[]',
                license TEXT NOT NULL DEFAULT '',
                homepage TEXT NOT NULL DEFAULT '',
                repository TEXT,
                version TEXT NOT NULL DEFAULT '',
                size_mb REAL,
                installer_type TEXT NOT NULL DEFAULT '',
                self_updating INTEGER NOT NULL DEFAULT 0,
                no_admin_required INTEGER NOT NULL DEFAULT 0,
                winget_id TEXT,
                scoop_id TEXT,
                choco_id TEXT,
                github_repo TEXT,
                github_setup_asset TEXT,
                github_portable_asset TEXT,
                github_arm64_asset TEXT,
                portable_available INTEGER NOT NULL DEFAULT 0,
                icon_path TEXT,
                screenshots_json TEXT NOT NULL DEFAULT '[]',
                is_curated INTEGER NOT NULL DEFAULT 1,
                popularity_score INTEGER NOT NULL DEFAULT 0,
                updated_at TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_apps_winget_id ON apps(winget_id);
            CREATE INDEX IF NOT EXISTS idx_apps_curated_pop ON apps(is_curated, popularity_score DESC);

            CREATE VIRTUAL TABLE IF NOT EXISTS apps_fts USING fts5(
                slug UNINDEXED,
                name,
                publisher,
                summary,
                tags,
                winget_id,
                tokenize = 'unicode61 remove_diacritics 1'
            );

            CREATE TABLE IF NOT EXISTS starter_packs (
                slug TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                tagline TEXT NOT NULL,
                description TEXT NOT NULL,
                app_slugs_json TEXT NOT NULL,
                accent_hex TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS app_footprint_cache (
                app_id                TEXT PRIMARY KEY,
                provider              TEXT NOT NULL,
                install_bytes         INTEGER NOT NULL DEFAULT 0,
                data_bytes            INTEGER NOT NULL DEFAULT 0,
                cache_bytes           INTEGER NOT NULL DEFAULT 0,
                confidence            TEXT NOT NULL,
                partial_access        INTEGER NOT NULL DEFAULT 0,
                paths_json            TEXT NOT NULL,
                possibly_related_json TEXT NOT NULL DEFAULT '[]',
                scanned_at            INTEGER NOT NULL
            );
            "#,
        )?;
        for col in [
            "github_setup_asset",
            "github_portable_asset",
            "github_arm64_asset",
        ] {
            let alter = format!("ALTER TABLE apps ADD COLUMN {col} TEXT");
            if let Err(err) = self.conn.execute(&alter, []) {
                let msg = err.to_string();
                if !msg.contains("duplicate column name") {
                    return Err(err.into());
                }
            }
        }
        if let Err(err) = self.conn.execute(
            "ALTER TABLE app_footprint_cache ADD COLUMN possibly_related_json TEXT NOT NULL DEFAULT '[]'",
            [],
        ) {
            let msg = err.to_string();
            if !msg.contains("duplicate column name") {
                return Err(err.into());
            }
        }
        Ok(())
    }

    /// Seeds the bundled curated apps and starter packs if no curated entries exist yet.
    pub fn seed_bundled_if_needed(&mut self) -> Result<usize> {
        let curated_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM apps WHERE is_curated = 1",
            [],
            |row| row.get(0),
        )?;
        let bundled_apps = load_bundled_curated_apps()?;
        let bundled_packs = load_bundled_starter_packs()?;

        if curated_count == 0 || (curated_count as usize) < bundled_apps.len() {
            self.upsert_curated(&bundled_apps, &bundled_packs)?;
        }
        Ok(bundled_apps.len())
    }

    /// Upserts curated applications and starter packs inside a single transaction.
    pub fn upsert_curated(&mut self, apps: &[CatalogApp], packs: &[StarterPack]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                r#"
                INSERT INTO apps (
                    slug, name, publisher, summary, description,
                    categories_json, tags_json, badges_json,
                    license, homepage, repository, version, size_mb, installer_type,
                    self_updating, no_admin_required,
                    winget_id, scoop_id, choco_id, github_repo,
                    github_setup_asset, github_portable_asset, github_arm64_asset, portable_available,
                    icon_path, screenshots_json, is_curated, popularity_score, updated_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?7, ?8,
                    ?9, ?10, ?11, ?12, ?13, ?14,
                    ?15, ?16,
                    ?17, ?18, ?19, ?20,
                    ?21, ?22, ?23, ?24,
                    ?25, ?26, ?27, ?28, ?29
                )
                ON CONFLICT(slug) DO UPDATE SET
                    name = excluded.name,
                    publisher = excluded.publisher,
                    summary = excluded.summary,
                    description = excluded.description,
                    categories_json = excluded.categories_json,
                    tags_json = excluded.tags_json,
                    badges_json = excluded.badges_json,
                    license = excluded.license,
                    homepage = excluded.homepage,
                    repository = excluded.repository,
                    version = excluded.version,
                    size_mb = excluded.size_mb,
                    installer_type = excluded.installer_type,
                    self_updating = excluded.self_updating,
                    no_admin_required = excluded.no_admin_required,
                    winget_id = excluded.winget_id,
                    scoop_id = excluded.scoop_id,
                    choco_id = excluded.choco_id,
                    github_repo = excluded.github_repo,
                    github_setup_asset = excluded.github_setup_asset,
                    github_portable_asset = excluded.github_portable_asset,
                    github_arm64_asset = excluded.github_arm64_asset,
                    portable_available = excluded.portable_available,
                    icon_path = excluded.icon_path,
                    screenshots_json = excluded.screenshots_json,
                    is_curated = 1,
                    popularity_score = excluded.popularity_score,
                    updated_at = excluded.updated_at
                "#,
            )?;

            let mut fts_del = tx.prepare("DELETE FROM apps_fts WHERE slug = ?1")?;
            let mut fts_ins = tx.prepare(
                "INSERT INTO apps_fts (slug, name, publisher, summary, tags, winget_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;

            for app in apps {
                let cats_json = serde_json::to_string(&app.categories)?;
                let tags_json = serde_json::to_string(&app.tags)?;
                let badges_json = serde_json::to_string(&app.badges)?;
                let screens_json = serde_json::to_string(&app.media.screenshots)?;

                stmt.execute(params![
                    app.slug,
                    app.name,
                    app.publisher,
                    app.summary,
                    app.description,
                    cats_json,
                    tags_json,
                    badges_json,
                    app.license,
                    app.homepage,
                    app.repository,
                    app.version,
                    app.size_mb,
                    app.installer_type,
                    app.self_updating as i64,
                    app.no_admin_required as i64,
                    app.sources.winget,
                    app.sources.scoop,
                    app.sources.choco,
                    app.sources.github_repo,
                    app.sources.github_setup_asset,
                    app.sources.github_portable_asset,
                    app.sources.github_arm64_asset,
                    app.sources.portable_available as i64,
                    app.media.icon,
                    screens_json,
                    app.is_curated as i64,
                    app.popularity_score as i64,
                    app.updated_at,
                ])?;

                fts_del.execute(params![app.slug])?;
                fts_ins.execute(params![
                    app.slug,
                    app.name,
                    app.publisher,
                    app.summary,
                    app.tags.join(" "),
                    app.sources.winget.as_deref().unwrap_or(""),
                ])?;
            }
        }

        {
            let mut pack_stmt = tx.prepare(
                r#"
                INSERT INTO starter_packs (slug, name, tagline, description, app_slugs_json, accent_hex)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                ON CONFLICT(slug) DO UPDATE SET
                    name = excluded.name,
                    tagline = excluded.tagline,
                    description = excluded.description,
                    app_slugs_json = excluded.app_slugs_json,
                    accent_hex = excluded.accent_hex
                "#,
            )?;
            for pack in packs {
                pack_stmt.execute(params![
                    pack.slug,
                    pack.name,
                    pack.tagline,
                    pack.description,
                    serde_json::to_string(&pack.app_slugs)?,
                    pack.accent_hex,
                ])?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    /// Merges raw WinGet `source2.msix` packages into the catalog without overwriting curated metadata.
    pub fn upsert_winget_packages(&mut self, packages: &[WingetIndexPackage]) -> Result<usize> {
        let now = chrono_like_now();
        let tx = self.conn.transaction()?;
        let mut count = 0usize;

        {
            let mut update_curated = tx.prepare(
                "UPDATE apps SET version = ?2 WHERE winget_id = ?1 AND is_curated = 1 AND ?2 != ''",
            )?;
            let mut insert_raw = tx.prepare(
                r#"
                INSERT INTO apps (
                    slug, name, publisher, summary, description,
                    categories_json, tags_json, badges_json,
                    license, homepage, version,
                    winget_id, is_curated, popularity_score, updated_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, '',
                    '[]', ?5, '[]',
                    '', '', ?6,
                    ?7, 0, 10, ?8
                )
                ON CONFLICT(slug) DO UPDATE SET
                    name = excluded.name,
                    publisher = excluded.publisher,
                    version = excluded.version,
                    tags_json = excluded.tags_json,
                    updated_at = excluded.updated_at
                WHERE apps.is_curated = 0
                "#,
            )?;
            // The FTS slug is UNINDEXED. Stage only successful raw upserts so a
            // refresh scans the search index once instead of once per package.
            tx.execute_batch(
                "CREATE TEMP TABLE winget_search (
                    slug TEXT PRIMARY KEY, name, publisher, summary, tags, winget_id
                )",
            )?;
            let mut stage = tx.prepare(
                "INSERT OR REPLACE INTO temp.winget_search VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;

            for pkg in packages {
                let updated = update_curated.execute(params![pkg.id, pkg.version])?;
                if updated > 0 {
                    count += 1;
                    continue;
                }

                let slug = format!(
                    "wg-{}",
                    pkg.id.to_ascii_lowercase().replace(['.', '/', ' '], "-")
                );
                let publisher = if pkg.publisher.is_empty() {
                    pkg.id
                        .split('.')
                        .next()
                        .unwrap_or("WinGet Community")
                        .to_string()
                } else {
                    pkg.publisher.clone()
                };
                let summary = format!("WinGet package {} ({})", pkg.id, publisher);
                let tags_json = serde_json::to_string(&pkg.tags)?;

                let inserted = insert_raw.execute(params![
                    slug,
                    pkg.name,
                    publisher,
                    summary,
                    tags_json,
                    pkg.version,
                    pkg.id,
                    now,
                ])?;
                if inserted > 0 {
                    stage.execute(params![
                        slug,
                        pkg.name,
                        publisher,
                        summary,
                        pkg.tags.join(" "),
                        pkg.id,
                    ])?;
                    count += 1;
                }
            }
        }

        tx.execute_batch(
            "DELETE FROM apps_fts WHERE slug IN (SELECT slug FROM temp.winget_search);
             INSERT INTO apps_fts (slug, name, publisher, summary, tags, winget_id)
                SELECT slug, name, publisher, summary, tags, winget_id FROM temp.winget_search;
             DROP TABLE temp.winget_search;",
        )?;

        tx.execute(
            "INSERT INTO meta (key, value) VALUES ('last_winget_sync', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![now],
        )?;
        tx.commit()?;
        Ok(count)
    }

    /// Queries apps with FTS5 full-text search, category/badge/source filters, and sorting.
    pub fn query(&self, q: &CatalogQuery) -> Result<Vec<CatalogApp>> {
        let mut sql = String::from(
            "SELECT a.slug, a.name, a.publisher, a.summary, a.description,
                    a.categories_json, a.tags_json, a.badges_json,
                    a.license, a.homepage, a.repository, a.version, a.size_mb, a.installer_type,
                    a.self_updating, a.no_admin_required,
                    a.winget_id, a.scoop_id, a.choco_id, a.github_repo,
                    a.github_setup_asset, a.github_portable_asset, a.github_arm64_asset, a.portable_available,
                    a.icon_path, a.screenshots_json, a.is_curated, a.popularity_score, a.updated_at
             FROM apps a ",
        );
        let mut conditions = Vec::new();
        let mut bind_values: Vec<Value> = Vec::new();

        let trimmed = q.text.trim();
        let fts_expr = if !trimmed.is_empty() {
            build_fts_prefix_query(trimmed)
        } else {
            None
        };

        if !q.include_raw_sources {
            conditions.push("a.is_curated = 1".to_string());
        }

        if let Some(expr) = &fts_expr {
            let escape_like = |s: &str| {
                s.replace('\\', "\\\\")
                    .replace('%', "\\%")
                    .replace('_', "\\_")
            };
            let raw_needle = trimmed.to_lowercase();
            let compact_needle: String = trimmed
                .chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(|c| c.to_lowercase())
                .collect();

            let mut or_clauses =
                vec!["a.slug IN (SELECT slug FROM apps_fts WHERE apps_fts MATCH ?)".to_string()];
            bind_values.push(Value::Text(expr.clone()));

            if !raw_needle.is_empty() {
                let like_raw = format!("%{}%", escape_like(&raw_needle));
                or_clauses.push("lower(a.name) LIKE ? ESCAPE '\\'".to_string());
                bind_values.push(Value::Text(like_raw.clone()));
                or_clauses.push("lower(COALESCE(a.winget_id, '')) LIKE ? ESCAPE '\\'".to_string());
                bind_values.push(Value::Text(like_raw));
            }
            if !compact_needle.is_empty() {
                let like_compact = format!("%{}%", escape_like(&compact_needle));
                or_clauses.push(
                    "replace(replace(lower(a.name), ' ', ''), '-', '') LIKE ? ESCAPE '\\'"
                        .to_string(),
                );
                bind_values.push(Value::Text(like_compact.clone()));
                or_clauses.push("lower(a.tags_json) LIKE ? ESCAPE '\\'".to_string());
                bind_values.push(Value::Text(like_compact));
            }
            conditions.push(format!("({})", or_clauses.join(" OR ")));
        }

        if let Some(cat) = q
            .category
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let escaped = cat.to_ascii_lowercase().replace('"', "");
            conditions.push("lower(a.categories_json) LIKE ?".to_string());
            bind_values.push(Value::Text(format!("%\"{escaped}\"%")));
        }

        if q.foss_only {
            conditions.push("a.badges_json LIKE '%\"foss\"%'".to_string());
        }
        if q.portable_only {
            conditions.push("a.portable_available = 1".to_string());
        }
        if q.no_admin_only {
            conditions.push("a.no_admin_required = 1".to_string());
        }
        if q.verified_only {
            conditions.push("a.badges_json LIKE '%\"verified\"%'".to_string());
        }
        if q.no_telemetry_only {
            conditions.push("a.badges_json LIKE '%\"no-telemetry\"%'".to_string());
        }
        if q.self_updating_only {
            conditions.push("a.self_updating = 1".to_string());
        }

        if let Some(source) = q.source_filter {
            match source {
                PackageSourceKind::Winget => conditions.push("a.winget_id IS NOT NULL".to_string()),
                PackageSourceKind::Scoop => conditions.push("a.scoop_id IS NOT NULL".to_string()),
                PackageSourceKind::Chocolatey => {
                    conditions.push("a.choco_id IS NOT NULL".to_string())
                }
                PackageSourceKind::GitHub => {
                    conditions.push("a.github_repo IS NOT NULL".to_string())
                }
                PackageSourceKind::MsStore
                | PackageSourceKind::Npm
                | PackageSourceKind::Pipx
                | PackageSourceKind::UvTool
                | PackageSourceKind::DotNet
                | PackageSourceKind::Cargo
                | PackageSourceKind::PowerShellGallery
                | PackageSourceKind::Bun
                | PackageSourceKind::Pip
                | PackageSourceKind::Vcpkg => conditions.push("1 = 0".to_string()),
                PackageSourceKind::Unknown => {}
            }
        }

        if !conditions.is_empty() {
            sql.push_str("WHERE ");
            sql.push_str(&conditions.join(" AND "));
            sql.push(' ');
        }

        match q.sort {
            CatalogSort::Popular => {
                if !trimmed.is_empty() {
                    let exact = trimmed.to_ascii_lowercase();
                    let prefix = format!("{exact}%");
                    sql.push_str(
                        "ORDER BY CASE \
                         WHEN lower(a.name) = ? OR lower(COALESCE(a.winget_id, '')) = ? THEN 0 \
                         WHEN lower(a.name) LIKE ? OR lower(COALESCE(a.winget_id, '')) LIKE ? THEN 1 \
                         ELSE 2 END, a.is_curated DESC, a.popularity_score DESC, a.name ASC ",
                    );
                    bind_values.push(Value::Text(exact.clone()));
                    bind_values.push(Value::Text(exact));
                    bind_values.push(Value::Text(prefix.clone()));
                    bind_values.push(Value::Text(prefix));
                } else {
                    sql.push_str(
                        "ORDER BY a.is_curated DESC, a.popularity_score DESC, a.name ASC ",
                    );
                }
            }
            CatalogSort::Alphabetical => sql.push_str("ORDER BY a.name COLLATE NOCASE ASC "),
            CatalogSort::RecentlyUpdated => {
                sql.push_str("ORDER BY COALESCE(a.updated_at, '') DESC, a.popularity_score DESC ")
            }
        }

        let limit = if q.limit == 0 { 200 } else { q.limit };
        sql.push_str(&format!("LIMIT {} OFFSET {}", limit, q.offset));

        let mut stmt = self.conn.prepare(&sql)?;
        let params_iter = rusqlite::params_from_iter(bind_values);
        let rows = stmt.query_map(params_iter, map_app_row)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Fetches a single app by canonical slug.
    pub fn get_by_slug(&self, slug: &str) -> Result<Option<CatalogApp>> {
        let mut stmt = self.conn.prepare(
            "SELECT slug, name, publisher, summary, description,
                    categories_json, tags_json, badges_json,
                    license, homepage, repository, version, size_mb, installer_type,
                    self_updating, no_admin_required,
                    winget_id, scoop_id, choco_id, github_repo,
                    github_setup_asset, github_portable_asset, github_arm64_asset, portable_available,
                    icon_path, screenshots_json, is_curated, popularity_score, updated_at
             FROM apps WHERE slug = ?1",
        )?;
        Ok(stmt.query_row(params![slug], map_app_row).optional()?)
    }

    /// Looks up a catalog entry matching a WinGet package identifier (case-insensitive).
    pub fn find_by_winget_id(&self, winget_id: &str) -> Result<Option<CatalogApp>> {
        let mut stmt = self.conn.prepare(
            "SELECT slug, name, publisher, summary, description,
                    categories_json, tags_json, badges_json,
                    license, homepage, repository, version, size_mb, installer_type,
                    self_updating, no_admin_required,
                    winget_id, scoop_id, choco_id, github_repo,
                    github_setup_asset, github_portable_asset, github_arm64_asset, portable_available,
                    icon_path, screenshots_json, is_curated, popularity_score, updated_at
             FROM apps WHERE lower(winget_id) = lower(?1) LIMIT 1",
        )?;
        Ok(stmt.query_row(params![winget_id], map_app_row).optional()?)
    }

    /// Returns all starter packs ordered by name.
    pub fn starter_packs(&self) -> Result<Vec<StarterPack>> {
        let mut stmt = self.conn.prepare(
            "SELECT slug, name, tagline, description, app_slugs_json, accent_hex FROM starter_packs",
        )?;
        let rows = stmt.query_map([], |row| {
            let slugs_json: String = row.get(4)?;
            let app_slugs: Vec<String> = serde_json::from_str(&slugs_json).unwrap_or_default();
            Ok(StarterPack {
                slug: row.get(0)?,
                name: row.get(1)?,
                tagline: row.get(2)?,
                description: row.get(3)?,
                app_slugs,
                accent_hex: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Reads a string value from the catalog `meta` key-value table.
    pub fn get_meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    /// Writes a string value into the catalog `meta` key-value table.
    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    /// Loads externalized categories, Discover collections, and starter pack translations
    /// from SQLite `meta.*` keys, falling back per section to the compiled default taxonomy.
    pub fn load_taxonomy(&self) -> Result<CatalogTaxonomy> {
        let categories_json = self.get_meta("categories_json")?;
        let collections_json = self.get_meta("discover_collections_json")?;
        let packs_i18n_json = self.get_meta("starter_packs_i18n_json")?;
        Ok(CatalogTaxonomy::from_meta_json(
            categories_json.as_deref(),
            collections_json.as_deref(),
            packs_i18n_json.as_deref(),
        ))
    }

    /// Counts curated apps per canonical category slug.
    pub fn category_counts(&self, taxonomy: &CatalogTaxonomy) -> Result<HashMap<String, usize>> {
        let mut counts = HashMap::new();
        let mut stmt = self
            .conn
            .prepare("SELECT categories_json FROM apps WHERE is_curated = 1")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        for row in rows {
            let cats_json = row?;
            let slugs: Vec<String> = serde_json::from_str(&cats_json).unwrap_or_default();
            for s in slugs {
                let canon = taxonomy.canonical_category_slug(&s);
                if !canon.is_empty() {
                    *counts.entry(canon).or_insert(0) += 1;
                }
            }
        }
        Ok(counts)
    }

    /// Returns aggregate catalog statistics.
    pub fn stats(&self) -> Result<CatalogStats> {
        let curated_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM apps WHERE is_curated = 1",
            [],
            |row| row.get(0),
        )?;
        let total_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM apps", [], |row| row.get(0))?;
        let last_winget_sync: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'last_winget_sync'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(CatalogStats {
            curated_count: curated_count.max(0) as usize,
            total_count: total_count.max(0) as usize,
            last_winget_sync,
        })
    }

    /// Loads all persisted `app_footprint_cache` rows keyed by lowercase `app_id`.
    pub fn load_all_footprints(&self) -> Result<HashMap<String, AppFootprint>> {
        let mut stmt = self.conn.prepare(
            "SELECT app_id, provider, install_bytes, data_bytes, cache_bytes, confidence, partial_access, paths_json, possibly_related_json, scanned_at FROM app_footprint_cache",
        )?;
        let rows = stmt.query_map([], |row| {
            let app_id: String = row.get(0)?;
            let provider: String = row.get(1)?;
            let install_bytes = row.get::<_, i64>(2)?.max(0) as u64;
            let data_bytes = row.get::<_, i64>(3)?.max(0) as u64;
            let cache_bytes = row.get::<_, i64>(4)?.max(0) as u64;
            let confidence_raw: String = row.get(5)?;
            let partial_access = row.get::<_, i64>(6)? != 0;
            let paths_json: String = row.get(7)?;
            let possibly_related_json: String = row.get(8)?;
            let scanned_at: i64 = row.get(9)?;
            let paths: Vec<AttributedPath> = serde_json::from_str(&paths_json).unwrap_or_default();
            let possibly_related: Vec<String> =
                serde_json::from_str(&possibly_related_json).unwrap_or_default();
            Ok(AppFootprint {
                app_id,
                provider,
                install_bytes,
                data_bytes,
                cache_bytes,
                confidence: FootprintConfidence::parse(&confidence_raw),
                partial_access,
                paths,
                possibly_related,
                scanned_at,
            })
        })?;
        let mut map = HashMap::new();
        for row in rows {
            let fp = row?;
            map.insert(fp.app_id.to_ascii_lowercase(), fp);
        }
        Ok(map)
    }

    /// Inserts or replaces a single app's cached footprint snapshot.
    pub fn upsert_footprint(&self, fp: &AppFootprint) -> Result<()> {
        let key = fp.app_id.to_ascii_lowercase();
        let paths_json = serde_json::to_string(&fp.paths)?;
        let possibly_related_json = serde_json::to_string(&fp.possibly_related)?;
        self.conn.execute(
            r#"
            INSERT INTO app_footprint_cache (
                app_id, provider, install_bytes, data_bytes, cache_bytes,
                confidence, partial_access, paths_json, possibly_related_json, scanned_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            ON CONFLICT(app_id) DO UPDATE SET
                provider = excluded.provider,
                install_bytes = excluded.install_bytes,
                data_bytes = excluded.data_bytes,
                cache_bytes = excluded.cache_bytes,
                confidence = excluded.confidence,
                partial_access = excluded.partial_access,
                paths_json = excluded.paths_json,
                possibly_related_json = excluded.possibly_related_json,
                scanned_at = excluded.scanned_at
            "#,
            params![
                key,
                fp.provider,
                fp.install_bytes.min(i64::MAX as u64) as i64,
                fp.data_bytes.min(i64::MAX as u64) as i64,
                fp.cache_bytes.min(i64::MAX as u64) as i64,
                fp.confidence.as_str(),
                fp.partial_access as i64,
                paths_json,
                possibly_related_json,
                fp.scanned_at,
            ],
        )?;
        Ok(())
    }

    /// Deletes a single app's cached footprint row (event-driven invalidation).
    pub fn delete_footprint(&self, app_id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM app_footprint_cache WHERE app_id = ?1",
            params![app_id.to_ascii_lowercase()],
        )?;
        Ok(())
    }

    /// Clears all cached footprint rows (manual full reset).
    pub fn clear_footprint_cache(&self) -> Result<()> {
        self.conn.execute("DELETE FROM app_footprint_cache", [])?;
        Ok(())
    }
}

fn map_app_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CatalogApp> {
    let cats_json: String = row.get(5)?;
    let tags_json: String = row.get(6)?;
    let badges_json: String = row.get(7)?;
    let screens_json: String = row.get(25)?;

    let categories: Vec<String> = serde_json::from_str(&cats_json).unwrap_or_default();
    let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
    let badges: Vec<BadgeKind> = serde_json::from_str(&badges_json).unwrap_or_default();
    let screenshots: Vec<String> = serde_json::from_str(&screens_json).unwrap_or_default();

    Ok(CatalogApp {
        slug: row.get(0)?,
        name: row.get(1)?,
        publisher: row.get(2)?,
        summary: row.get(3)?,
        description: row.get(4)?,
        categories,
        tags,
        badges,
        license: row.get(8)?,
        homepage: row.get(9)?,
        repository: row.get(10)?,
        version: row.get(11)?,
        size_mb: row.get(12)?,
        installer_type: row.get(13)?,
        self_updating: row.get::<_, i64>(14)? != 0,
        no_admin_required: row.get::<_, i64>(15)? != 0,
        sources: PackageSources {
            winget: row.get(16)?,
            scoop: row.get(17)?,
            choco: row.get(18)?,
            github_repo: row.get(19)?,
            github_setup_asset: row.get(20)?,
            github_portable_asset: row.get(21)?,
            github_arm64_asset: row.get(22)?,
            portable_available: row.get::<_, i64>(23)? != 0,
        },
        media: AppMedia {
            icon: row.get(24)?,
            screenshots,
        },
        is_curated: row.get::<_, i64>(26)? != 0,
        popularity_score: row.get::<_, i64>(27)?.max(0) as u32,
        updated_at: row.get(28)?,
    })
}

/// Converts user search text into safe FTS5 prefix tokens (`"term"*`).
fn build_fts_prefix_query(input: &str) -> Option<String> {
    let tokens: Vec<String> = input
        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{}\"*", t.replace('"', "")))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" AND "))
    }
}

fn chrono_like_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winget_refresh_replaces_only_changed_search_rows() {
        let mut db = CatalogDb::open_in_memory().unwrap();
        let package = |id: &str, name: &str| WingetIndexPackage {
            id: id.into(),
            name: name.into(),
            publisher: "Example".into(),
            version: "1".into(),
            moniker: String::new(),
            tags: vec![],
        };
        db.upsert_winget_packages(&[
            package("Example.One", "Original"),
            package("Example.Two", "Untouched"),
        ])
        .unwrap();
        db.upsert_winget_packages(&[
            package("Example.One", "Intermediate"),
            package("Example.One", "Replacement"),
        ])
        .unwrap();

        // Query FTS directly so the LIKE fallback cannot hide stale or missing rows.
        let hits = |term: &str| {
            db.conn
                .query_row(
                    "SELECT count(*) FROM apps_fts WHERE apps_fts MATCH ?1",
                    [term],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap()
        };
        assert_eq!(hits("Original"), 0);
        assert_eq!(hits("Intermediate"), 0);
        assert_eq!(hits("Replacement"), 1);
        assert_eq!(hits("Untouched"), 1);
    }
}
