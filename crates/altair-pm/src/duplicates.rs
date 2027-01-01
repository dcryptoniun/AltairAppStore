use crate::registry::normalize_app_name;
use altair_core::{
    InstallScope, InstalledApp, PackageSourceKind, VersionComparison, compare_versions_clean,
    is_placeholder_version, versions_match_clean,
};
use std::collections::{HashMap, HashSet};

/// Classifies why two or more detected installations appear to be duplicates of the same app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DuplicateReason {
    /// Both a traditional setup installer (`WinGet`, `Chocolatey`, ARP) and a portable build (`Scoop`, GitHub portable) exist.
    SetupAndPortable,
    /// Copies are managed by different package providers (e.g. `WinGet` + `Chocolatey`, or `WinGet` + `Scoop`).
    DifferentProviders,
    /// Copies are installed across Per-User (`HKCU` / `User`) and All-Users (`HKLM` / `Machine`) scopes.
    DifferentScopes,
    /// Copies report distinct installed versions (e.g. stale `v0.8.2` beside `v0.9.0`).
    DifferentVersions,
    /// Copies occupy separate install directories on disk.
    DifferentFolders,
}

impl DuplicateReason {
    /// Concise badge label rendered on Duplicate Advisor cards.
    pub const fn label(self) -> &'static str {
        match self {
            Self::SetupAndPortable => "Setup + Portable",
            Self::DifferentProviders => "Different Providers",
            Self::DifferentScopes => "User & All-Users Scopes",
            Self::DifferentVersions => "Different Versions",
            Self::DifferentFolders => "Different Folders",
        }
    }
}

/// Group of two or more installed entries representing the same logical application.
#[derive(Debug, Clone)]
pub struct DuplicateAppGroup {
    /// Deterministic group identifier (used for dismiss tracking and stable UI keys).
    pub group_key: String,
    /// Friendly application display name for the group header.
    pub display_name: String,
    /// Distinct duplicate dimensions observed across members.
    pub reasons: Vec<DuplicateReason>,
    /// Indices into the caller's `&[InstalledApp]` slice.
    pub member_indices: Vec<usize>,
    /// Index within `member_indices` recommended to keep (`0..member_indices.len()`).
    pub recommended_member_pos: usize,
}

fn extract_channel_tag(app: &InstalledApp) -> Option<&'static str> {
    let hay = format!("{} {}", app.name, app.id).to_ascii_lowercase();
    for channel in [
        "insiders",
        "canary",
        "nightly",
        "developer edition",
        "beta",
        "ptb",
        "esr",
        "ltsc",
        "lts",
    ] {
        let padded = format!(" {hay} ");
        let matches_word = padded.contains(&format!(" {channel} "))
            || padded.contains(&format!("-{channel}"))
            || padded.contains(&format!(".{channel}"))
            || padded.contains(&format!("({channel})"));
        if matches_word {
            return Some(channel);
        }
    }
    None
}

fn is_protected_system_or_runtime(app: &InstalledApp) -> bool {
    let name = app.name.to_ascii_lowercase();
    let publisher = app.publisher.to_ascii_lowercase();
    let raw_id = app.id.to_ascii_lowercase();
    let id = raw_id.strip_prefix("msix\\").unwrap_or(&raw_id);
    let wg_id = app
        .winget_id
        .as_deref()
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let is_msix = raw_id.starts_with("msix\\");

    // 1. Built-in Windows OS MSIX packages & Microsoft Store frameworks/codecs/extensions
    if is_msix
        && (id.starts_with("windows.")
            || (id.starts_with("microsoft.")
                && (id.contains("framework")
                    || id.contains("runtime")
                    || id.contains("extension")
                    || id.contains("languagepack")
                    || id.contains("compatibility")
                    || id.contains("services.store")
                    || id.contains("advertising")
                    || id.starts_with("microsoft.desktopappinstaller")
                    || id.starts_with("microsoft.windowsstore")
                    || id.starts_with("microsoft.storepurchaseapp")
                    || id.starts_with("microsoft.gamingservices")
                    || id.starts_with("microsoft.xbox"))))
    {
        return true;
    }

    // 2. Microsoft & Windows framework package IDs (WinGet IDs or MSIX IDs)
    if id.starts_with("microsoft.dotnet.")
        || wg_id.starts_with("microsoft.dotnet.")
        || id.starts_with("microsoft.vcredist")
        || wg_id.starts_with("microsoft.vcredist")
        || id.contains("microsoft.windowsappruntime")
        || wg_id.contains("microsoft.windowsappruntime")
        || id.contains("microsoft.ui.xaml")
        || id.contains("microsoft.vclibs")
        || id.contains("microsoft.net.native")
        || id.contains("microsoft.winjs")
        || id.contains("microsoft.win32webviewhost")
        || id.contains("microsoft.edgewebview2")
        || wg_id.contains("microsoft.edgewebview2")
        || id.contains("microsoft.directx")
    {
        return true;
    }

    // 3. Side-by-side runtimes, SDKs, redistributables, web/graphics runtimes, & OS updates
    if name.contains("visual c++")
        || name.contains("vc++")
        || name.contains("redistributable")
        || name.contains("windows desktop runtime")
        || name.contains("asp.net core")
        || name.contains("shared framework")
        || name.contains(".net native")
        || name.contains(".net host")
        || name.contains(".net apphost")
        || name.contains("framework package")
        || ((name.contains(".net") || name.contains("dotnet"))
            && (name.contains("sdk")
                || name.contains("runtime")
                || name.contains("targeting pack")
                || name.contains("hosting bundle")))
        || (publisher.contains("microsoft")
            && (name.contains("desktop runtime")
                || name.contains("app runtime")
                || name.contains("gameinput")))
        || name.contains("windowsappruntime")
        || name.contains("windows app runtime")
        || name.contains("webview2")
        || name.contains("windows software development kit")
        || name.contains("windows sdk")
        || name.contains("windows driver kit")
        || name.contains("windows assessment and deployment kit")
        || name.contains("windows adk")
        || name.contains("msxml")
        || name.contains("sql server compact")
        || name.contains("sql server native client")
        || name.contains("odbc driver")
        || name.contains("ole db driver")
        || name.contains("access database engine")
        || name.contains("opencl")
        || name.contains("opengl")
        || name.contains("vulkan runtime")
        || name.contains("nvidia cuda")
        || name.contains("nvidia physx")
        || name.contains("directx")
        || name.contains("language pack")
        || name.contains("proofing tools")
        || name.starts_with("security update for")
        || name.starts_with("update for microsoft")
        || name.starts_with("update for windows")
        || name.starts_with("hotfix for")
        || name.starts_with("python 3.")
        || name.starts_with("python 2.")
        || name.contains("openjdk")
        || name.contains("temurin")
        || name.contains("corretto")
        || name.contains("graalvm")
        || name.contains("java se development kit")
        || name.contains("java(tm) se")
    {
        return true;
    }

    // 4. Hardware vendor drivers/chipsets (publisher-gated to avoid hiding regular apps)
    let hardware_vendor = publisher.contains("microsoft")
        || publisher.contains("intel")
        || publisher.contains("amd")
        || publisher.contains("advanced micro devices")
        || publisher.contains("nvidia")
        || publisher.contains("realtek")
        || publisher.contains("qualcomm");
    hardware_vendor
        && (name.contains("chipset")
            || name.contains("graphics driver")
            || name.contains("display driver")
            || name.contains("audio driver")
            || name.contains("network adapter")
            || name.contains("wireless")
            || name.contains("bluetooth driver"))
}

/// Returns `true` when `app` is a sparse/companion `MSIX\...` stub (e.g. Explorer context-menu
/// shell extension) lacking its own install folder or ARP uninstall command alongside a managed copy.
fn is_companion_msix_stub(app: &InstalledApp, has_managed_sibling: bool) -> bool {
    has_managed_sibling
        && matches!(
            app.source,
            PackageSourceKind::Unknown | PackageSourceKind::MsStore
        )
        && crate::msstore::is_msix_package_id(&app.id)
        && app.install_location.is_none()
        && app.uninstall_command.is_none()
}

/// Extracts a normalized lowercase MSI ProductCode GUID (`"{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}"`)
/// from an `msiexec` uninstall/install command string.
pub fn extract_msi_product_guid(raw_cmd: &str) -> Option<String> {
    let lower = raw_cmd.trim().to_ascii_lowercase();
    if !lower.contains("msiexec") {
        return None;
    }
    let mut start = 0usize;
    while let Some(rel) = lower[start..].find('{') {
        let open = start + rel;
        if let Some(end_rel) = lower[open + 1..].find('}') {
            let inner = &lower[open + 1..open + 1 + end_rel];
            let parts: Vec<&str> = inner.split('-').collect();
            if parts.len() == 5
                && [8, 4, 4, 4, 12]
                    .iter()
                    .zip(parts.iter())
                    .all(|(len, p)| p.len() == *len && p.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                return Some(format!("{{{inner}}}"));
            }
            start = open + 1 + end_rel + 1;
        } else {
            break;
        }
    }
    None
}

/// Returns the MSI ProductCode GUID attached to an installed entry's uninstall commands, if any.
pub fn installed_msi_product_guid(app: &InstalledApp) -> Option<String> {
    app.uninstall_command
        .as_deref()
        .and_then(extract_msi_product_guid)
        .or_else(|| {
            app.quiet_uninstall_command
                .as_deref()
                .and_then(extract_msi_product_guid)
        })
}

/// Ensures at least two copies have distinct uninstall targets so `winget uninstall --id X`
/// cannot accidentally wipe every multi-architecture MSIX entry sharing a single package ID,
/// nor treat an un-uninstallable companion stub or two pointers to the same folder as duplicates.
/// Separate MSI registrations with distinct ProductCode GUIDs are treated as removable duplicates.
fn has_distinct_uninstall_targets(members: &[&InstalledApp]) -> bool {
    let mut keys: HashSet<String> = HashSet::new();
    let mut non_empty_locs: HashSet<String> = HashSet::new();
    let mut any_missing_loc = false;
    let has_managed = members
        .iter()
        .any(|m| m.source != PackageSourceKind::Unknown);

    for m in members {
        if let Some(loc) = normalize_install_location_cmp(m.install_location.as_deref()) {
            non_empty_locs.insert(loc);
        } else {
            any_missing_loc = true;
        }
        let key = if let Some(guid) = installed_msi_product_guid(m) {
            format!("msi-guid|{guid}")
        } else {
            match m.source {
                PackageSourceKind::Unknown => {
                    // An unmanaged entry with neither an ARP uninstall command nor a distinct install
                    // location cannot be uninstalled independently from a managed sibling.
                    if has_managed && m.uninstall_command.is_none() && m.install_location.is_none()
                    {
                        continue;
                    }
                    let scope = m
                        .install_scope
                        .map(|s| format!("{s:?}"))
                        .unwrap_or_default();
                    let loc = normalize_install_location_cmp(m.install_location.as_deref())
                        .unwrap_or_default();
                    let uninst = m
                        .uninstall_command
                        .as_deref()
                        .unwrap_or("")
                        .trim()
                        .to_ascii_lowercase();
                    format!("arp|{}|{scope}|{loc}|{uninst}", m.id.to_ascii_lowercase())
                }
                src => format!("{src:?}|{}", m.effective_package_id().to_ascii_lowercase()),
            }
        };
        keys.insert(key);
    }

    // If every member with a known path points to the exact same folder on disk (and none are
    // portable/Scoop copies), it is a single installation with mirrored metadata entries.
    let all_same_folder = !any_missing_loc
        && non_empty_locs.len() == 1
        && !members.iter().any(|m| is_portable_copy(m));
    if all_same_folder {
        return false;
    }

    keys.len() >= 2
}

pub(crate) fn clean_base_name_for_dup(name: &str) -> String {
    let mut cleaned = name.to_string();
    for marker in [
        "(64-bit)",
        "(32-bit)",
        "(x64)",
        "(x86)",
        "(arm64)",
        "(user)",
        "(machine)",
        "(system)",
        "(portable)",
        "(setup)",
        "[64-bit]",
        "[32-bit]",
        "[portable]",
    ] {
        let lower = cleaned.to_ascii_lowercase();
        if let Some(pos) = lower.find(marker) {
            cleaned.replace_range(pos..pos + marker.len(), " ");
        }
    }

    let mut tokens: Vec<&str> = cleaned.split_whitespace().collect();
    while let Some(last) = tokens.last() {
        let low = last.to_ascii_lowercase();
        if matches!(
            low.as_str(),
            "portable"
                | "setup"
                | "installer"
                | "x64"
                | "x86"
                | "arm64"
                | "64-bit"
                | "32-bit"
                | "-"
        ) {
            tokens.pop();
            continue;
        }
        let trimmed = last.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | 'v' | 'V'));
        if !trimmed.is_empty()
            && trimmed.chars().any(|c| c.is_ascii_digit())
            && trimmed
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.' || c == '-')
        {
            tokens.pop();
            continue;
        }
        break;
    }

    normalize_app_name(&tokens.join(" "))
}

/// Normalizes an install folder path cleanly for cross-copy comparison.
pub(crate) fn normalize_install_location_cmp(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim().trim_matches('"').trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        return None;
    }
    let no_verb = trimmed.strip_prefix(r"\\?\").unwrap_or(trimmed);
    Some(no_verb.replace('/', "\\").to_ascii_lowercase())
}

fn is_portable_copy(app: &InstalledApp) -> bool {
    if app.source == PackageSourceKind::Scoop {
        return true;
    }
    if app.id.to_ascii_lowercase().contains("portable") {
        return true;
    }
    normalize_install_location_cmp(app.install_location.as_deref())
        .is_some_and(|loc| loc.contains("\\altairportable\\") || loc.contains("\\scoop\\apps\\"))
}

fn copy_recommendation_score(
    app: &InstalledApp,
    highest_version: Option<&str>,
    prefer_portable: bool,
) -> i32 {
    let mut score = 0i32;
    let is_highest_ver = highest_version.is_some_and(|hv| {
        !is_placeholder_version(&app.installed_version)
            && versions_match_clean(&app.installed_version, hv)
    });
    if is_highest_ver {
        score += 45;
    }

    score += match app.source {
        PackageSourceKind::Winget => {
            if prefer_portable {
                16
            } else {
                26
            }
        }
        PackageSourceKind::Scoop => {
            if prefer_portable {
                30
            } else {
                20
            }
        }
        PackageSourceKind::GitHub => {
            if prefer_portable && is_portable_copy(app) {
                28
            } else {
                22
            }
        }
        PackageSourceKind::Chocolatey => 18,
        PackageSourceKind::Unknown => 0,
        _ => 10,
    };

    if app.source != PackageSourceKind::Unknown && app.update_source.is_some() {
        score += 10;
    }
    if app.install_scope == Some(InstallScope::User) {
        score += 4;
    }
    if app.is_pinned {
        score += 6;
    }
    score
}

fn collect_reasons(members: &[&InstalledApp]) -> Vec<DuplicateReason> {
    let mut reasons = Vec::new();
    let any_portable = members.iter().any(|m| is_portable_copy(m));
    let any_setup = members.iter().any(|m| !is_portable_copy(m));
    if any_portable && any_setup {
        reasons.push(DuplicateReason::SetupAndPortable);
    }

    let distinct_sources: HashSet<PackageSourceKind> = members.iter().map(|m| m.source).collect();
    if distinct_sources.len() > 1 {
        reasons.push(DuplicateReason::DifferentProviders);
    }

    let distinct_scopes: HashSet<InstallScope> =
        members.iter().filter_map(|m| m.install_scope).collect();
    if distinct_scopes.len() > 1 {
        reasons.push(DuplicateReason::DifferentScopes);
    }

    let distinct_folders: HashSet<String> = members
        .iter()
        .filter_map(|m| normalize_install_location_cmp(m.install_location.as_deref()))
        .collect();
    if distinct_folders.len() > 1 {
        reasons.push(DuplicateReason::DifferentFolders);
    }

    let versions: Vec<&str> = members
        .iter()
        .map(|m| m.installed_version.trim())
        .filter(|v| !is_placeholder_version(v))
        .collect();
    if versions
        .windows(2)
        .any(|w| !versions_match_clean(w[0], w[1]))
        || (versions.len() >= 2
            && versions
                .iter()
                .any(|v| !versions_match_clean(versions[0], v)))
    {
        reasons.push(DuplicateReason::DifferentVersions);
    }

    reasons
}

/// Detects duplicate installations across providers, scopes, folders, and versions while avoiding
/// false positives on developer-tool ecosystems or side-by-side runtimes/SDKs.
pub fn find_duplicate_app_groups(
    installed: &[InstalledApp],
    prefer_portable: bool,
) -> Vec<DuplicateAppGroup> {
    let mut buckets: HashMap<String, Vec<usize>> = HashMap::new();

    for (idx, app) in installed.iter().enumerate() {
        if app.source.is_dev_tool() || is_protected_system_or_runtime(app) {
            continue;
        }
        let channel = extract_channel_tag(app);
        let key = if let Some(slug) = app
            .catalog_slug
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            match channel {
                Some(ch) if !slug.to_ascii_lowercase().contains(ch) => {
                    format!("slug:{}:{ch}", slug.to_ascii_lowercase())
                }
                _ => format!("slug:{}", slug.to_ascii_lowercase()),
            }
        } else {
            let base = clean_base_name_for_dup(&app.name);
            if base.len() < 4 {
                continue;
            }
            match channel {
                Some(ch) => format!("name:{base}:{ch}"),
                None => format!("name:{base}"),
            }
        };
        buckets.entry(key).or_default().push(idx);
    }

    let mut groups = Vec::new();
    for (group_key, mut member_indices) in buckets {
        let has_managed_sibling = member_indices
            .iter()
            .any(|&i| installed[i].source != PackageSourceKind::Unknown);
        member_indices.retain(|&i| !is_companion_msix_stub(&installed[i], has_managed_sibling));
        if member_indices.len() < 2 {
            continue;
        }
        let members: Vec<&InstalledApp> = member_indices.iter().map(|&i| &installed[i]).collect();
        if !has_distinct_uninstall_targets(&members) {
            continue;
        }
        let reasons = collect_reasons(&members);
        if reasons.is_empty() {
            continue;
        }

        // Sort members consistently: highest version desc, then provider display name asc
        member_indices.sort_by(|&a, &b| {
            let va = installed[a].installed_version.trim();
            let vb = installed[b].installed_version.trim();
            let ver_cmp = match (is_placeholder_version(va), is_placeholder_version(vb)) {
                (false, false) => match compare_versions_clean(va, vb) {
                    VersionComparison::Newer => std::cmp::Ordering::Greater,
                    VersionComparison::Older => std::cmp::Ordering::Less,
                    VersionComparison::Equal | VersionComparison::Incomparable => vb.cmp(va),
                },
                (false, true) => std::cmp::Ordering::Less,
                (true, false) => std::cmp::Ordering::Greater,
                (true, true) => std::cmp::Ordering::Equal,
            };
            ver_cmp.then_with(|| {
                installed[a]
                    .source
                    .display_name()
                    .cmp(installed[b].source.display_name())
            })
        });

        let highest_version: Option<String> = member_indices
            .iter()
            .map(|&i| installed[i].installed_version.trim())
            .filter(|v| !is_placeholder_version(v))
            .fold(None, |acc, v| match acc {
                None => Some(v.to_string()),
                Some(cur) => Some(altair_core::prefer_higher_version(&cur, v).to_string()),
            });

        let mut best_pos = 0usize;
        let mut best_score = i32::MIN;
        for (pos, &idx) in member_indices.iter().enumerate() {
            let score = copy_recommendation_score(
                &installed[idx],
                highest_version.as_deref(),
                prefer_portable,
            );
            if score > best_score {
                best_score = score;
                best_pos = pos;
            }
        }

        let display_name = installed[member_indices[best_pos]].name.clone();
        groups.push(DuplicateAppGroup {
            group_key,
            display_name,
            reasons,
            member_indices,
            recommended_member_pos: best_pos,
        });
    }

    groups.sort_by_key(|g| g.display_name.to_ascii_lowercase());
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_app(
        name: &str,
        id: &str,
        version: &str,
        source: PackageSourceKind,
        scope: Option<InstallScope>,
        location: Option<&str>,
        slug: Option<&str>,
    ) -> InstalledApp {
        InstalledApp {
            id: id.to_string(),
            name: name.to_string(),
            publisher: "Acme".to_string(),
            installed_version: version.to_string(),
            available_version: None,
            source,
            update_source: None,
            winget_id: None,
            catalog_slug: slug.map(str::to_string),
            install_location: location.map(str::to_string),
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: scope,
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        }
    }

    #[test]
    fn detects_setup_portable_versions_scopes_and_folders() {
        let installed = vec![
            make_app(
                "Anything",
                "ARP\\User\\X64\\Anything",
                "0.8.2",
                PackageSourceKind::Unknown,
                Some(InstallScope::Machine),
                Some(r"C:\Program Files\Anything"),
                Some("anything"),
            ),
            make_app(
                "Anything",
                "extras/anything",
                "0.9.0",
                PackageSourceKind::Scoop,
                Some(InstallScope::User),
                Some(r"C:\Users\Demo\scoop\apps\anything\current"),
                Some("anything"),
            ),
        ];

        let groups = find_duplicate_app_groups(&installed, false);
        assert_eq!(groups.len(), 1);
        let g = &groups[0];
        assert!(g.reasons.contains(&DuplicateReason::SetupAndPortable));
        assert!(g.reasons.contains(&DuplicateReason::DifferentProviders));
        assert!(g.reasons.contains(&DuplicateReason::DifferentScopes));
        assert!(g.reasons.contains(&DuplicateReason::DifferentVersions));
        assert!(g.reasons.contains(&DuplicateReason::DifferentFolders));
        // v0.9.0 Scoop copy is both newer and managed, so it wins recommendation.
        let rec_idx = g.member_indices[g.recommended_member_pos];
        assert_eq!(installed[rec_idx].installed_version, "0.9.0");
    }

    #[test]
    fn prefers_portable_when_versions_equal_and_prefer_portable_set() {
        let installed = vec![
            make_app(
                "ShareX",
                "ShareX.ShareX",
                "16.1.0",
                PackageSourceKind::Winget,
                Some(InstallScope::Machine),
                Some(r"C:\Program Files\ShareX"),
                Some("sharex"),
            ),
            make_app(
                "ShareX",
                "extras/sharex",
                "16.1.0",
                PackageSourceKind::Scoop,
                Some(InstallScope::User),
                Some(r"C:\Users\Demo\scoop\apps\sharex\current"),
                Some("sharex"),
            ),
        ];

        let setup_pref = find_duplicate_app_groups(&installed, false);
        assert_eq!(
            installed[setup_pref[0].member_indices[setup_pref[0].recommended_member_pos]].source,
            PackageSourceKind::Winget
        );

        let portable_pref = find_duplicate_app_groups(&installed, true);
        assert_eq!(
            installed[portable_pref[0].member_indices[portable_pref[0].recommended_member_pos]]
                .source,
            PackageSourceKind::Scoop
        );
    }

    #[test]
    fn skips_side_by_side_sdks_channels_and_dev_tools() {
        let installed = vec![
            make_app(
                "Microsoft Visual C++ 2015-2022 Redistributable (x64)",
                "Microsoft.VCRedist.2015+.x64",
                "14.40.33810",
                PackageSourceKind::Winget,
                Some(InstallScope::Machine),
                None,
                None,
            ),
            make_app(
                "Microsoft Visual C++ 2015-2022 Redistributable (x86)",
                "Microsoft.VCRedist.2015+.x86",
                "14.40.33810",
                PackageSourceKind::Winget,
                Some(InstallScope::Machine),
                None,
                None,
            ),
            make_app(
                "Visual Studio Code",
                "Microsoft.VisualStudioCode",
                "1.95.0",
                PackageSourceKind::Winget,
                Some(InstallScope::User),
                None,
                None,
            ),
            make_app(
                "Visual Studio Code Insiders",
                "Microsoft.VisualStudioCode.Insiders",
                "1.96.0",
                PackageSourceKind::Winget,
                Some(InstallScope::User),
                None,
                None,
            ),
            make_app(
                "black",
                "black",
                "24.8.0",
                PackageSourceKind::Pipx,
                Some(InstallScope::User),
                None,
                None,
            ),
            make_app(
                "black",
                "black",
                "24.10.0",
                PackageSourceKind::UvTool,
                Some(InstallScope::User),
                None,
                None,
            ),
        ];

        assert!(find_duplicate_app_groups(&installed, false).is_empty());
    }

    #[test]
    fn skips_windows_app_runtime_and_same_winget_id_multi_arch_rows() {
        let installed = vec![
            make_app(
                "WindowsAppRuntime.1.8",
                "Microsoft.WindowsAppRuntime.1.8",
                "< 1.8.12",
                PackageSourceKind::Winget,
                None,
                None,
                None,
            ),
            make_app(
                "WindowsAppRuntime.1.8",
                "Microsoft.WindowsAppRuntime.1.8",
                "1.8.12",
                PackageSourceKind::Winget,
                None,
                None,
                None,
            ),
            make_app(
                "SomeMsixApp",
                "Contoso.SomeMsixApp",
                "2.0.0",
                PackageSourceKind::Winget,
                None,
                None,
                None,
            ),
            make_app(
                "SomeMsixApp",
                "Contoso.SomeMsixApp",
                "2.0.1",
                PackageSourceKind::Winget,
                None,
                None,
                None,
            ),
            make_app(
                "Microsoft .Net Native Framework Package 2.2",
                r"MSIX\Microsoft.NET.Native.Framework.2.2_2.2.29512.0_x64__8wekyb3d8bbwe",
                "2.2.29512.0",
                PackageSourceKind::Unknown,
                None,
                None,
                None,
            ),
            make_app(
                "Microsoft .Net Native Framework Package 2.2",
                r"MSIX\Microsoft.NET.Native.Framework.1.7_1.7.27413.0_x64__8wekyb3d8bbwe",
                "1.7.27413.0",
                PackageSourceKind::Unknown,
                None,
                None,
                None,
            ),
            make_app(
                "Microsoft Edge WebView2 Runtime",
                "Microsoft.EdgeWebView2Runtime",
                "131.0.2903.86",
                PackageSourceKind::Winget,
                Some(InstallScope::Machine),
                None,
                None,
            ),
            make_app(
                "Microsoft Edge WebView2 Runtime",
                "ARP\\User\\X64\\Microsoft EdgeWebView",
                "131.0.2903.99",
                PackageSourceKind::Unknown,
                Some(InstallScope::User),
                None,
                None,
            ),
            make_app(
                "MSXML 4.0 SP2 Parser and SDK",
                "{716E0306-8318-4364-8B8F-0CC4E9376BAC}",
                "4.20.9818.0",
                PackageSourceKind::Unknown,
                Some(InstallScope::Machine),
                None,
                None,
            ),
            make_app(
                "MSXML 4.0 SP3 Parser",
                "{1964C53E-9C15-4D4B-BA94-E92F5019D6A9}",
                "4.30.2107.0",
                PackageSourceKind::Unknown,
                Some(InstallScope::Machine),
                None,
                None,
            ),
            make_app(
                "ODBC Driver 17 for SQL Server",
                "Microsoft.ODBCDriver17",
                "17.10.6.1",
                PackageSourceKind::Winget,
                Some(InstallScope::Machine),
                None,
                None,
            ),
            make_app(
                "ODBC Driver 17 for SQL Server",
                "{ODBC-17-X86}",
                "17.10.6.1",
                PackageSourceKind::Unknown,
                Some(InstallScope::User),
                None,
                None,
            ),
            make_app(
                "Microsoft Windows Desktop Runtime - 10.0.16 (x64)",
                "{D1A048D9-456E-498F-A5DA-EF0FD2D3ED4E}",
                "10.0.16.50000",
                PackageSourceKind::Unknown,
                Some(InstallScope::Machine),
                None,
                None,
            ),
            make_app(
                "Microsoft Windows Desktop Runtime - 9.0.23 (x64)",
                "{ef879c73-93ec-4d74-a158-c3647e5f5330}",
                "9.0.23.36622",
                PackageSourceKind::Unknown,
                Some(InstallScope::Machine),
                None,
                None,
            ),
            make_app(
                "Microsoft Windows Desktop Runtime - 8.0.34 (x64)",
                "{de6ce2b1-81f5-406c-a0ca-534ccdf2ad7e}",
                "8.0.34.36622",
                PackageSourceKind::Unknown,
                Some(InstallScope::Machine),
                None,
                None,
            ),
            make_app(
                "Microsoft ASP.NET Core 8.0.12 - Shared Framework (x64)",
                "{11111111-2222-3333-4444-555555555555}",
                "8.0.12",
                PackageSourceKind::Unknown,
                Some(InstallScope::Machine),
                None,
                None,
            ),
        ];

        assert!(find_duplicate_app_groups(&installed, false).is_empty());
    }

    #[test]
    fn skips_companion_msix_stub_and_same_folder_entries_for_single_vscode_install() {
        let installed = vec![
            make_app(
                "Microsoft Visual Studio Code (User)",
                "Microsoft.VisualStudioCode",
                "1.151.0",
                PackageSourceKind::Winget,
                Some(InstallScope::User),
                Some(r"C:\Users\0xM\AppData\Local\Programs\Microsoft VS Code\"),
                Some("vscode"),
            ),
            make_app(
                "Visual Studio Code",
                r"MSIX\Microsoft.VisualStudioCode_1.0.151.0_neutral__8wekyb3d8bbwe",
                "1.0.151.0",
                PackageSourceKind::Unknown,
                None,
                None,
                Some("vscode"),
            ),
            // Same folder registration should also not be flagged as duplicate
            make_app(
                "Everything",
                "voidtools.Everything",
                "1.4.1.1026",
                PackageSourceKind::Winget,
                Some(InstallScope::Machine),
                Some(r"C:\Program Files\Everything"),
                Some("everything"),
            ),
            make_app(
                "Everything 1.4.1.1026 (x64)",
                "Everything",
                "1.4.1.1026",
                PackageSourceKind::Unknown,
                Some(InstallScope::Machine),
                Some(r"C:\Program Files\Everything\"),
                Some("everything"),
            ),
        ];

        assert!(find_duplicate_app_groups(&installed, false).is_empty());
    }

    #[test]
    fn detects_same_winget_id_msi_duplicates_with_distinct_guids_and_recommends_newer() {
        let mut newer = make_app(
            "ArtCraft Launcher",
            "ArtCraft.CraftLauncher",
            "0.21.2",
            PackageSourceKind::Winget,
            Some(InstallScope::Machine),
            None,
            None,
        );
        newer.uninstall_command =
            Some("MsiExec.exe /X{84AB84DB-3FD6-4EFA-A91D-1D8EB9D51495}".into());
        let mut older = make_app(
            "ArtCraft Launcher",
            "ArtCraft.CraftLauncher",
            "0.13.0",
            PackageSourceKind::Winget,
            Some(InstallScope::Machine),
            None,
            None,
        );
        older.uninstall_command =
            Some("MsiExec.exe /X{59BD8798-B842-4890-8A6F-CB33CB5A242E}".into());

        assert_eq!(
            extract_msi_product_guid("MsiExec.exe /X{59BD8798-B842-4890-8A6F-CB33CB5A242E}"),
            Some("{59bd8798-b842-4890-8a6f-cb33cb5a242e}".into())
        );
        assert_eq!(extract_msi_product_guid("C:\\app\\unins000.exe"), None);

        let installed = vec![older, newer];
        let groups = find_duplicate_app_groups(&installed, false);
        assert_eq!(groups.len(), 1);
        assert!(
            groups[0]
                .reasons
                .contains(&DuplicateReason::DifferentVersions)
        );
        let keep_idx = groups[0].member_indices[groups[0].recommended_member_pos];
        assert_eq!(installed[keep_idx].installed_version, "0.21.2");
    }
}
