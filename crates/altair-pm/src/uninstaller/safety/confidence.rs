use serde::{Deserialize, Serialize};

/// 5-tier confidence scale controlling visibility and default selection of discovered leftovers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ConfidenceTier {
    /// Score `>= 80`: Exact `InstallLocation`, orphaned ARP key, broken `.lnk`, explicit MSI/Firewall link.
    VeryGood,
    /// Score `50..=79`: Exact `<Publisher>\<App>` with no other app sharing it.
    Good,
    /// Score `20..=49`: Fuzzy match, user saves (`Documents`), Services/Tasks, COM/ShellEx, large `AppData`.
    Questionable,
    /// Score `< 20`: Weak/generic token match or risky shared root — hidden by default behind toggle.
    Bad,
    /// Hard-blocked by immutable denylist, Cross-App Ownership Graph, or active process/file lock.
    Protected,
}

impl ConfidenceTier {
    pub const fn from_score(score: i32, blocked: bool) -> Self {
        if blocked {
            Self::Protected
        } else if score >= 80 {
            Self::VeryGood
        } else if score >= 50 {
            Self::Good
        } else if score >= 20 {
            Self::Questionable
        } else {
            Self::Bad
        }
    }

    pub const fn default_checked(self) -> bool {
        matches!(self, Self::VeryGood | Self::Good)
    }

    pub const fn visible_by_default(self) -> bool {
        matches!(self, Self::VeryGood | Self::Good | Self::Questionable)
    }

    pub const fn can_select(self) -> bool {
        !matches!(self, Self::Protected)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::VeryGood => "Very Good",
            Self::Good => "Good",
            Self::Questionable => "Questionable",
            Self::Bad => "Bad (Risky)",
            Self::Protected => "Protected",
        }
    }
}

/// One explainable scoring signal contributing to a leftover item's total confidence score
/// (displayed in the `"Why was this matched?"` tooltip).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConfidenceRecord {
    pub delta: i32,
    pub reason: String,
}

impl ConfidenceRecord {
    pub fn new(delta: i32, reason: impl Into<String>) -> Self {
        Self {
            delta,
            reason: reason.into(),
        }
    }
}

/// Aggregated confidence evaluation for a leftover candidate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfidenceScore {
    pub score: i32,
    pub tier: ConfidenceTier,
    pub blocked: bool,
    pub records: Vec<ConfidenceRecord>,
}

impl ConfidenceScore {
    pub fn evaluate(records: Vec<ConfidenceRecord>, blocked: bool) -> Self {
        let score: i32 = records.iter().map(|r| r.delta).sum();
        let tier = ConfidenceTier::from_score(score, blocked);
        Self {
            score,
            tier,
            blocked,
            records,
        }
    }

    /// Merges non-duplicate confidence records from another scanner hit on the same item.
    pub fn merge_records(&mut self, incoming: Vec<ConfidenceRecord>, blocked: bool) {
        for rec in incoming {
            if !self.records.contains(&rec) {
                self.records.push(rec);
            }
        }
        self.blocked |= blocked;
        self.score = self.records.iter().map(|r| r.delta).sum();
        self.tier = ConfidenceTier::from_score(self.score, self.blocked);
    }

    pub fn summary_tooltip(&self) -> String {
        self.records
            .iter()
            .map(|r| {
                if r.delta >= 0 {
                    format!("+{} — {}", r.delta, r.reason)
                } else {
                    format!("{} — {}", r.delta, r.reason)
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Bounded Sift4-style edit distance used for fuzzy leftover matching (matching BCUninstaller's `Sift4`).
pub fn sift4_distance(s1: &str, s2: &str, max_offset: usize) -> usize {
    let a: Vec<char> = s1.chars().collect();
    let b: Vec<char> = s2.chars().collect();
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }

    let mut c1 = 0usize;
    let mut c2 = 0usize;
    let mut lcss = 0usize;
    let mut local_cs = 0usize;
    let mut trans = 0usize;
    let mut offset_arr: Vec<(usize, usize, bool)> = Vec::new();

    while c1 < a.len() && c2 < b.len() {
        if a[c1] == b[c2] {
            local_cs += 1;
            let mut is_trans = false;
            let i = 0;
            while let Some(&(oc1, oc2, otrans)) = offset_arr.get(i) {
                if c1 <= oc1 || c2 <= oc2 {
                    is_trans = c1.abs_diff(c2) >= oc1.abs_diff(oc2);
                    if is_trans {
                        trans += 1;
                    } else if !otrans {
                        offset_arr[i].2 = true;
                        trans += 1;
                    }
                    break;
                }
                offset_arr.remove(i);
            }
            offset_arr.push((c1, c2, is_trans));
        } else {
            lcss += local_cs;
            local_cs = 0;
            if c1 != c2 {
                c1 = c1.max(c2);
                c2 = c1;
            }
            for i in 0..max_offset {
                if c1 + i >= a.len() && c2 + i >= b.len() {
                    break;
                }
                if c1 + i < a.len() && a[c1 + i] == b[c2] {
                    c1 += i;
                    local_cs += 1;
                    break;
                }
                if c2 + i < b.len() && a[c1] == b[c2 + i] {
                    c2 += i;
                    local_cs += 1;
                    break;
                }
            }
        }
        c1 += 1;
        c2 += 1;
        if c1 >= a.len() || c2 >= b.len() {
            lcss += local_cs;
            local_cs = 0;
            c1 = c1.min(c2);
            c2 = c1;
        }
    }
    lcss += local_cs;
    let base = a.len().max(b.len()).saturating_sub(lcss);
    base.saturating_add(trans)
}

/// Evaluates fuzzy similarity between a candidate folder/key name and an app's product/publisher name.
/// Returns `Some(distance)` when matched (`0` = exact), or `None` when too short or unrelated.
/// Strips publisher prefix from product name (BCU's `ConfidenceGenerators.MatchStringToProductName`).
pub fn match_product_name(app_name: &str, publisher: &str, candidate: &str) -> Option<usize> {
    let prod = app_name.trim().to_ascii_lowercase();
    let cand = candidate.replace('_', " ").trim().to_ascii_lowercase();
    if prod.len().min(cand.len()) <= 4 {
        return None;
    }

    let d = sift4_distance(&prod, &cand, 2);
    if d <= 1 {
        return Some(d);
    }

    let pub_low = publisher.trim().to_ascii_lowercase();
    if pub_low.len() > 4 && prod.contains(&pub_low) {
        let trimmed = prod.replace(&pub_low, "").trim().to_string();
        if trimmed.len() > 4 {
            let d2 = sift4_distance(&trimmed, &cand, 2);
            if d2 <= 2 {
                return Some(d2);
            }
        }
    }
    None
}

/// Applies BCU-safe size penalty rules for non-`InstallLocation` user folders while safely
/// accounting for `size_incomplete` (truncated scans must never be assumed "small").
pub fn size_confidence_adjustment(
    size_bytes: u64,
    size_incomplete: bool,
    is_install_location: bool,
) -> Option<ConfidenceRecord> {
    if is_install_location {
        return None;
    }
    const MB_50: u64 = 50 * 1024 * 1024;
    const MB_500: u64 = 500 * 1024 * 1024;
    if size_bytes >= MB_500 {
        Some(ConfidenceRecord::new(
            -45,
            "Large folder (> 500 MB) outside InstallLocation — may hold user data",
        ))
    } else if size_incomplete {
        Some(ConfidenceRecord::new(
            -25,
            "Size scan truncated (> 1024 files or timeout) — review before deleting",
        ))
    } else if size_bytes >= MB_50 {
        Some(ConfidenceRecord::new(
            -20,
            "Folder > 50 MB outside InstallLocation — may hold caches, licenses, or projects",
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_tiers_and_merges_duplicate_records() {
        let mut s = ConfidenceScore::evaluate(
            vec![ConfidenceRecord::new(55, "Exact publisher/app folder")],
            false,
        );
        assert_eq!(s.tier, ConfidenceTier::Good);
        assert!(s.tier.default_checked());

        s.merge_records(
            vec![
                ConfidenceRecord::new(55, "Exact publisher/app folder"), // duplicate ignored
                ConfidenceRecord::new(30, "Referenced by broken shortcut"),
            ],
            false,
        );
        assert_eq!(s.score, 85);
        assert_eq!(s.tier, ConfidenceTier::VeryGood);
        assert_eq!(s.records.len(), 2);

        s.merge_records(
            vec![ConfidenceRecord::new(-100, "Shared with active app")],
            true,
        );
        assert_eq!(s.tier, ConfidenceTier::Protected);
        assert!(!s.tier.can_select());
        assert!(!s.tier.default_checked());
    }

    #[test]
    fn sift4_and_publisher_stripped_matching_work() {
        assert_eq!(sift4_distance("firefox", "firefox", 2), 0);
        assert!(sift4_distance("obsidian", "obsidan", 2) <= 2);
        assert_eq!(
            match_product_name("Mozilla Firefox", "Mozilla", "Firefox"),
            Some(0)
        );
        assert_eq!(match_product_name("App", "Co", "App"), None);
    }

    #[test]
    fn truncated_size_is_penalized_instead_of_treated_as_small() {
        let rec = size_confidence_adjustment(1024, true, false).unwrap();
        assert!(rec.delta < 0);
        assert!(size_confidence_adjustment(1024, true, true).is_none());
        assert!(
            size_confidence_adjustment(600 * 1024 * 1024, false, false)
                .unwrap()
                .delta
                <= -40
        );
    }
}
