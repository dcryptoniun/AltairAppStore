use altair_core::AltairSettings;
use std::collections::HashMap;

/// Outcome of comparing an app's post-update location against its requested/previous folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocationVerificationStatus {
    /// Post-update location matched the requested/original folder after normalization.
    PreservedVerified,
    /// Installer relocated the app to a different directory than requested/previous.
    ChangedByInstaller,
    /// Could not rediscover the app's install location after update.
    VerificationUnavailable,
    /// No custom/previous location applied to this update.
    NotApplicable,
}

impl LocationVerificationStatus {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::PreservedVerified => "Preserved (Verified)",
            Self::ChangedByInstaller => "Changed by Installer",
            Self::VerificationUnavailable => "Verification Unavailable",
            Self::NotApplicable => "Not Applicable",
        }
    }
}

/// Detailed verification record returned after checking post-update install location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocationVerificationOutcome {
    pub status: LocationVerificationStatus,
    pub expected_location: Option<String>,
    pub actual_location: Option<String>,
    pub summary: String,
}

/// Expands `%VAR%` Windows environment variable references using the provided lookup closure.
pub fn expand_env_vars_with(input: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%'
            && let Some(end_rel) = chars[i + 1..].iter().position(|&c| c == '%')
        {
            let name: String = chars[i + 1..i + 1 + end_rel].iter().collect();
            if !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '(' | ')' | ' '))
                && let Some(val) = lookup(&name)
            {
                out.push_str(&val);
                i += end_rel + 2;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Normalizes an install location path for Windows-appropriate case-insensitive comparison,
/// expanding `%ENV_VAR%` references, stripping `\\?\`, quotes, and trailing slashes.
pub fn normalize_location_for_compare(
    raw: &str,
    env_overrides: Option<&HashMap<String, String>>,
) -> String {
    let expanded = expand_env_vars_with(raw, |name| {
        if let Some(map) = env_overrides
            && let Some(v) = map
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.clone())
        {
            return Some(v);
        }
        std::env::var(name).ok()
    });
    AltairSettings::normalize_location_path(&expanded)
        .unwrap_or_default()
        .replace('/', "\\")
        .to_ascii_lowercase()
}

/// Compares the expected (requested or previous) install folder against the actual post-update folder.
pub fn verify_post_update_location(
    expected: Option<&str>,
    actual: Option<&str>,
    env_overrides: Option<&HashMap<String, String>>,
) -> LocationVerificationOutcome {
    let exp_clean = expected.and_then(AltairSettings::normalize_location_path);
    let Some(exp_str) = exp_clean else {
        return LocationVerificationOutcome {
            status: LocationVerificationStatus::NotApplicable,
            expected_location: None,
            actual_location: actual.and_then(AltairSettings::normalize_location_path),
            summary: "No custom or previous install location recorded for verification."
                .to_string(),
        };
    };
    let act_clean = actual.and_then(AltairSettings::normalize_location_path);
    let Some(act_str) = act_clean else {
        return LocationVerificationOutcome {
            status: LocationVerificationStatus::VerificationUnavailable,
            expected_location: Some(exp_str.clone()),
            actual_location: None,
            summary: format!(
                "Could not verify post-update location (expected {exp_str}); app entry reported no InstallLocation after update."
            ),
        };
    };

    let exp_cmp = normalize_location_for_compare(&exp_str, env_overrides);
    let act_cmp = normalize_location_for_compare(&act_str, env_overrides);
    if !exp_cmp.is_empty() && exp_cmp == act_cmp {
        LocationVerificationOutcome {
            status: LocationVerificationStatus::PreservedVerified,
            expected_location: Some(exp_str.clone()),
            actual_location: Some(act_str),
            summary: format!("Verified: install location preserved at {exp_str}."),
        }
    } else {
        LocationVerificationOutcome {
            status: LocationVerificationStatus::ChangedByInstaller,
            expected_location: Some(exp_str.clone()),
            actual_location: Some(act_str.clone()),
            summary: format!(
                "Installer changed location! Requested/previous: {exp_str} → Actual: {act_str}. Altair did not move files automatically."
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_honored_changed_missing_and_equivalent_locations() {
        let mut envs = HashMap::new();
        envs.insert("ProgramFiles".into(), r"C:\Program Files".into());

        // Honored with casing/slash/verbatim differences
        let ok = verify_post_update_location(
            Some(r"D:\Apps\MyTool\"),
            Some(r"\\?\d:/apps/mytool"),
            Some(&envs),
        );
        assert_eq!(ok.status, LocationVerificationStatus::PreservedVerified);

        // Environment variable expansion equivalence
        let env_eq = verify_post_update_location(
            Some(r"%ProgramFiles%\Git"),
            Some(r"C:\Program Files\Git\"),
            Some(&envs),
        );
        assert_eq!(env_eq.status, LocationVerificationStatus::PreservedVerified);

        // Installer ignored requested path and reverted to default C:
        let changed = verify_post_update_location(
            Some(r"D:\Apps\MyTool"),
            Some(r"C:\Program Files\MyTool"),
            Some(&envs),
        );
        assert_eq!(
            changed.status,
            LocationVerificationStatus::ChangedByInstaller
        );
        assert!(changed.summary.contains(r"D:\Apps\MyTool"));
        assert!(changed.summary.contains(r"C:\Program Files\MyTool"));

        // Post-update entry disappeared / has no location
        let missing = verify_post_update_location(Some(r"D:\Apps\MyTool"), None, Some(&envs));
        assert_eq!(
            missing.status,
            LocationVerificationStatus::VerificationUnavailable
        );

        // Not applicable when no expected location
        let na = verify_post_update_location(None, Some(r"C:\Program Files\App"), Some(&envs));
        assert_eq!(na.status, LocationVerificationStatus::NotApplicable);
    }
}
