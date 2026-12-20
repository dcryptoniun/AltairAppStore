use crate::app::AltairApp;
use altair_core::PackageSourceKind;
use altair_pm::{PackageManagerKind, ProviderHealthState};
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::*;

mod dependencies_grid;
mod github_pat_card;
mod sources_grid;
mod summary;

pub(super) fn source_dep_kind(source: PackageSourceKind) -> Option<PackageManagerKind> {
    match source {
        PackageSourceKind::Winget | PackageSourceKind::MsStore => Some(PackageManagerKind::Winget),
        PackageSourceKind::Scoop => Some(PackageManagerKind::Scoop),
        PackageSourceKind::Chocolatey => Some(PackageManagerKind::Chocolatey),
        PackageSourceKind::Npm => Some(PackageManagerKind::Node),
        PackageSourceKind::Pipx => Some(PackageManagerKind::Pipx),
        PackageSourceKind::UvTool => Some(PackageManagerKind::Uv),
        PackageSourceKind::DotNet => Some(PackageManagerKind::DotNet),
        PackageSourceKind::Cargo => Some(PackageManagerKind::Cargo),
        PackageSourceKind::Bun => Some(PackageManagerKind::Bun),
        PackageSourceKind::Pip => Some(PackageManagerKind::Pip),
        PackageSourceKind::Vcpkg => Some(PackageManagerKind::Vcpkg),
        PackageSourceKind::PowerShellGallery => Some(PackageManagerKind::WindowsPowerShell),
        PackageSourceKind::GitHub | PackageSourceKind::Unknown => None,
    }
}

pub(super) fn is_runtime_installed(
    state: &crate::state::AltairState,
    source: PackageSourceKind,
) -> bool {
    source_dep_kind(source)
        .and_then(|k| state.pm_dependencies.iter().find(|d| d.kind == k))
        .map(|d| d.installed)
        .unwrap_or(true)
}

pub(super) fn health_summary(
    entry: &altair_pm::ProviderDiagnosticEntry,
    cx: &App,
) -> (ProviderHealthState, Hsla, String) {
    let worst = if entry.inventory_state == ProviderHealthState::ScanFailed
        || entry.update_state == ProviderHealthState::ScanFailed
    {
        ProviderHealthState::ScanFailed
    } else if entry.inventory_state == ProviderHealthState::Unavailable {
        ProviderHealthState::Unavailable
    } else if entry.inventory_state == ProviderHealthState::Disabled {
        ProviderHealthState::Disabled
    } else if entry.update_state == ProviderHealthState::OfflineSkipped {
        ProviderHealthState::OfflineSkipped
    } else {
        entry.inventory_state
    };
    let color = match worst {
        ProviderHealthState::Ready => cx.theme().success,
        ProviderHealthState::ScanFailed => cx.theme().danger,
        ProviderHealthState::Unavailable | ProviderHealthState::OfflineSkipped => {
            cx.theme().warning
        }
        ProviderHealthState::Disabled | ProviderHealthState::NotScanned => {
            cx.theme().muted_foreground
        }
    };
    let detail = match &entry.error_summary {
        Some(err) => err.clone(),
        None => format!(
            "{} packages • {} updates{}",
            entry.inventory_count,
            entry.update_count,
            entry
                .last_checked_hms
                .as_deref()
                .map(|t| format!(" • checked {t}"))
                .unwrap_or_default()
        ),
    };
    (worst, color, detail)
}

pub(super) fn effective_enabled_counts(
    state: &crate::state::AltairState,
    sources: &[PackageSourceKind],
) -> (usize, usize) {
    let mut active = 0usize;
    let mut missing = 0usize;
    for src in sources {
        if state.settings.is_source_enabled(*src) {
            if is_runtime_installed(state, *src) {
                active += 1;
            } else {
                missing += 1;
            }
        }
    }
    (active, missing)
}

pub(super) fn render_providers_section(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let pat_card = github_pat_card::render_github_pat_card(app_root, view.clone(), cx);
    v_flex()
        .gap_4()
        .w_full()
        .child(summary::render_summary_strip(state, cx))
        .child(sources_grid::render_sources_section(
            state,
            view.clone(),
            pat_card,
            cx,
        ))
        .child(dependencies_grid::render_dependencies_section(
            state, view, cx,
        ))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::source_dep_kind;
    use altair_core::PackageSourceKind;
    use altair_pm::PackageManagerKind;

    #[test]
    fn source_dep_kind_maps_known_sources() {
        assert_eq!(
            source_dep_kind(PackageSourceKind::Scoop),
            Some(PackageManagerKind::Scoop)
        );
        assert_eq!(
            source_dep_kind(PackageSourceKind::Vcpkg),
            Some(PackageManagerKind::Vcpkg)
        );
        assert_eq!(source_dep_kind(PackageSourceKind::GitHub), None);
    }
}
