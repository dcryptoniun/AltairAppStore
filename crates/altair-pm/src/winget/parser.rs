use super::{WingetSearchHit, WingetShowMetadata};
use crate::process::CREATE_NO_WINDOW;
use crate::provider::{PackageUpdateInfo, ProgressEvent};
use altair_core::{InstalledApp, PackageSourceKind};
use anyhow::{Context, Result, anyhow};
use std::process::Stdio;
use tokio::process::Command;
use tokio::sync::mpsc;

/// Parses `winget list` table output, returning an error if table dividers have unrecognizable headers.
pub fn try_parse_winget_list_table(output: &str) -> Result<Vec<InstalledApp>> {
    let rows = parse_fixed_width_table_checked(output)?;
    Ok(rows_to_installed_apps(rows))
}

/// Parses `winget list` fixed-width ASCII table output into `InstalledApp` records.
pub fn parse_winget_list_table(output: &str) -> Vec<InstalledApp> {
    parse_fixed_width_table_checked(output)
        .map(rows_to_installed_apps)
        .unwrap_or_default()
}

fn rows_to_installed_apps(rows: Vec<ParsedRow>) -> Vec<InstalledApp> {
    let mut apps = Vec::with_capacity(rows.len());
    for row in rows {
        let id = row.id.trim().to_string();
        if id.is_empty() {
            continue;
        }
        let is_msix = crate::msstore::is_msix_package_id(&id);
        let source = if row.source.eq_ignore_ascii_case("msstore")
            || (is_msix && !row.source.eq_ignore_ascii_case("winget"))
        {
            PackageSourceKind::MsStore
        } else if row.source.eq_ignore_ascii_case("winget") || !id.contains('\\') {
            PackageSourceKind::Winget
        } else {
            PackageSourceKind::Unknown
        };
        if source != PackageSourceKind::Winget
            && (crate::msstore::is_msstore_framework_id(&id)
                || crate::msstore::is_msstore_framework_id(&row.name))
        {
            continue;
        }
        let winget_id = if source == PackageSourceKind::Winget && id.contains('.') {
            Some(id.clone())
        } else {
            None
        };
        let publisher_id = id
            .strip_prefix("MSIX\\")
            .or_else(|| id.strip_prefix("msix\\"))
            .unwrap_or(&id);
        let publisher = publisher_id.split('.').next().unwrap_or("").to_string();

        let installed_version = if altair_core::is_placeholder_version(&row.version) {
            String::new()
        } else {
            row.version.trim().to_string()
        };
        let available_version = (!altair_core::is_placeholder_version(&row.available))
            .then(|| row.available.trim().to_string())
            .filter(|avail| {
                altair_core::is_placeholder_version(&installed_version)
                    || (!altair_core::versions_match_clean(&installed_version, avail)
                        && altair_core::compare_versions_clean(&installed_version, avail)
                            != altair_core::VersionComparison::Older)
            });

        apps.push(InstalledApp {
            id,
            name: row.name,
            publisher,
            installed_version,
            available_version: available_version.clone(),
            source,
            update_source: available_version.as_ref().map(|_| source),
            winget_id,
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: None,
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        });
    }
    apps
}

/// Parses `winget upgrade` table output, returning an error if table dividers have unrecognizable headers.
pub fn try_parse_winget_upgrade_table(output: &str) -> Result<Vec<PackageUpdateInfo>> {
    let rows = parse_fixed_width_table_checked(output)?;
    Ok(rows_to_updates(rows))
}

/// Parses `winget upgrade` fixed-width ASCII table output into `PackageUpdateInfo` items.
pub fn parse_winget_upgrade_table(output: &str) -> Vec<PackageUpdateInfo> {
    parse_fixed_width_table_checked(output)
        .map(rows_to_updates)
        .unwrap_or_default()
}

fn rows_to_updates(rows: Vec<ParsedRow>) -> Vec<PackageUpdateInfo> {
    rows.into_iter()
        .filter(|r| !r.id.is_empty() && !altair_core::is_placeholder_version(&r.available))
        .filter(|r| {
            if altair_core::is_placeholder_version(&r.version) {
                return true;
            }
            !altair_core::versions_match_clean(&r.version, &r.available)
                && altair_core::compare_versions_clean(&r.version, &r.available)
                    != altair_core::VersionComparison::Older
        })
        .map(|r| PackageUpdateInfo {
            package_id: r.id,
            name: r.name,
            current_version: if altair_core::is_placeholder_version(&r.version) {
                String::new()
            } else {
                r.version
            },
            available_version: r.available,
            source: PackageSourceKind::Winget,
        })
        .collect()
}

/// Parses `winget search` output into `WingetSearchHit` items, prioritizing `winget` source.
pub fn parse_winget_search_table(output: &str) -> Vec<WingetSearchHit> {
    let mut hits: Vec<WingetSearchHit> = parse_fixed_width_table(output)
        .into_iter()
        .filter(|r| !r.id.is_empty())
        .map(|r| WingetSearchHit {
            id: r.id,
            name: r.name,
            version: r.version,
            match_hint: r.available,
            source: if r.source.is_empty() {
                "winget".to_string()
            } else {
                r.source
            },
        })
        .collect();
    hits.sort_by_key(|h| {
        if h.source.eq_ignore_ascii_case("winget") {
            0
        } else {
            1
        }
    });
    hits
}

struct ParsedRow {
    name: String,
    id: String,
    version: String,
    available: String,
    source: String,
}

/// Reads bytes up to the next `\r` or `\n` so WinGet progress updates stream immediately without waiting for `\n`.
pub(super) async fn read_cr_or_lf_chunk<'a, R: tokio::io::AsyncBufRead + Unpin>(
    reader: &mut R,
    buf: &'a mut Vec<u8>,
) -> std::io::Result<Option<&'a [u8]>> {
    use tokio::io::AsyncBufReadExt;
    buf.clear();
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            return if buf.is_empty() {
                Ok(None)
            } else {
                Ok(Some(buf.as_slice()))
            };
        }
        if let Some(pos) = available.iter().position(|&b| b == b'\n' || b == b'\r') {
            buf.extend_from_slice(&available[..pos]);
            reader.consume(pos + 1);
            return Ok(Some(buf.as_slice()));
        }
        let len = available.len();
        buf.extend_from_slice(available);
        reader.consume(len);
        if buf.len() >= 16 * 1024 {
            return Ok(Some(buf.as_slice()));
        }
    }
}

struct TableCols {
    id_col: usize,
    ver_col: usize,
    avail_col: Option<usize>,
    source_col: Option<usize>,
}

const ID_HEADERS: &[&str] = &[
    "id",
    "identificador",
    "identyfikator",
    "identifiant",
    "идентификатор",
    "ид",
    "識別子",
    "标识符",
];

const VERSION_HEADERS: &[&str] = &[
    "version",
    "versión",
    "versão",
    "versione",
    "verze",
    "versie",
    "wersja",
    "версия",
    "versiyon",
    "バージョン",
    "版本",
    "버전",
];

const AVAILABLE_HEADERS: &[&str] = &[
    "available",
    "disponible",
    "disponível",
    "disponibile",
    "verfügbar",
    "dostępne",
    "beschikbaar",
    "tillgänglig",
    "tilgjengelig",
    "tilgængelig",
    "k dispozicii",
    "доступно",
    "kullanılabilir",
    "利用可能",
    "可用",
    "사용 가능",
];

const MATCH_HEADERS: &[&str] = &[
    "match",
    "coincidencia",
    "correspondance",
    "correspondência",
    "übereinstimmung",
    "dopasowanie",
    "соответствие",
    "一致",
    "匹配",
];

const SOURCE_HEADERS: &[&str] = &[
    "source",
    "origen",
    "origem",
    "quelle",
    "origine",
    "fonte",
    "bron",
    "źródło",
    "zdroj",
    "källa",
    "kilde",
    "lähde",
    "источник",
    "kaynak",
    "ソース",
    "源",
    "원본",
];

fn is_divider_line(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.len() >= 10 && trimmed.chars().all(|c| c == '-')
}

/// Returns terminal column width matching Windows `winget.exe` console alignment
/// (East Asian Wide/Fullwidth CJK, Kana, and Hangul glyphs occupy 2 columns).
fn char_display_width(ch: char) -> usize {
    let cp = ch as u32;
    if matches!(
        cp,
        0x1100..=0x115F
            | 0x2E80..=0x303E
            | 0x3040..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xA000..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF01..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x20000..=0x2FFFD
            | 0x30000..=0x3FFFD
    ) {
        2
    } else {
        1
    }
}

fn str_display_width(s: &str) -> usize {
    s.chars().map(char_display_width).sum()
}

/// Finds the first matching header token and returns its **terminal display column** in `header`.
fn find_header_char_offset(header: &str, candidates: &[&str]) -> Option<usize> {
    let header_chars: Vec<char> = header.chars().collect();
    let lower_header = header.to_lowercase();

    for cand in candidates {
        let mut search_from = 0;
        while let Some(rel) = lower_header[search_from..].find(cand) {
            let byte_pos = search_from + rel;
            let char_pos = lower_header[..byte_pos].chars().count();
            let cand_chars = cand.chars().count();
            let before_ok = char_pos == 0
                || header_chars
                    .get(char_pos - 1)
                    .is_some_and(|ch| ch.is_whitespace());
            let after_idx = char_pos + cand_chars;
            let after_ok = after_idx >= header_chars.len()
                || header_chars
                    .get(after_idx)
                    .is_some_and(|ch| ch.is_whitespace());
            if before_ok && after_ok {
                return Some(str_display_width(&lower_header[..byte_pos]));
            }
            let step = lower_header[byte_pos..]
                .chars()
                .next()
                .map_or(1, char::len_utf8);
            search_from = byte_pos + step;
        }
    }
    None
}

/// Splits a header line into whitespace-delimited column start display positions (joining single-space multi-word headers like `Pin type`).
fn header_token_starts(header: &str) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut prev_spaces = 2usize;
    let mut in_word = false;
    let mut col = 0usize;
    for ch in header.chars() {
        if ch.is_whitespace() {
            if in_word {
                in_word = false;
                prev_spaces = 1;
            } else {
                prev_spaces += 1;
            }
        } else {
            if !in_word && (starts.is_empty() || prev_spaces >= 2) {
                starts.push(col);
            }
            in_word = true;
            prev_spaces = 0;
        }
        col += char_display_width(ch);
    }
    if starts.len() < 3 {
        // Fallback if WinGet narrowed padding to single spaces between short columns.
        starts.clear();
        let mut was_ws = true;
        let mut col = 0usize;
        for ch in header.chars() {
            if !ch.is_whitespace() && was_ws {
                starts.push(col);
            }
            was_ws = ch.is_whitespace();
            col += char_display_width(ch);
        }
    }
    starts
}

fn resolve_table_cols(header: &str, data_sample: &[&str]) -> Option<TableCols> {
    if let (Some(id_col), Some(ver_col)) = (
        find_header_char_offset(header, ID_HEADERS),
        find_header_char_offset(header, VERSION_HEADERS),
    ) && id_col < ver_col
    {
        let avail_col = find_header_char_offset(header, AVAILABLE_HEADERS)
            .or_else(|| find_header_char_offset(header, MATCH_HEADERS))
            .filter(|&c| c > ver_col);
        let source_col = find_header_char_offset(header, SOURCE_HEADERS)
            .filter(|&c| c > avail_col.unwrap_or(ver_col));
        return Some(TableCols {
            id_col,
            ver_col,
            avail_col,
            source_col,
        });
    }

    // Universal header-agnostic fallback for any unlisted Windows display language.
    let mut starts = header_token_starts(header);
    if starts.len() < 3 {
        return None;
    }
    // Check if column 1 actually holds package-ID-like values (Publisher.App, ARP\..., MSIX\...) on data rows.
    let col1 = starts[1];
    let col2 = starts[2];
    let looks_like_winget_table = data_sample.iter().any(|row| {
        let cell = slice_cols(row, col1, col2);
        !cell.is_empty() && (cell.contains('.') || cell.contains('\\'))
    });
    if !looks_like_winget_table {
        return None;
    }
    starts.truncate(5);
    match starts.len() {
        3 => Some(TableCols {
            id_col: starts[1],
            ver_col: starts[2],
            avail_col: None,
            source_col: None,
        }),
        4 => Some(TableCols {
            id_col: starts[1],
            ver_col: starts[2],
            avail_col: None,
            source_col: Some(starts[3]),
        }),
        _ => Some(TableCols {
            id_col: starts[1],
            ver_col: starts[2],
            avail_col: Some(starts[3]),
            source_col: Some(starts[4]),
        }),
    }
}

fn parse_fixed_width_table_checked(output: &str) -> Result<Vec<ParsedRow>> {
    let lines: Vec<String> = output
        .lines()
        .map(|l| {
            // WinGet prefixes spinner updates with \r on the header line
            l.rsplit('\r')
                .next()
                .unwrap_or(l)
                .trim_start_matches('\u{feff}')
                .to_string()
        })
        .collect();

    let sep_indices: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter_map(|(idx, line)| (idx > 0 && is_divider_line(line)).then_some(idx))
        .collect();

    if sep_indices.is_empty() {
        return Ok(Vec::new());
    }

    let mut results = Vec::new();
    let mut parsed_any_header = false;
    for (block_i, &sep_idx) in sep_indices.iter().enumerate() {
        let header = &lines[sep_idx - 1];
        let block_end = sep_indices
            .get(block_i + 1)
            .map(|&next_sep| next_sep.saturating_sub(1))
            .unwrap_or(lines.len());
        let data_slice: Vec<&str> = lines[sep_idx + 1..block_end]
            .iter()
            .map(String::as_str)
            .filter(|l| !l.trim().is_empty())
            .collect();
        let Some(cols) = resolve_table_cols(header, &data_slice) else {
            continue;
        };
        parsed_any_header = true;

        for line in &lines[sep_idx + 1..block_end] {
            let trimmed = line.trim();
            if trimmed.is_empty()
                || trimmed.ends_with("upgrades available.")
                || trimmed.ends_with("upgrade available.")
                || trimmed.starts_with("The following packages")
            {
                break;
            }
            let name = slice_cols(line, 0, cols.id_col);
            let id = slice_cols(line, cols.id_col, cols.ver_col);
            let (version, available, source) = match (cols.avail_col, cols.source_col) {
                (Some(av), Some(src)) => (
                    slice_cols(line, cols.ver_col, av),
                    slice_cols(line, av, src),
                    slice_cols(line, src, usize::MAX),
                ),
                (Some(av), None) => (
                    slice_cols(line, cols.ver_col, av),
                    slice_cols(line, av, usize::MAX),
                    String::new(),
                ),
                (None, Some(src)) => (
                    slice_cols(line, cols.ver_col, src),
                    String::new(),
                    slice_cols(line, src, usize::MAX),
                ),
                (None, None) => (
                    slice_cols(line, cols.ver_col, usize::MAX),
                    String::new(),
                    String::new(),
                ),
            };
            // Localized footer/summary lines ("3 actualizaciones disponibles.", prose notices) lack Version/Available/Source columns.
            if (id.is_empty() && name.is_empty())
                || (version.is_empty() && available.is_empty() && source.is_empty())
            {
                continue;
            }
            results.push(ParsedRow {
                name,
                id,
                version,
                available,
                source,
            });
        }
    }

    if !parsed_any_header {
        return Err(anyhow!(
            "Unrecognized WinGet table header format across {} divider block(s)",
            sep_indices.len()
        ));
    }
    Ok(results)
}

fn parse_fixed_width_table(output: &str) -> Vec<ParsedRow> {
    parse_fixed_width_table_checked(output).unwrap_or_default()
}

fn slice_cols(line: &str, start_col: usize, end_col: usize) -> String {
    if start_col >= end_col {
        return String::new();
    }
    let mut col = 0usize;
    let mut out = String::new();
    for ch in line.chars() {
        let cw = char_display_width(ch);
        if col >= start_col && col < end_col {
            out.push(ch);
        }
        col += cw;
        if col >= end_col {
            break;
        }
    }
    out.trim().to_string()
}

/// Classifies a WinGet output line into a progress status label.
/// Checks `"uninstall"` tokens before `"install"` so `"uninstalling"` is never misclassified.
pub fn classify_winget_status(line: &str) -> Option<&'static str> {
    let lower = line.to_ascii_lowercase();
    if lower.contains("starting package uninstall") || lower.contains("uninstalling") {
        Some("Uninstalling...")
    } else if lower.contains("downloading") || lower.contains("found ") {
        Some("Downloading...")
    } else if lower.contains("starting package install")
        || lower.contains("installing")
        || lower.contains("extracting")
    {
        Some("Installing...")
    } else {
        None
    }
}

pub(crate) fn is_winget_failure_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("failed with exit code")
        || lower.contains("install technology is different")
        || lower.contains("no applicable upgrade")
        || lower.contains("no applicable installer")
        || lower.contains("hash does not match")
        || lower.contains("requires administrator")
        || lower.contains("must be run as administrator")
        || lower.contains("installer failed")
        || lower.contains("uninstall failed")
        || lower.contains("does not support upgrading")
        || lower.contains("upgrade is not supported")
        || lower.contains("0x80072ee2")
        || lower.contains("0x80072ee7")
        || lower.contains("0x80072efd")
        || lower.contains("0x8a15000f")
        || lower.contains("0x8a150010")
        || lower.contains("0x8a150011")
        || lower.contains("0x8a150014")
        || lower.contains("0x8a15002b")
        || lower.contains("0x8a150114")
}

pub(crate) fn extract_installer_log_path(line: &str) -> Option<&str> {
    line.strip_prefix("Installer log is available at:")
        .map(str::trim)
        .filter(|p| !p.is_empty())
}

/// Reads an MSI / WinGet diagnostic log file (UTF-8 or UTF-16LE) and extracts the root cause line.
/// Restricted to non-reparse `.log` files inside `%TEMP%` or WinGet's `DiagOutputDir`, capped at 2 MiB.
pub fn read_msi_failure_detail(log_path: &str) -> Option<String> {
    use std::io::Read as _;

    const MAX_MSI_LOG_BYTES: u64 = 2 * 1024 * 1024;
    let p = std::path::Path::new(log_path.trim());
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("log"))
        || crate::uninstaller::safety::protected_paths::contains_parent_traversal(log_path)
    {
        return None;
    }
    let meta = std::fs::symlink_metadata(p).ok()?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return None;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        if (meta.file_attributes() & 0x0400) != 0 {
            return None;
        }
    }
    let canon = std::fs::canonicalize(p).ok()?;
    let norm =
        crate::uninstaller::safety::protected_paths::normalize_path_str(&canon.to_string_lossy());
    let temp_dir_canon =
        std::fs::canonicalize(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let temp_norm = crate::uninstaller::safety::protected_paths::normalize_path_str(
        &temp_dir_canon.to_string_lossy(),
    );
    let temp_prefix = if temp_norm.ends_with('\\') {
        temp_norm
    } else {
        format!("{temp_norm}\\")
    };
    let in_temp = !temp_prefix.eq("\\") && norm.starts_with(&temp_prefix);
    let in_winget_diag = norm.contains(r"\microsoft.desktopappinstaller_")
        && norm.contains(r"\localstate\diagoutputdir\");
    if !in_temp && !in_winget_diag {
        return None;
    }

    let file = std::fs::File::open(&canon).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_MSI_LOG_BYTES).read_to_end(&mut bytes).ok()?;
    let text = if bytes.starts_with(&[0xFF, 0xFE]) {
        let (pairs, _) = bytes[2..].as_chunks::<2>();
        let u16s: Vec<u16> = pairs.iter().map(|c| u16::from_le_bytes(*c)).collect();
        String::from_utf16_lossy(&u16s)
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    };

    for line in text.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("already installed for everyone") || lower.contains("allusers=1") {
            let clean = trimmed
                .split_once("-- ")
                .map(|(_, rhs)| rhs.trim())
                .unwrap_or(trimmed);
            return Some(clean.to_string());
        }
    }

    for line in text.lines() {
        let trimmed = line.trim();
        if let Some((_, msg)) = trimmed.split_once("-- ") {
            let lower = msg.to_ascii_lowercase();
            if lower.contains("error")
                || lower.contains("another version")
                || lower.contains("cannot ")
                || lower.contains("failed")
            {
                return Some(msg.trim().to_string());
            }
        }
    }
    None
}

/// Maps common WinGet HRESULT / exit codes into plain-English recovery advice.
pub fn winget_hresult_hint(code: i32, hint: Option<&str>) -> Option<&'static str> {
    let hex_code = format!("0x{:08x}", code as u32);
    let combined = format!("{} {hex_code}", hint.unwrap_or("").to_ascii_lowercase());
    if combined.contains("0x80072ee2")
        || combined.contains("0x80072ee7")
        || combined.contains("0x80072efd")
    {
        Some(
            "network timeout or DNS failure reaching upstream CDN — check your internet connection / proxy and Retry.",
        )
    } else if combined.contains("0x8a15000f") {
        Some(
            "WinGet source data is missing or outdated (0x8A15000F) — common when elevating with a separate Administrator account. Altair auto-repairs sources inside the elevated runner, or run `Settings → Dependencies → Repair WinGet Sources`.",
        )
    } else if combined.contains("0x8a150010") || combined.contains("no applicable installer") {
        Some(
            "no applicable installer matched the requested scope/architecture (package may require Machine scope or Administrator privileges).",
        )
    } else if combined.contains("0x8a150011") {
        Some(
            "installer SHA-256 hash mismatch — the vendor may have updated the download; retry shortly.",
        )
    } else if combined.contains("0x8a150014") {
        Some("WinGet could not find a matching installer/uninstaller or matched multiple packages.")
    } else if combined.contains("0x8a15002b") {
        Some("package is already installed at the target version.")
    } else if combined.contains("0x8a150114") {
        Some(
            "this installer does not support WinGet in-place upgrades (`UpgradeBehavior: deny`, 0x8A150114) — use Clean Upgrade (or for Chocolatey, run `choco upgrade chocolatey` from Settings → Dependencies and Pin/Ignore it).",
        )
    } else {
        None
    }
}

/// Returns `true` when WinGet failed because no installer matched the requested scope (e.g.
/// passing `--scope user` to a package such as `Ray-lea.Argus` that only publishes a Machine
/// or default-scope installer).
pub fn is_winget_scope_mismatch_error(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower.contains("no applicable installer")
        || lower.contains("0x8a150010")
        || lower.contains("-1978335216")
        || (lower.contains("0x8a150014") && !lower.contains("no package found"))
}

/// Returns `true` when WinGet could not locate the requested package ID upstream.
pub fn is_winget_package_missing_error(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower.contains("no package found")
        || (lower.contains("0x8a150014") && !lower.contains("applicable installer"))
        || lower.contains("-1978335212")
}

/// Returns `true` when `Chocolatey.Chocolatey` failed under WinGet with `0x8A150114` (`-1978334956`)
/// or an unsupported-upgrade error where `choco upgrade chocolatey` / WinGet Ignore is safer than uninstalling.
pub fn is_chocolatey_winget_conflict(err: Option<&str>, package_id: &str) -> bool {
    if !package_id.eq_ignore_ascii_case("chocolatey.chocolatey") {
        return false;
    }
    let Some(raw) = err else {
        return false;
    };
    let lower = raw.to_ascii_lowercase();
    lower.contains("0x8a150114")
        || lower.contains("-1978334956")
        || lower.contains("does not support upgrading")
        || lower.contains("upgrade is not supported")
}

/// Returns `true` when an upgrade failed for a recoverable installer-mismatch / deny error
/// (`install technology is different` or `0x8A150114` on non-Chocolatey packages) where Clean Upgrade
/// (`winget uninstall` + `winget install`, preserving `%AppData%`) applies cleanly.
pub fn is_clean_upgrade_error(err: Option<&str>, package_id: &str) -> bool {
    let Some(raw) = err else {
        return false;
    };
    if crate::is_os_managed_edge_id(package_id)
        || package_id.eq_ignore_ascii_case("chocolatey.chocolatey")
    {
        // Never offer one-click uninstall + Enterprise MSI reinstall on OS-managed Edge or Chocolatey's core package.
        return false;
    }
    let lower = raw.to_ascii_lowercase();
    if lower.contains("install technology is different") {
        return true;
    }
    lower.contains("0x8a150114")
        || lower.contains("-1978334956")
        || lower.contains("does not support upgrading")
        || lower.contains("upgrade is not supported")
}

/// Formats a captured failure line, optional MSI log detail, and exit code into an actionable message.
pub fn format_winget_error_message(
    code: i32,
    hint: Option<&str>,
    msi_detail: Option<&str>,
) -> String {
    let Some(msg) = hint else {
        if let Some(advice) = winget_hresult_hint(code, None) {
            return format!("winget exited with code 0x{:08X}: {advice}", code as u32);
        }
        return match msi_detail {
            Some(detail) => format!("winget exited with code {code}: {detail}"),
            None => format!("winget exited with code {code}"),
        };
    };
    let lower = msg.to_ascii_lowercase();
    if let Some(detail) = msi_detail {
        let detail_lower = detail.to_ascii_lowercase();
        if detail_lower.contains("already installed for everyone")
            || detail_lower.contains("allusers=1")
        {
            return format!(
                "{msg} ({detail}) — click Retry as Admin to upgrade in Machine Scope (ALLUSERS=1)."
            );
        }
        return format!("{msg} ({detail})");
    }
    if lower.contains("1603") {
        format!("{msg} — close the running app or click Retry as Admin.")
    } else if lower.contains("install technology is different") {
        format!("{msg} — click Clean Upgrade to replace the older installer format automatically.")
    } else if let Some(advice) = winget_hresult_hint(code, Some(msg)) {
        format!("{msg} — {advice}")
    } else {
        format!("{msg} (exit code {code})")
    }
}

/// Formats a non-zero WinGet exit status alongside its captured failure reason & remediation hint.
pub fn format_winget_error(
    status: std::process::ExitStatus,
    out_hint: Option<String>,
    err_hint: Option<String>,
    msi_detail: Option<&str>,
) -> String {
    let code = status.code().unwrap_or(-1);
    let detail = out_hint.or(err_hint);
    format_winget_error_message(code, detail.as_deref(), msi_detail)
}

pub(crate) fn is_spinner_noise(line: &str) -> bool {
    matches!(line, "-" | "\\" | "|" | "/")
        || line
            .chars()
            .all(|c| matches!(c, '█' | '▒' | '░' | ' ' | '-'))
}

pub(crate) fn extract_percentage(line: &str) -> Option<f32> {
    let pct_pos = line.find('%')?;
    let prefix = &line[..pct_pos];
    let digits: String = prefix
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    digits.parse::<f32>().ok().map(|v| v.clamp(0.0, 100.0))
}

/// Estimates download percentage from WinGet lines like `12.4 MB / 42.5 MB`.
pub(crate) fn extract_mb_ratio(line: &str) -> Option<f32> {
    let slash_pos = line.find('/')?;
    let left = line[..slash_pos].trim();
    let right = line[slash_pos + 1..].trim();
    let cur = parse_size_mb(left)?;
    let total = parse_size_mb(right)?;
    if total <= 0.0 {
        return None;
    }
    Some(((cur / total) * 75.0).clamp(1.0, 75.0))
}

/// Extracts downloaded megabytes from WinGet progress lines like `12.4 MB / 42.5 MB`.
pub fn extract_mb_downloaded(line: &str) -> Option<f32> {
    let slash_pos = line.find('/')?;
    let left = line[..slash_pos].trim();
    parse_size_mb(left)
}

/// Entry returned by `winget pin list`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WingetPinEntry {
    pub id: String,
    pub version: String,
    pub pin_type: String,
}

/// Parses `winget pin list` fixed-width table output.
pub fn parse_winget_pin_table(output: &str) -> Vec<WingetPinEntry> {
    parse_fixed_width_table(output)
        .into_iter()
        .filter(|r| !r.id.is_empty())
        .map(|r| WingetPinEntry {
            id: r.id,
            version: r.version,
            pin_type: r.available,
        })
        .collect()
}

/// Parses `winget show --id <id> --versions` output into ordered version strings.
pub fn parse_winget_versions_table(raw: &str) -> Vec<String> {
    let mut versions = Vec::new();
    let mut after_sep = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().all(|c| c == '-') && trimmed.len() >= 4 {
            after_sep = true;
            continue;
        }
        if after_sep {
            let ver = trimmed.split_whitespace().next().unwrap_or("");
            if !ver.is_empty() && !versions.contains(&ver.to_string()) {
                versions.push(ver.to_string());
            }
        }
    }
    versions
}

/// Outcome of a dry-run / test PowerShell hook invocation.
#[derive(Debug, Clone)]
pub struct HookTestResult {
    pub phase: String,
    pub exit_code: Option<i32>,
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Runs a PowerShell hook with dummy `ALTAIR_*` context variables for Settings dry-run preview.
pub async fn dry_run_install_hook(
    script: &str,
    phase: &str,
    prefer_pwsh7: bool,
    timeout_secs: u64,
) -> Result<HookTestResult> {
    let trimmed = script.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("Hook command is empty"));
    }
    let ps_exe = crate::powershell::resolve_powershell_exe(prefer_pwsh7);
    let mut cmd = Command::new(ps_exe);
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        trimmed,
    ])
    .env("ALTAIR_APP_NAME", "Example App")
    .env("ALTAIR_PACKAGE_ID", "Example.App")
    .env("ALTAIR_APP_ID", "Example.App")
    .env("ALTAIR_SOURCE", "winget")
    .env("ALTAIR_ACTION", "install")
    .env("ALTAIR_HOOK_PHASE", phase)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = tokio::time::timeout(
        std::time::Duration::from_secs(timeout_secs.clamp(5, 300)),
        cmd.output(),
    )
    .await
    .map_err(|_| anyhow!("Hook timed out after {}s", timeout_secs.clamp(5, 300)))?
    .context("Failed to execute test hook")?;

    Ok(HookTestResult {
        phase: phase.to_string(),
        exit_code: output.status.code(),
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).trim().to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
    })
}

/// Executes an optional PowerShell hook command before or after package operations.
#[allow(clippy::too_many_arguments)]
pub async fn run_install_hook_with_context(
    script: &str,
    app_name: &str,
    package_id: &str,
    source_name: &str,
    action_name: &str,
    phase: &str,
    prefer_pwsh7: bool,
    timeout_secs: u64,
    tx: &mpsc::Sender<ProgressEvent>,
) -> Result<()> {
    let trimmed = script.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let _ = tx
        .send(ProgressEvent::LogLine(format!(
            "[hook:{phase}] > {trimmed}"
        )))
        .await;

    let ps_exe = crate::powershell::resolve_powershell_exe(prefer_pwsh7);
    let mut cmd = Command::new(ps_exe);
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        trimmed,
    ])
    .env("ALTAIR_APP_NAME", app_name)
    .env("ALTAIR_PACKAGE_ID", package_id)
    .env("ALTAIR_APP_ID", package_id)
    .env("ALTAIR_SOURCE", source_name)
    .env("ALTAIR_ACTION", action_name)
    .env("ALTAIR_HOOK_PHASE", phase)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let clamped_timeout = timeout_secs.clamp(5, 300);
    let output = tokio::time::timeout(
        std::time::Duration::from_secs(clamped_timeout),
        cmd.output(),
    )
    .await
    .map_err(|_| anyhow!("{phase}-operation hook timed out after {clamped_timeout}s"))?
    .context("Failed to execute install hook")?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let _ = tx
            .send(ProgressEvent::LogLine(format!("[hook:{phase}] {line}")))
            .await;
    }
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!(
            "{phase}-operation hook exited with {}: {}",
            output.status,
            stderr.trim()
        ));
    }
    Ok(())
}

/// Executes an optional PowerShell hook command before or after package installation.
pub async fn run_install_hook(
    script: &str,
    app_name: &str,
    package_id: &str,
    phase: &str,
    prefer_pwsh7: bool,
    tx: &mpsc::Sender<ProgressEvent>,
) -> Result<()> {
    run_install_hook_with_context(
        script,
        app_name,
        package_id,
        "winget",
        "install",
        phase,
        prefer_pwsh7,
        60,
        tx,
    )
    .await
}

fn parse_size_mb(segment: &str) -> Option<f32> {
    let tokens: Vec<&str> = segment.split_whitespace().collect();
    if tokens.len() < 2 {
        return None;
    }
    let val: f32 = tokens[tokens.len() - 2].replace(',', ".").parse().ok()?;
    let unit = tokens[tokens.len() - 1].to_ascii_lowercase();
    match unit.as_str() {
        "kb" | "kib" => Some(val / 1024.0),
        "mb" | "mib" => Some(val),
        "gb" | "gib" => Some(val * 1024.0),
        _ => None,
    }
}

/// Extracts a normalized HTTP/HTTPS hostname (`example.com`) from a URL string.
pub fn extract_url_host(raw_url: &str) -> Option<String> {
    let trimmed = raw_url.trim();
    let after_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()?
        .rsplit('@')
        .next()?
        .trim();
    let host = if authority.starts_with('[') {
        authority.split(']').next()?.trim_start_matches('[')
    } else {
        authority.split(':').next()?
    };
    let normalized = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if normalized.is_empty() || (!normalized.contains('.') && normalized != "localhost") {
        return None;
    }
    Some(normalized)
}

/// Extracts `owner/repo` from any GitHub URL if present.
pub fn extract_github_owner_repo(raw_url: &str) -> Option<String> {
    let trimmed = raw_url.trim();
    let idx = trimmed.to_ascii_lowercase().find("github.com/")?;
    let rest = &trimmed[idx + "github.com/".len()..];
    let mut segs = rest.split(['/', '?', '#']).filter(|s| !s.is_empty());
    let owner = segs.next()?;
    let repo = segs.next()?;
    if matches!(
        owner.to_ascii_lowercase().as_str(),
        "orgs" | "topics" | "collections" | "features" | "sponsors" | "settings" | "explore"
    ) {
        return None;
    }
    let clean_repo = repo.strip_suffix(".git").unwrap_or(repo);
    if owner.is_empty() || clean_repo.is_empty() {
        return None;
    }
    Some(format!("{owner}/{clean_repo}"))
}

/// Parses structured description, homepage, publisher, GitHub repo, and SHA-256 from `winget show` output.
pub fn parse_winget_show_metadata(show_output: &str) -> WingetShowMetadata {
    let mut meta = WingetShowMetadata {
        sha256: crate::github::parse_winget_installer_sha256(show_output),
        ..Default::default()
    };
    let mut in_description_block = false;
    let mut desc_lines: Vec<String> = Vec::new();
    let mut candidate_github_urls: Vec<String> = Vec::new();

    for raw_line in show_output.lines() {
        let trimmed = raw_line.trim();
        let lower = trimmed.to_ascii_lowercase();
        let is_indented = raw_line.starts_with("  ") || raw_line.starts_with('\t');

        if in_description_block {
            let starts_new_field = !is_indented
                && trimmed.split_once(':').is_some_and(|(k, _)| {
                    !k.is_empty()
                        && k.len() <= 32
                        && k.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ')
                });
            if !starts_new_field {
                if !trimmed.is_empty() {
                    desc_lines.push(trimmed.to_string());
                } else if !desc_lines.is_empty() {
                    desc_lines.push(String::new());
                }
                continue;
            }
            in_description_block = false;
        }

        if let Some((key_raw, val_raw)) = trimmed.split_once(':') {
            let key = key_raw.trim().to_ascii_lowercase();
            let val = val_raw.trim();
            match key.as_str() {
                "description" => {
                    if !val.is_empty() {
                        desc_lines.push(val.to_string());
                    }
                    in_description_block = true;
                }
                "short description" | "shortdescription" if !val.is_empty() => {
                    meta.short_description = Some(val.to_string());
                }
                "publisher" if !val.is_empty() => {
                    meta.publisher = Some(val.to_string());
                }
                "homepage" if extract_url_host(val).is_some() => {
                    meta.homepage = Some(val.to_string());
                    candidate_github_urls.push(val.to_string());
                }
                "package url" | "publisher url" | "publisher support url" | "release notes url"
                    if extract_url_host(val).is_some() =>
                {
                    candidate_github_urls.push(val.to_string());
                }
                _ => {}
            }
        } else if lower.contains("github.com/") {
            candidate_github_urls.push(trimmed.to_string());
        }
    }

    if !desc_lines.is_empty() {
        let joined = desc_lines.join("\n").trim().to_string();
        if !joined.is_empty() {
            meta.description = Some(joined);
        }
    }
    meta.github_repo = candidate_github_urls
        .into_iter()
        .find_map(|u| extract_github_owner_repo(&u));
    meta
}

/// Extracts `Installer Url:` from `winget show --id ...` output when present.
pub fn parse_winget_installer_url(show_output: &str) -> Option<String> {
    for line in show_output.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if let Some((_, val)) = trimmed.split_once(':')
            && (lower.starts_with("installer url:") || lower.starts_with("installerurl:"))
        {
            let clean = val.trim();
            if extract_url_host(clean).is_some() {
                return Some(clean.to_string());
            }
        }
    }
    None
}
