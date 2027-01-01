//! Fail-safe, reversible Windows 10/11 Debloater & Privacy Optimizer engine.
//!
//! Architecture:
//! - Declarative TOML rules live in `altair-core::debloat` (embedded & schema-validated).
//! - Immutable safety denylists (`safety.rs`) are enforced in BOTH the planner and `altair-elevator.exe`.
//! - Every apply captures a fail-closed snapshot + double-clickable UTF-16LE `.reg` rollback file.
//! - User-scope changes execute directly with zero UAC; system-scope ops batch into a single UAC call.

pub mod backend;
pub mod env;
pub mod planner;
pub mod safety;
pub mod snapshot;

pub use backend::{
    BatchedWindowsDebloatBackend, DebloatBackend, InstalledAppxPackage, MockDebloatBackend,
    WindowsDebloatBackend, parse_appx_packages_json, restart_windows_explorer,
};
pub use env::{SystemEnvironment, detect_system_environment};
pub use planner::{
    DebloatApplyReport, DebloatExecutionPlan, DebloatHealthSummary, DebloatScanResult, DiffItem,
    DriftItem, EvaluatedAppxApp, EvaluatedTweak, PlannedOp, build_execution_plan,
    classify_appx_packages, compute_health_summary, detect_profile_drift, evaluate_all_tweaks,
    execute_plan_with_backend, planned_op_to_elevated, scan_debloat_state, stage_preset,
    verify_single_op,
};
pub use safety::{
    check_tweak_compatibility, is_protected_appx, is_protected_registry_target,
    is_protected_scheduled_task, is_protected_service, validate_appx_package_name,
    validate_optional_feature_name, validate_scheduled_task_path, validate_service_name,
    validate_tweak_action, validate_tweak_for_execution,
};
pub use snapshot::{
    DebloatSnapshot, DebloatSnapshotSummary, OptionalFeatureSnapshotEntry, RegistrySnapshotEntry,
    RemovedAppxSnapshotEntry, RollbackReport, ServiceSnapshotEntry, TaskSnapshotEntry,
    delete_snapshot, format_debloat_reg_rollback_utf16le, list_snapshots, load_snapshot,
    make_snapshot_id, parse_restore_point_sequence, prune_old_snapshots,
    rollback_snapshot_with_backend, save_snapshot, update_snapshot_restore_point_seq,
};

#[cfg(test)]
mod tests {
    use super::*;
    use altair_core::{
        AppClassification, RegHive, RegValue, ServiceStartMode, TweakState,
        load_embedded_bloat_rules, load_embedded_presets, load_embedded_tweaks,
    };
    use std::collections::{BTreeMap, BTreeSet};

    fn test_temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "altair_debloat_test_{name}_{}_{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn every_embedded_tweak_passes_immutable_safety_allowlists() {
        let tweaks = load_embedded_tweaks().unwrap();
        for t in &tweaks {
            for action in &t.actions {
                validate_tweak_action(action)
                    .unwrap_or_else(|e| panic!("Tweak '{}' failed safety allowlist: {e}", t.id));
            }
        }
    }

    #[test]
    fn immutable_denylist_blocks_critical_os_components_and_injection() {
        // Protected AppX packages
        assert!(is_protected_appx("Microsoft.WindowsStore"));
        assert!(is_protected_appx(
            "Microsoft.DesktopAppInstaller_1.23.0_x64__8wekyb3d8bbwe"
        ));
        assert!(is_protected_appx("Microsoft.VCLibs.140.00"));
        assert!(is_protected_appx("Microsoft.SecHealthUI"));
        assert!(is_protected_appx("AltairAppStore"));
        assert!(!is_protected_appx("Clipchamp.Clipchamp"));
        assert!(validate_appx_package_name("Clipchamp; calc.exe").is_err());

        // Protected services
        assert!(is_protected_service("WinDefend"));
        assert!(is_protected_service("wuauserv"));
        assert!(is_protected_service("TrustedInstaller"));
        assert!(is_protected_service("mpssvc"));
        assert!(!is_protected_service("DiagTrack"));
        assert!(validate_service_name("DiagTrack & whoami").is_err());

        // Protected / non-allowlisted registry targets
        assert!(is_protected_registry_target(
            RegHive::Hklm,
            r"SOFTWARE\Policies\Microsoft\Windows Defender",
            "DisableAntiSpyware"
        ));
        assert!(is_protected_registry_target(
            RegHive::Hklm,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
            "BadKey"
        ));
        assert!(!is_protected_registry_target(
            RegHive::Hkcu,
            r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
            "Enabled"
        ));

        // Tasks & optional features
        assert!(is_protected_scheduled_task(
            r"\Microsoft\Windows\WindowsUpdate\Scheduled Start"
        ));
        assert!(!is_protected_scheduled_task(
            r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator"
        ));
        assert!(validate_optional_feature_name("NetFx3").is_err());
        assert!(validate_optional_feature_name("Recall").is_ok());
    }

    #[test]
    fn full_apply_verify_drift_and_exact_rollback_roundtrip() {
        let dir = test_temp_dir("roundtrip");
        let tweaks = load_embedded_tweaks().unwrap();
        let rules = load_embedded_bloat_rules().unwrap();
        let presets = load_embedded_presets().unwrap();

        let env = SystemEnvironment {
            os_build: 26200, // Windows 11 25H2
            ..Default::default()
        };
        let backend = MockDebloatBackend::with_env(env);
        // Seed one existing value (DWORD 1) and leave others absent to test both restore & delete!
        backend.seed_registry(
            RegHive::Hkcu,
            r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
            "Enabled",
            RegValue::Dword(1),
        );
        backend.seed_service("DiagTrack", ServiceStartMode::Automatic);
        backend.seed_task(
            r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator",
            true,
        );
        backend.seed_appx(InstalledAppxPackage {
            name: "Clipchamp.Clipchamp".into(),
            package_full_name: "Clipchamp.Clipchamp_3.0_x64__yxz".into(),
            package_family_name: "Clipchamp.Clipchamp_yxz".into(),
            publisher: "CN=Microsoft".into(),
            version: "3.0.0".into(),
            non_removable: false,
            is_framework: false,
            signature_kind: "Store".into(),
        });
        backend.seed_appx(InstalledAppxPackage {
            name: "Microsoft.WindowsStore".into(),
            package_full_name: "Microsoft.WindowsStore_22400_x64__8wekyb3d8bbwe".into(),
            package_family_name: "Microsoft.WindowsStore_8wekyb3d8bbwe".into(),
            publisher: "CN=Microsoft".into(),
            version: "22400".into(),
            non_removable: true,
            is_framework: false,
            signature_kind: "System".into(),
        });

        let scan_before = scan_debloat_state(&tweaks, &rules, &backend);
        assert_eq!(scan_before.summary.applied_tweaks, 0);
        assert_eq!(scan_before.summary.bloat_candidates_installed, 1);

        // Safe preset never selects protected or bloat apps!
        let safe_preset = presets.iter().find(|p| p.id == "safe-recommended").unwrap();
        let (staged_tweaks, staged_apps) = stage_preset(safe_preset, &scan_before);
        assert!(staged_apps.is_empty());
        assert!(staged_tweaks.len() >= 15);

        let plan = build_execution_plan(
            "Safe Recommended",
            &tweaks,
            &staged_tweaks,
            &scan_before.appx_apps,
            &staged_apps,
            false,
            &backend,
        );
        assert!(!plan.is_empty());
        assert!(!plan.user_ops.is_empty());
        assert!(!plan.admin_ops.is_empty());
        assert!(!plan.requires_advanced_confirm);

        let report = execute_plan_with_backend(&plan, &dir, &backend).unwrap();
        assert!(report.failed.is_empty());
        assert!(report.verification_mismatches.is_empty());
        let snap_id = report.snapshot_id.expect("snapshot must be created");
        assert!(report.reg_backup_path.as_ref().unwrap().exists());

        // Check drift after Windows Update silently flips AdvertisingInfo back to 1
        let scan_after = scan_debloat_state(&tweaks, &rules, &backend);
        assert!(scan_after.summary.applied_tweaks >= 15);
        backend.seed_registry(
            RegHive::Hkcu,
            r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
            "Enabled",
            RegValue::Dword(1),
        );
        let scan_drifted = scan_debloat_state(&tweaks, &rules, &backend);
        let drift = detect_profile_drift(&report.applied_tweak_ids, &scan_drifted.tweaks);
        assert!(drift.iter().any(|d| d.tweak_id == "privacy-advertising-id"));

        // Exact rollback restores DWORD 1 AND deletes originally-absent values!
        let snap = load_snapshot(&dir, &snap_id).unwrap();
        let rb = rollback_snapshot_with_backend(&snap, &backend);
        assert!(rb.failed.is_empty());
        assert_eq!(
            backend
                .read_registry(
                    RegHive::Hkcu,
                    r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
                    "Enabled"
                )
                .unwrap(),
            Some(RegValue::Dword(1))
        );
        assert_eq!(
            backend
                .read_registry(
                    RegHive::Hkcu,
                    r"Software\Microsoft\Windows\CurrentVersion\Privacy",
                    "TailoredExperiencesWithDiagnosticDataEnabled"
                )
                .unwrap(),
            None
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn win10_build_gates_win11_ai_tweaks_and_mdm_locks_policy_tweaks() {
        let tweaks = load_embedded_tweaks().unwrap();
        let env = SystemEnvironment {
            os_build: 19045, // Windows 10 22H2
            is_mdm_or_domain_managed: true,
            ..Default::default()
        };
        let backend = MockDebloatBackend::with_env(env.clone());
        let eval = evaluate_all_tweaks(&tweaks, &backend, &env);

        let recall = eval
            .iter()
            .find(|t| t.def.id == "ai-disable-recall")
            .unwrap();
        assert!(matches!(recall.state, TweakState::Unsupported(_)));

        let telemetry = eval
            .iter()
            .find(|t| t.def.id == "privacy-telemetry-level")
            .unwrap();
        assert_eq!(telemetry.state, TweakState::ManagedByPolicy);
    }

    #[test]
    fn partial_state_and_protected_appx_refusal() {
        let tweaks = load_embedded_tweaks().unwrap();
        let rules = load_embedded_bloat_rules().unwrap();
        let backend = MockDebloatBackend::default();

        // Only 1 of 2 keys in gaming-disable-gamedvr applied -> Partial!
        backend.seed_registry(
            RegHive::Hkcu,
            r"System\GameConfigStore",
            "GameDVR_Enabled",
            RegValue::Dword(0),
        );
        let eval = evaluate_all_tweaks(&tweaks, &backend, &backend.env);
        let dvr = eval
            .iter()
            .find(|t| t.def.id == "gaming-disable-gamedvr")
            .unwrap();
        assert_eq!(dvr.state, TweakState::Partial);

        // Attempting to stage Microsoft.WindowsStore must be skipped!
        let appx = classify_appx_packages(
            vec![InstalledAppxPackage {
                name: "Microsoft.WindowsStore".into(),
                package_full_name: "Microsoft.WindowsStore_1_x64__8wekyb3d8bbwe".into(),
                package_family_name: "Microsoft.WindowsStore_8wekyb3d8bbwe".into(),
                publisher: "CN=Microsoft".into(),
                version: "1.0".into(),
                non_removable: false,
                is_framework: false,
                signature_kind: "Store".into(),
            }],
            &rules,
        );
        assert_eq!(appx[0].classification, AppClassification::ProtectedSystem);
        let mut staged_apps = BTreeSet::new();
        staged_apps.insert("Microsoft.WindowsStore_1_x64__8wekyb3d8bbwe".into());
        let plan = build_execution_plan(
            "Test",
            &tweaks,
            &BTreeMap::new(),
            &appx,
            &staged_apps,
            false,
            &backend,
        );
        assert!(plan.is_empty());
        assert_eq!(plan.skipped.len(), 1);
    }

    #[test]
    fn reg_rollback_export_uses_utf16le_bom_and_deletion_syntax() {
        let bytes = format_debloat_reg_rollback_utf16le(&[
            RegistrySnapshotEntry {
                hive: RegHive::Hkcu,
                path: r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo".into(),
                name: "Enabled".into(),
                before: Some(RegValue::Dword(1)),
                after: RegValue::Dword(0),
            },
            RegistrySnapshotEntry {
                hive: RegHive::Hkcu,
                path: r"Software\Policies\Microsoft\Windows\WindowsCopilot".into(),
                name: "TurnOffWindowsCopilot".into(),
                before: None,
                after: RegValue::Dword(1),
            },
        ]);
        assert_eq!(&bytes[..2], &[0xFF, 0xFE]);
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let text = String::from_utf16(&units).unwrap();
        assert!(text.contains("Windows Registry Editor Version 5.00"));
        assert!(text.contains(r#""Enabled"=dword:00000001"#));
        assert!(text.contains(r#""TurnOffWindowsCopilot"=-"#));
    }

    #[test]
    fn mid_apply_failure_is_captured_and_rollback_safe() {
        let dir = test_temp_dir("partial_fail");
        let tweaks = load_embedded_tweaks().unwrap();
        let backend = MockDebloatBackend::default();
        *backend.fail_writes_on.lock().unwrap() = Some("TailoredExperiences".into());

        let mut staged = BTreeMap::new();
        staged.insert("privacy-advertising-id".into(), true);
        staged.insert("privacy-tailored-experiences".into(), true);
        let plan = build_execution_plan(
            "Partial Fail Test",
            &tweaks,
            &staged,
            &[],
            &BTreeSet::new(),
            false,
            &backend,
        );
        let report = execute_plan_with_backend(&plan, &dir, &backend).unwrap();
        assert_eq!(report.succeeded, 1);
        assert_eq!(report.failed.len(), 1);
        assert!(report.snapshot_id.is_some());

        let snap = load_snapshot(&dir, report.snapshot_id.as_deref().unwrap()).unwrap();
        let rb = rollback_snapshot_with_backend(&snap, &backend);
        assert!(rb.failed.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_single_and_array_appx_json() {
        let single = r#"{"Name":"Clipchamp.Clipchamp","PackageFullName":"Clipchamp.Clipchamp_1_x64__yxz","PackageFamilyName":"Clipchamp.Clipchamp_yxz","Publisher":"CN=Microsoft","Version":"1.0","NonRemovable":false,"IsFramework":false,"SignatureKind":"Store"}"#;
        let parsed = parse_appx_packages_json(single);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].name, "Clipchamp.Clipchamp");
        assert!(parse_appx_packages_json("").is_empty());
    }

    #[test]
    fn optional_feature_snapshot_and_rp_seq_roundtrip() {
        let dir = test_temp_dir("opt_feature");
        let tweaks = load_embedded_tweaks().unwrap();
        let backend = MockDebloatBackend::with_env(SystemEnvironment {
            os_build: 26200,
            ..Default::default()
        });
        backend
            .features
            .lock()
            .unwrap()
            .insert("recall".into(), true);

        let mut staged = BTreeMap::new();
        staged.insert("ai-remove-recall-optional-feature".into(), true);
        let plan = build_execution_plan(
            "Recall Disable",
            &tweaks,
            &staged,
            &[],
            &BTreeSet::new(),
            false,
            &backend,
        );
        assert!(plan.requires_advanced_confirm);
        assert!(plan.reboot_recommended);

        let report = execute_plan_with_backend(&plan, &dir, &backend).unwrap();
        assert_eq!(report.succeeded, 1);
        assert!(report.verification_mismatches.is_empty());
        assert_eq!(
            backend.read_optional_feature_enabled("Recall").unwrap(),
            Some(false)
        );

        let sid = report.snapshot_id.unwrap();
        assert_eq!(
            parse_restore_point_sequence("Created Windows System Restore Point #42."),
            Some(42)
        );
        assert_eq!(parse_restore_point_sequence("Skipped restore point"), None);
        update_snapshot_restore_point_seq(&dir, &sid, 42).unwrap();

        let snap = load_snapshot(&dir, &sid).unwrap();
        assert_eq!(snap.restore_point_seq, Some(42));
        assert_eq!(snap.optional_feature_entries.len(), 1);
        let rb = rollback_snapshot_with_backend(&snap, &backend);
        assert!(rb.failed.is_empty());
        assert_eq!(
            backend.read_optional_feature_enabled("Recall").unwrap(),
            Some(true)
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
