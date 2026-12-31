use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A single CLI command (plus optional step-2 follow-up on success) queued inside a UAC-elevated batch runner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElevatedCommandSpec {
    pub display_cmd: String,
    pub program: String,
    pub args: Vec<String>,
    /// Optional fallback argument list used automatically if `1603` indicates machine scope (`ALLUSERS=1`) is needed.
    pub machine_fallback_args: Option<Vec<String>>,
    /// Optional second command step (e.g. `winget install` after `winget uninstall` for Clean Upgrade), executed only if step 1 succeeds (`exit 0`).
    pub follow_up_args: Option<Vec<String>>,
    pub note: Option<String>,
    /// Remove newly created `.lnk`/`.url` shortcuts from User/Public/OneDrive Desktop after step succeeds.
    #[serde(default)]
    pub skip_desktop_shortcut: bool,
    /// Remove newly created `.lnk`/`.url` shortcuts from User/ProgramData Start Menu after step succeeds.
    #[serde(default)]
    pub skip_start_menu_shortcuts: bool,
}

/// Elevated startup-item mutation type executed by `altair-elevator.exe`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ElevatedStartupOp {
    SetEnabled,
    Delete,
}

/// Typed startup action executed natively under UAC inside `altair-elevator.exe` (zero shell strings).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElevatedStartupSpec {
    pub location: crate::StartupLocation,
    pub name: String,
    pub command: String,
    pub location_detail: String,
    pub op: ElevatedStartupOp,
    pub enabled: bool,
}

/// Typed elevated leftover cleanup action executed natively inside `altair-elevator.exe`
/// (zero shell strings; re-validated against immutable denylist inside the elevator).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ElevatedCleanupOp {
    RemovePath {
        path: PathBuf,
    },
    DeleteRegistryKey {
        key_path: String,
    },
    DeleteRegistryValue {
        key_path: String,
        value_name: String,
    },
}

/// Typed elevated debloat mutation executed natively inside `altair-elevator.exe`
/// (zero shell strings; re-validated against immutable denylists inside the elevator).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ElevatedDebloatOp {
    SetRegistryValue {
        hive: altair_core::RegHive,
        path: String,
        name: String,
        value: altair_core::RegValue,
    },
    DeleteRegistryValue {
        hive: altair_core::RegHive,
        path: String,
        name: String,
    },
    SetServiceStart {
        name: String,
        mode: altair_core::ServiceStartMode,
    },
    SetScheduledTaskEnabled {
        task_path: String,
        enabled: bool,
    },
    SetOptionalFeatureEnabled {
        feature_name: String,
        enabled: bool,
    },
    RemoveAppxPackage {
        full_name: String,
        family_name: String,
        all_users: bool,
    },
}

/// Typed elevated cleaner operation executed natively inside `altair-elevator.exe`
/// (zero shell strings; re-validated against immutable allowlists inside the elevator).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ElevatedCleanerOp {
    RemovePath {
        category_id: String,
        path: PathBuf,
    },
    CleanWindowsUpdate {
        download_dir: PathBuf,
        #[serde(default)]
        delivery_opt_dirs: Vec<PathBuf>,
    },
}

/// Serialized job manifest passed to the in-house `altair-elevator.exe` helper binary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElevatedJobManifest {
    pub version: u32,
    pub log_path: PathBuf,
    #[serde(default)]
    pub specs: Vec<ElevatedCommandSpec>,
    #[serde(default)]
    pub startup_ops: Vec<ElevatedStartupSpec>,
    #[serde(default)]
    pub restore_point: Option<crate::uninstaller::RestorePointRequest>,
    #[serde(default)]
    pub restore_point_ops: Vec<crate::uninstaller::RestorePointBatchOp>,
    #[serde(default)]
    pub cleanup_ops: Vec<ElevatedCleanupOp>,
    #[serde(default)]
    pub debloat_ops: Vec<ElevatedDebloatOp>,
    #[serde(default)]
    pub cleaner_ops: Vec<ElevatedCleanerOp>,
    #[serde(default)]
    pub cleaner_age_filter_hours: u64,
    #[serde(default)]
    pub cleaner_use_recycle_bin: bool,
}
