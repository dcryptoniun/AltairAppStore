//! Deep uninstaller, quiet-flag synthesizer, collision-safe batch orchestrator,
//! safety/confidence scoring engine, rollback/quarantine manager, and multi-scanner leftover engine.

pub mod batch;
pub mod exit_codes;
pub mod fingerprint;
pub mod job_runner;
pub mod process_closer;
pub mod restore_point;
pub mod rollback;
pub mod safety;
pub mod scanners;

pub use batch::{
    BatchCollisionReason, BatchUninstallItem, SleepShutdownGuard, can_run_concurrently,
    can_skip_active_item, pick_next_schedulable_index,
};
pub use exit_codes::{ExitClassification, classify_uninstall_exit_code, msi_busy_backoff_secs};
pub use fingerprint::{
    CertLookupCandidate, FingerprintInput, MsiQuietMode, SilentSupport, UninstallCommandSpec,
    UninstallFingerprint, UninstallerKind, authenticode_candidate_order, build_msi_uninstall_args,
    build_nsis_temp_copy_command, classify_binary_markers, extract_guid, fingerprint_uninstaller,
    inno_dat_companion_path, is_inno_filename,
};
pub use job_runner::{
    JobActivitySample, JobRunOutcome, StallDetector, WatchdogAction, WatchdogConfig, WatchdogState,
    run_uninstaller_in_job,
};
pub use process_closer::{
    CloseProcessOutcome, LockingProcessInfo, RunningLockReport,
    close_processes_gracefully_then_force, find_locking_processes, inspect_app_running_and_locks,
};
pub use restore_point::{
    RestorePointBatchOp, RestorePointEntry, RestorePointOutcome, RestorePointPreflight,
    RestorePointRequest, SystemRestoreStatus, check_restore_point_preflight, create_restore_point,
    delete_restore_point, evaluate_restore_point_preflight, format_wmi_datetime,
    launch_system_restore_wizard, list_restore_points, open_system_protection_settings,
    parse_restore_points_json, sanitize_restore_point_description,
};
pub use rollback::{
    QuarantineItem, QuarantineManifest, RegistryBackupEntry, RegistryBackupValue,
    UninstallBackupSession, format_reg_export_utf16le, list_backup_sessions,
    purge_expired_quarantine, restore_quarantine_session, sanitize_session_slug,
    save_quarantine_manifest, schedule_delete_on_reboot, send_to_recycle_bin_or_quarantine,
    stage_path_to_quarantine, write_reg_backup_file,
};
pub use safety::{
    ConfidenceRecord, ConfidenceScore, ConfidenceTier, OwnershipGraph, is_generic_token,
    is_protected_path, is_protected_registry_key, is_shared_runtime_package, match_product_name,
    normalize_path_str, normalize_registry_path, sift4_distance, size_confidence_adjustment,
};
pub use scanners::{
    JunkCategory, JunkItem, JunkScanContext, JunkTarget, dedup_and_merge_junk_items,
    program_files_orphans::{OrphanProgramDir, scan_program_files_orphans},
    reg_scanner::{
        convert_msi_guid_to_packed, parse_firewall_rule_app_path, path_is_inside_install_location,
        reg_key_exists, rot13_decode,
    },
    run_all_scanners,
};

use altair_core::{InstalledApp, PackageSourceKind};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// User-configurable options for an uninstall or deep cleanup session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UninstallOptions {
    pub create_restore_point: bool,
    pub silent_with_interactive_fallback: bool,
    pub close_running_processes: bool,
    pub scan_leftovers: bool,
    pub dry_run: bool,
    pub force_uninstall: bool,
    pub msi_basic_ui: bool,
    pub quarantine_retention_days: u32,
}

impl Default for UninstallOptions {
    fn default() -> Self {
        Self {
            create_restore_point: true,
            silent_with_interactive_fallback: true,
            close_running_processes: true,
            scan_leftovers: true,
            dry_run: false,
            force_uninstall: false,
            msi_basic_ui: false,
            quarantine_retention_days: 14,
        }
    }
}

/// Complete outcome summary of a deep leftover scan for a single uninstalled app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeepUninstallScanResult {
    pub app_name: String,
    pub fingerprint: UninstallFingerprint,
    pub is_shared_runtime: bool,
    pub items: Vec<JunkItem>,
    pub total_selected_bytes: u64,
    pub dry_run: bool,
}

/// Builds a [`UninstallFingerprint`] directly from an [`InstalledApp`] record.
pub fn fingerprint_installed_app(
    app: &InstalledApp,
    probe_filesystem: bool,
    msi_basic_ui: bool,
) -> UninstallFingerprint {
    let key_name = app
        .registry_key_path
        .as_deref()
        .and_then(|p| p.rsplit('\\').next())
        .or(Some(app.id.as_str()));
    fingerprint_uninstaller(&FingerprintInput {
        raw_uninstall_string: app.uninstall_command.as_deref(),
        quiet_uninstall_string: app.quiet_uninstall_command.as_deref(),
        install_location: app.install_location.as_deref(),
        registry_key_name: key_name,
        registry_value_names: &[],
        bundle_provider_key: app.bundle_provider_key.as_deref(),
        windows_installer: app.windows_installer,
        source: app.source,
        probe_filesystem,
        msi_quiet_mode: Some(if msi_basic_ui {
            MsiQuietMode::BasicUi
        } else {
            MsiQuietMode::Silent
        }),
    })
}

/// Executes a deep leftover scan for `app`, cross-checking all remaining installed apps,
/// running processes, and Windows Restart Manager locked files.
pub fn run_deep_leftover_scan(
    app: &InstalledApp,
    remaining_installed: &[crate::cleanup::InstalledComponentRef],
    running_processes: &[String],
    locked_paths: &[String],
    options: &UninstallOptions,
) -> DeepUninstallScanResult {
    let fingerprint = fingerprint_installed_app(app, true, options.msi_basic_ui);
    let ownership_graph =
        OwnershipGraph::build(remaining_installed, running_processes, locked_paths);
    let app_executables = collect_install_dir_exes(app.install_location.as_deref());

    let ctx = JunkScanContext {
        app_name: app.name.clone(),
        publisher: app.publisher.clone(),
        install_location: app.install_location.as_deref().map(PathBuf::from),
        uninstaller_exe: fingerprint.exe_path.as_deref().map(PathBuf::from),
        uninstaller_kind: fingerprint.kind,
        registry_key_path: app.registry_key_path.clone(),
        bundle_provider_key: fingerprint
            .bundle_provider_key
            .clone()
            .or_else(|| app.bundle_provider_key.clone()),
        app_executables,
        is_store_app: app.source == PackageSourceKind::MsStore,
        no_remove: app.no_remove,
        ownership_graph,
    };

    let items = run_all_scanners(&ctx);
    let total_selected_bytes = items
        .iter()
        .filter(|i| i.selected && i.can_select())
        .map(|i| i.size_bytes)
        .sum();
    let is_shared_runtime = is_shared_runtime_package(&app.name, &app.publisher);

    DeepUninstallScanResult {
        app_name: app.name.clone(),
        fingerprint,
        is_shared_runtime,
        items,
        total_selected_bytes,
        dry_run: options.dry_run,
    }
}

fn collect_install_dir_exes(install_location: Option<&str>) -> Vec<String> {
    let Some(loc) = install_location else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(loc) else {
        return Vec::new();
    };
    entries
        .take(48)
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| x.eq_ignore_ascii_case("exe"))
            {
                let name = p.file_name()?.to_str()?.to_string();
                let low = name.to_ascii_lowercase();
                if low.starts_with("unins") || low == "update.exe" {
                    None
                } else {
                    Some(name)
                }
            } else {
                None
            }
        })
        .collect()
}
