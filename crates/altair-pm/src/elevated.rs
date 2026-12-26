use crate::process::CREATE_NO_WINDOW;
use crate::provider::{ProgressEvent, ProviderError};
use crate::winget::{
    classify_winget_status, extract_installer_log_path, extract_mb_ratio, extract_percentage,
    format_winget_error_message, is_spinner_noise, is_winget_failure_line, read_msi_failure_detail,
};
use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;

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
}

/// Validates that `program` refers to an allowlisted, absolute `.exe` path for `winget.exe`
/// or `choco.exe` inside a trusted Windows system/package directory (never `scoop`, never
/// arbitrary `pwsh`/`powershell`, never unqualified bare names vulnerable to `PATH` hijack).
pub fn validate_elevated_program(program: &str) -> Result<()> {
    let trimmed = program.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|c| c.is_control() || matches!(c, '&' | '|' | ';' | '<' | '>' | '`'))
    {
        anyhow::bail!("Invalid elevated program path");
    }
    if crate::uninstaller::safety::protected_paths::contains_parent_traversal(trimmed) {
        anyhow::bail!("Elevated program path must not contain '..'");
    }
    let path = Path::new(trimmed);
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "exe" {
        anyhow::bail!("Elevated program must have a .exe extension: '{trimmed}'");
    }
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let norm = crate::uninstaller::safety::protected_paths::normalize_path_str(trimmed);
    let is_abs_win = norm.len() >= 3
        && norm.as_bytes()[0].is_ascii_alphabetic()
        && norm.as_bytes()[1] == b':'
        && norm.as_bytes()[2] == b'\\';
    if !is_abs_win {
        anyhow::bail!("Elevated program must be an absolute path: '{trimmed}'");
    }
    if norm.split('\\').any(|seg| seg == "..") {
        anyhow::bail!("Elevated program path cannot contain traversal segments: '{trimmed}'");
    }
    let parent_name = norm
        .rsplit_once('\\')
        .and_then(|(parent, _)| parent.rsplit_once('\\').map(|(_, name)| name))
        .unwrap_or_default();
    let allowed = match stem.as_str() {
        "choco" => {
            norm.ends_with(r"\choco.exe")
                && (norm.contains(r"\programdata\chocolatey\")
                    || norm.contains(r"\program files\chocolatey\"))
        }
        "winget" => {
            norm.ends_with(r"\winget.exe")
                && (norm.ends_with(r"\microsoft\windowsapps\winget.exe")
                    || (norm
                        .contains(r"\program files\windowsapps\microsoft.desktopappinstaller_")
                        && parent_name.starts_with("microsoft.desktopappinstaller_"))
                    || (norm.contains(r"\microsoft\windowsapps\microsoft.desktopappinstaller_")
                        && parent_name.starts_with("microsoft.desktopappinstaller_")))
        }
        _ => false,
    };
    if allowed {
        Ok(())
    } else {
        anyhow::bail!("Program '{trimmed}' is not permitted for elevated execution")
    }
}

fn validate_elevated_args(program: &str, args: &[String]) -> Result<()> {
    let stem = Path::new(program.trim())
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let Some(first) = args.first().map(|s| s.to_ascii_lowercase()) else {
        anyhow::bail!("Elevated command requires a subcommand");
    };
    let ok = match stem.as_str() {
        "winget" => matches!(
            first.as_str(),
            "install" | "upgrade" | "uninstall" | "source"
        ),
        "choco" => matches!(first.as_str(), "install" | "upgrade" | "uninstall"),
        _ => false,
    };
    if !ok {
        anyhow::bail!("Subcommand '{first}' is not permitted for elevated '{stem}'");
    }
    if args.iter().any(|a| a.contains('\0')) {
        anyhow::bail!("Elevated command argument contains NUL byte");
    }
    Ok(())
}

fn is_symlink_or_reparse(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if (meta.file_attributes() & 0x0400) != 0 {
            return true;
        }
    }
    false
}

/// Prefix used on all child stdout/stderr lines written to `output.log` so child output
/// can never spoof `@@ALTAIR_*` control markers.
pub(crate) const ELEVATED_DATA_PREFIX: &str = "| ";

fn stream_elevated_pipe<R: std::io::Read>(
    reader: R,
    log: std::sync::Arc<std::sync::Mutex<std::fs::File>>,
    msi_log_out: std::sync::Arc<std::sync::Mutex<Option<String>>>,
) {
    use std::io::{BufReader, Read, Write};
    let mut buf = BufReader::new(reader);
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        let mut byte = [0u8; 1];
        let mut hit_eof = false;
        loop {
            match buf.read(&mut byte) {
                Ok(0) => {
                    hit_eof = true;
                    break;
                }
                Ok(_) => {
                    if byte[0] == b'\n' || byte[0] == b'\r' {
                        break;
                    }
                    bytes.push(byte[0]);
                    if bytes.len() >= 16 * 1024 {
                        break;
                    }
                }
                Err(_) => {
                    hit_eof = true;
                    break;
                }
            }
        }
        if !bytes.is_empty() {
            let text = String::from_utf8_lossy(&bytes);
            let clean = text.trim();
            if !clean.is_empty() {
                if let Some(p) = extract_installer_log_path(clean)
                    && let Ok(mut m) = msi_log_out.lock()
                {
                    *m = Some(p.to_string());
                }
                if let Ok(mut guard) = log.lock() {
                    let _ = writeln!(guard, "{ELEVATED_DATA_PREFIX}{clean}");
                    let _ = guard.flush();
                }
            }
        }
        if hit_eof {
            break;
        }
    }
}

/// Executes an [`ElevatedJobManifest`] directly inside `altair-elevator.exe` with zero shell interpolation.
pub fn execute_elevated_manifest(manifest_path: &Path) -> i32 {
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::sync::{Arc, Mutex};

    if is_symlink_or_reparse(manifest_path) {
        return 2;
    }
    let Some(manifest_dir) = manifest_path.parent() else {
        return 2;
    };
    if is_symlink_or_reparse(manifest_dir) {
        return 2;
    }
    let raw = match std::fs::read_to_string(manifest_path) {
        Ok(s) => s,
        Err(_) => return 2,
    };
    let manifest: ElevatedJobManifest = match serde_json::from_str::<ElevatedJobManifest>(&raw) {
        Ok(m) if m.version == 1 => m,
        _ => return 2,
    };
    // Ensure log_path resides directly inside the manifest directory and is not a symlink/reparse point.
    if manifest.log_path.parent() != Some(manifest_dir) || is_symlink_or_reparse(&manifest.log_path)
    {
        return 3;
    }
    let log_file = match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&manifest.log_path)
    {
        Ok(f) => Arc::new(Mutex::new(f)),
        Err(_) => return 3,
    };

    let write_log = |log: &Arc<Mutex<std::fs::File>>, line: &str| {
        if let Ok(mut guard) = log.lock() {
            let _ = writeln!(guard, "{line}");
            let _ = guard.flush();
        }
    };
    let mut any_failed = false;

    let run_one = |program: &str, args: &[String]| -> (i32, Option<String>) {
        if let Err(err) = validate_elevated_args(program, args) {
            write_log(
                &log_file,
                &format!("{ELEVATED_DATA_PREFIX}[admin] Rejected args: {err}"),
            );
            return (1, None);
        }
        let spawn_program = |prog: &str| -> std::io::Result<std::process::Child> {
            let mut cmd = Command::new(prog);
            cmd.args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            cmd.spawn()
        };
        let mut child = match spawn_program(program) {
            Ok(c) => c,
            Err(err) => {
                let is_winget = Path::new(program.trim())
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.eq_ignore_ascii_case("winget"));
                let retry_prog = is_winget
                    .then(crate::tool_paths::resolve_elevated_winget_program)
                    .flatten()
                    .map(|p| p.to_string_lossy().into_owned())
                    .filter(|cand| {
                        !cand.eq_ignore_ascii_case(program)
                            && validate_elevated_program(cand).is_ok()
                    });
                if let Some(alt) = retry_prog {
                    write_log(
                        &log_file,
                        &format!(
                            "{ELEVATED_DATA_PREFIX}[admin] Retrying with elevated WinGet binary: {alt}"
                        ),
                    );
                    match spawn_program(&alt) {
                        Ok(c) => c,
                        Err(err2) => {
                            write_log(
                                &log_file,
                                &format!("{ELEVATED_DATA_PREFIX}Failed to start {alt}: {err2}"),
                            );
                            return (1, None);
                        }
                    }
                } else {
                    write_log(
                        &log_file,
                        &format!("{ELEVATED_DATA_PREFIX}Failed to start {program}: {err}"),
                    );
                    return (1, None);
                }
            }
        };
        let msi_log = Arc::new(Mutex::new(None));
        let (out_done_tx, out_done_rx) = std::sync::mpsc::channel();
        let (err_done_tx, err_done_rx) = std::sync::mpsc::channel();
        if let Some(out) = child.stdout.take() {
            let log_c = Arc::clone(&log_file);
            let msi_c = Arc::clone(&msi_log);
            std::thread::spawn(move || {
                stream_elevated_pipe(out, log_c, msi_c);
                let _ = out_done_tx.send(());
            });
        } else {
            let _ = out_done_tx.send(());
        }
        if let Some(err_p) = child.stderr.take() {
            let log_c = Arc::clone(&log_file);
            let msi_c = Arc::clone(&msi_log);
            std::thread::spawn(move || {
                stream_elevated_pipe(err_p, log_c, msi_c);
                let _ = err_done_tx.send(());
            });
        } else {
            let _ = err_done_tx.send(());
        }
        let status = child.wait();
        let _ = out_done_rx.recv_timeout(std::time::Duration::from_millis(600));
        let _ = err_done_rx.recv_timeout(std::time::Duration::from_millis(400));
        let code = status.ok().and_then(|s| s.code()).unwrap_or(1);
        let captured_msi = msi_log.lock().ok().and_then(|g| g.clone());
        (code, captured_msi)
    };

    if let Some(rp_req) = &manifest.restore_point {
        let outcome = crate::uninstaller::create_restore_point(rp_req);
        let status = if outcome.created { 0 } else { 1 };
        let clean_msg = outcome.message.replace(['\r', '\n'], " ");
        write_log(
            &log_file,
            &format!("@@ALTAIR_RESTORE_POINT:{status}:{clean_msg}"),
        );
    }

    for (idx, spec) in manifest.specs.iter().enumerate() {
        write_log(&log_file, &format!("@@ALTAIR_START:{idx}"));
        if let Some(note) = &spec.note {
            write_log(&log_file, &format!("{ELEVATED_DATA_PREFIX}{note}"));
        }
        write_log(
            &log_file,
            &format!("{ELEVATED_DATA_PREFIX}> {}", spec.display_cmd),
        );

        if let Err(err) = validate_elevated_program(&spec.program) {
            write_log(
                &log_file,
                &format!("{ELEVATED_DATA_PREFIX}[admin] Rejected command: {err}"),
            );
            write_log(&log_file, &format!("@@ALTAIR_DONE:{idx}:1"));
            any_failed = true;
            continue;
        }

        let shortcut_snap = (spec.skip_desktop_shortcut || spec.skip_start_menu_shortcuts)
            .then(crate::shortcuts_guard::capture_shortcut_snapshot);

        let (mut code, msi_log) = run_one(&spec.program, &spec.args);
        if code != 0
            && let Some(fb_args) = &spec.machine_fallback_args
        {
            let msi_machine_needed = msi_log
                .as_deref()
                .and_then(read_msi_failure_detail)
                .is_some_and(|d| {
                    let low = d.to_ascii_lowercase();
                    low.contains("already installed for everyone") || low.contains("allusers=1")
                });
            let scope_fallback_needed = matches!(code as u32, 0x8A15_0010 | 0x8A15_0014);
            if msi_machine_needed || scope_fallback_needed {
                write_log(
                    &log_file,
                    &format!(
                        "{ELEVATED_DATA_PREFIX}[admin] Retrying with fallback WinGet scope/arguments..."
                    ),
                );
                (code, _) = run_one(&spec.program, fb_args);
            }
        }
        if code == 0
            && let Some(follow_args) = &spec.follow_up_args
        {
            write_log(
                &log_file,
                &format!(
                    "{ELEVATED_DATA_PREFIX}> {} {}",
                    spec.program,
                    follow_args.join(" ")
                ),
            );
            (code, _) = run_one(&spec.program, follow_args);
        }
        if code == 0
            && let Some(snap) = &shortcut_snap
        {
            std::thread::sleep(std::time::Duration::from_millis(150));
            let removed = crate::shortcuts_guard::prune_new_shortcuts(
                snap,
                spec.skip_desktop_shortcut,
                spec.skip_start_menu_shortcuts,
            );
            for path in removed {
                write_log(
                    &log_file,
                    &format!(
                        "{ELEVATED_DATA_PREFIX}[shortcut-guard] Suppressed shortcut: {}",
                        path.display()
                    ),
                );
            }
        }
        if code != 0 {
            any_failed = true;
        }
        write_log(&log_file, &format!("@@ALTAIR_DONE:{idx}:{code}"));
    }

    for (idx, sop) in manifest.startup_ops.iter().enumerate() {
        let is_protected = sop.location == crate::StartupLocation::SystemTask
            || sop
                .location_detail
                .to_ascii_lowercase()
                .starts_with(r"\microsoft\windows\");
        if is_protected {
            write_log(
                &log_file,
                &format!(
                    "@@ALTAIR_STARTUP_DONE:{idx}:1:Refusing to modify protected Windows startup entry."
                ),
            );
            any_failed = true;
            continue;
        }
        let entry = crate::StartupAppEntry {
            id: format!("{}::{}", sop.location.display_label(), sop.name),
            name: sop.name.clone(),
            command: sop.command.clone(),
            target_path: None,
            target_exists: true,
            publisher: None,
            description: None,
            location: sop.location,
            location_detail: sop.location_detail.clone(),
            enabled: sop.enabled,
            is_hidden: false,
            is_protected: false,
        };
        let res = match sop.op {
            ElevatedStartupOp::SetEnabled => crate::set_startup_app_enabled(&entry, sop.enabled),
            ElevatedStartupOp::Delete => crate::delete_startup_app_entry(&entry),
        };
        match res {
            Ok(()) => write_log(&log_file, &format!("@@ALTAIR_STARTUP_DONE:{idx}:0:")),
            Err(err) => {
                any_failed = true;
                let single_line = err.to_string().replace(['\r', '\n'], " ");
                write_log(
                    &log_file,
                    &format!("@@ALTAIR_STARTUP_DONE:{idx}:1:{single_line}"),
                );
            }
        }
    }

    for (idx, op) in manifest.cleanup_ops.iter().enumerate() {
        let res = execute_elevated_cleanup_op(op);
        match res {
            Ok(()) => write_log(&log_file, &format!("@@ALTAIR_CLEANUP_DONE:{idx}:0:")),
            Err(err) => {
                any_failed = true;
                let single_line = err.to_string().replace(['\r', '\n'], " ");
                write_log(
                    &log_file,
                    &format!("@@ALTAIR_CLEANUP_DONE:{idx}:1:{single_line}"),
                );
            }
        }
    }

    for (idx, rp_op) in manifest.restore_point_ops.iter().enumerate() {
        match rp_op {
            crate::uninstaller::RestorePointBatchOp::List => {
                let status = crate::uninstaller::list_restore_points();
                let json = serde_json::to_string(&status).unwrap_or_else(|_| "{}".to_string());
                write_log(&log_file, &format!("@@ALTAIR_RP_LIST:{idx}:{json}"));
            }
            crate::uninstaller::RestorePointBatchOp::Create { description } => {
                let outcome = crate::uninstaller::create_restore_point(
                    &crate::uninstaller::RestorePointRequest {
                        description: description.clone(),
                    },
                );
                if !outcome.created {
                    any_failed = true;
                }
                let json = serde_json::to_string(&outcome).unwrap_or_else(|_| "{}".to_string());
                write_log(&log_file, &format!("@@ALTAIR_RP_CREATE:{idx}:{json}"));
            }
            crate::uninstaller::RestorePointBatchOp::Delete { sequence_number } => {
                match crate::uninstaller::delete_restore_point(*sequence_number) {
                    Ok(()) => write_log(&log_file, &format!("@@ALTAIR_RP_DELETE:{idx}:0:")),
                    Err(err) => {
                        any_failed = true;
                        let single_line = err.to_string().replace(['\r', '\n'], " ");
                        write_log(
                            &log_file,
                            &format!("@@ALTAIR_RP_DELETE:{idx}:1:{single_line}"),
                        );
                    }
                }
            }
        }
    }

    for (idx, dop) in manifest.debloat_ops.iter().enumerate() {
        match execute_elevated_debloat_op(dop) {
            Ok(()) => write_log(&log_file, &format!("@@ALTAIR_DEBLOAT_DONE:{idx}:0:")),
            Err(err) => {
                any_failed = true;
                let single_line = err.to_string().replace(['\r', '\n'], " ");
                write_log(
                    &log_file,
                    &format!("@@ALTAIR_DEBLOAT_DONE:{idx}:1:{single_line}"),
                );
            }
        }
    }
    if any_failed { 1 } else { 0 }
}

fn execute_elevated_debloat_op(op: &ElevatedDebloatOp) -> Result<()> {
    match op {
        ElevatedDebloatOp::SetRegistryValue {
            hive,
            path,
            name,
            value,
        } => {
            if crate::debloat::is_protected_registry_target(*hive, path, name) {
                anyhow::bail!(
                    "Refusing protected or non-allowlisted registry target: {}\\{path} ({name})",
                    hive.display_prefix()
                );
            }
            #[cfg(windows)]
            {
                crate::debloat::backend::write_registry_native(*hive, path, name, value)
            }
            #[cfg(not(windows))]
            {
                let _ = value;
                anyhow::bail!("Registry writes are Windows-only")
            }
        }
        ElevatedDebloatOp::DeleteRegistryValue { hive, path, name } => {
            if crate::debloat::is_protected_registry_target(*hive, path, name) {
                anyhow::bail!(
                    "Refusing protected or non-allowlisted registry target: {}\\{path} ({name})",
                    hive.display_prefix()
                );
            }
            #[cfg(windows)]
            {
                crate::debloat::backend::delete_registry_value_native(*hive, path, name)
            }
            #[cfg(not(windows))]
            {
                anyhow::bail!("Registry deletion is Windows-only")
            }
        }
        ElevatedDebloatOp::SetServiceStart { name, mode } => {
            crate::debloat::validate_service_name(name)?;
            #[cfg(windows)]
            {
                crate::debloat::backend::set_service_start_native(name, *mode)
            }
            #[cfg(not(windows))]
            {
                let _ = mode;
                anyhow::bail!("Service updates are Windows-only")
            }
        }
        ElevatedDebloatOp::SetScheduledTaskEnabled { task_path, enabled } => {
            crate::debloat::validate_scheduled_task_path(task_path)?;
            #[cfg(windows)]
            {
                crate::debloat::backend::set_scheduled_task_enabled_native(task_path, *enabled)
            }
            #[cfg(not(windows))]
            {
                let _ = enabled;
                anyhow::bail!("Scheduled task updates are Windows-only")
            }
        }
        ElevatedDebloatOp::SetOptionalFeatureEnabled {
            feature_name,
            enabled,
        } => {
            crate::debloat::validate_optional_feature_name(feature_name)?;
            #[cfg(windows)]
            {
                crate::debloat::backend::set_optional_feature_enabled_native(feature_name, *enabled)
            }
            #[cfg(not(windows))]
            {
                let _ = enabled;
                anyhow::bail!("Optional feature updates are Windows-only")
            }
        }
        ElevatedDebloatOp::RemoveAppxPackage {
            full_name,
            family_name,
            all_users,
        } => {
            crate::debloat::validate_appx_package_name(full_name)?;
            if !family_name.is_empty() {
                crate::debloat::validate_appx_package_name(family_name)?;
            }
            #[cfg(windows)]
            {
                crate::debloat::backend::remove_appx_native(full_name, family_name, *all_users)
            }
            #[cfg(not(windows))]
            {
                let _ = all_users;
                anyhow::bail!("AppX removal is Windows-only")
            }
        }
    }
}

/// Creates a brand-new, exclusively owned temporary directory for an elevated job using
/// PID + timestamp nanos + monotonic atomic counter so pre-created dirs in `%TEMP%` are rejected.
fn create_elevated_job_dir(prefix: &str) -> Result<PathBuf> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let pid = std::process::id();
    let root = std::env::temp_dir();
    for _ in 0..8 {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = root.join(format!("{prefix}-{pid}-{nanos}-{seq}"));
        match std::fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err.into()),
        }
    }
    anyhow::bail!("Could not create unique temporary directory for elevated job")
}

/// Runs a batch of typed [`ElevatedDebloatOp`] items (plus optional pre-flight System Restore Point)
/// under a single UAC prompt via `altair-elevator.exe`.
pub async fn run_elevated_debloat_ops(
    ops: Vec<ElevatedDebloatOp>,
    restore_point: Option<crate::uninstaller::RestorePointRequest>,
) -> (Option<String>, Vec<(usize, Result<()>)>) {
    if ops.is_empty() && restore_point.is_none() {
        return (None, Vec::new());
    }
    let Some(elevator) = find_elevator_executable() else {
        let msg = missing_elevator_message();
        let errs = (0..ops.len()).map(|i| (i, Err(anyhow!("{msg}")))).collect();
        return (None, errs);
    };
    let temp_dir = match create_elevated_job_dir("altair_debloat") {
        Ok(d) => d,
        Err(err) => {
            let errs = (0..ops.len())
                .map(|i| (i, Err(anyhow!("Could not prepare temp dir: {err}"))))
                .collect();
            return (None, errs);
        }
    };
    let log_path = temp_dir.join("debloat.log");
    let manifest_path = temp_dir.join("debloat_manifest.json");
    let manifest = ElevatedJobManifest {
        version: 1,
        log_path: log_path.clone(),
        specs: Vec::new(),
        startup_ops: Vec::new(),
        restore_point,
        restore_point_ops: Vec::new(),
        cleanup_ops: Vec::new(),
        debloat_ops: ops.clone(),
    };
    if let Err(err) = serde_json::to_string_pretty(&manifest)
        .map_err(anyhow::Error::from)
        .and_then(|s| {
            use std::io::Write as _;
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&manifest_path)?;
            f.write_all(s.as_bytes())?;
            Ok(())
        })
    {
        let _ = std::fs::remove_dir_all(&temp_dir);
        let errs = (0..ops.len())
            .map(|i| (i, Err(anyhow!("Failed to write job manifest: {err}"))))
            .collect();
        return (None, errs);
    }

    let args = vec![
        "--job".to_string(),
        manifest_path.to_string_lossy().into_owned(),
    ];
    let uac_res = run_elevated_executable(&elevator, &args, false).await;
    let log_text = std::fs::read_to_string(&log_path).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&temp_dir);

    if let Err(err) = uac_res {
        let errs = (0..ops.len()).map(|i| (i, Err(anyhow!("{err}")))).collect();
        return (None, errs);
    }

    let mut rp_msg = None;
    let mut results = Vec::new();
    for line in log_text.lines() {
        if let Some(rest) = line.strip_prefix("@@ALTAIR_RESTORE_POINT:")
            && let Some((_, msg)) = rest.split_once(':')
        {
            rp_msg = Some(msg.to_string());
        } else if let Some(rest) = line.strip_prefix("@@ALTAIR_DEBLOAT_DONE:") {
            let mut parts = rest.splitn(3, ':');
            if let (Some(idx_s), Some(code_s), Some(msg)) =
                (parts.next(), parts.next(), parts.next())
                && let (Ok(idx), Ok(code)) = (idx_s.parse::<usize>(), code_s.parse::<i32>())
            {
                if code == 0 {
                    results.push((idx, Ok(())));
                } else {
                    results.push((idx, Err(anyhow!("{msg}"))));
                }
            }
        }
    }
    (rp_msg, results)
}

/// Runs a single typed [`crate::uninstaller::RestorePointBatchOp`] under UAC via `altair-elevator.exe`,
/// returning the raw result marker payload string emitted by the elevator.
pub async fn run_elevated_restore_point_op(
    op: crate::uninstaller::RestorePointBatchOp,
) -> Result<String> {
    let Some(elevator) = find_elevator_executable() else {
        anyhow::bail!("{}", missing_elevator_message());
    };
    let temp_dir = create_elevated_job_dir("altair_rp")?;
    let log_path = temp_dir.join("rp.log");
    let manifest_path = temp_dir.join("rp_manifest.json");
    let manifest = ElevatedJobManifest {
        version: 1,
        log_path: log_path.clone(),
        specs: Vec::new(),
        startup_ops: Vec::new(),
        restore_point: None,
        restore_point_ops: vec![op],
        cleanup_ops: Vec::new(),
        debloat_ops: Vec::new(),
    };
    {
        use std::io::Write as _;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&manifest_path)?;
        f.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
    }

    let args = vec![
        "--job".to_string(),
        manifest_path.to_string_lossy().into_owned(),
    ];
    let _code = run_elevated_executable(&elevator, &args, false).await?;
    let log_text = std::fs::read_to_string(&log_path).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&temp_dir);

    for line in log_text.lines() {
        if let Some(rest) = line
            .strip_prefix("@@ALTAIR_RP_LIST:0:")
            .or_else(|| line.strip_prefix("@@ALTAIR_RP_CREATE:0:"))
        {
            return Ok(rest.to_string());
        }
        if let Some(rest) = line.strip_prefix("@@ALTAIR_RP_DELETE:0:") {
            if let Some((code_s, msg)) = rest.split_once(':')
                && code_s.trim() != "0"
            {
                let clean = msg.trim();
                anyhow::bail!(
                    "{}",
                    if clean.is_empty() {
                        "Elevated restore-point deletion failed."
                    } else {
                        clean
                    }
                );
            }
            return Ok(rest.to_string());
        }
    }
    anyhow::bail!("Elevated restore-point operation did not return a result marker.")
}

fn execute_elevated_cleanup_op(op: &ElevatedCleanupOp) -> Result<()> {
    match op {
        ElevatedCleanupOp::RemovePath { path } => {
            if crate::uninstaller::is_protected_path(path) {
                anyhow::bail!("Refusing protected path: {}", path.display());
            }
            let meta = std::fs::symlink_metadata(path)?;
            if meta.file_type().is_symlink() {
                anyhow::bail!("Refusing symlink: {}", path.display());
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if (meta.file_attributes() & 0x0400) != 0 {
                    anyhow::bail!("Refusing reparse point/junction: {}", path.display());
                }
            }
            let canon = std::fs::canonicalize(path)?;
            if crate::uninstaller::is_protected_path(&canon) {
                anyhow::bail!("Refusing protected canonical path: {}", canon.display());
            }
            if meta.is_dir() {
                std::fs::remove_dir_all(&canon)?;
            } else {
                std::fs::remove_file(&canon)?;
            }
            Ok(())
        }
        ElevatedCleanupOp::DeleteRegistryKey { key_path } => {
            if crate::uninstaller::is_protected_registry_key(key_path) {
                anyhow::bail!("Refusing protected registry key: {key_path}");
            }
            delete_registry_key_elevated(key_path)
        }
        ElevatedCleanupOp::DeleteRegistryValue {
            key_path,
            value_name,
        } => {
            if crate::uninstaller::is_protected_registry_key(key_path) {
                anyhow::bail!("Refusing protected registry key: {key_path}");
            }
            delete_registry_value_elevated(key_path, value_name)
        }
    }
}

#[cfg(windows)]
fn split_reg_hive(full_path: &str) -> Result<(winreg::HKEY, &str)> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let trimmed = full_path.trim();
    if let Some(rest) = trimmed.strip_prefix(r"HKEY_LOCAL_MACHINE\") {
        Ok((HKEY_LOCAL_MACHINE, rest))
    } else if let Some(rest) = trimmed.strip_prefix(r"HKLM\") {
        Ok((HKEY_LOCAL_MACHINE, rest))
    } else if let Some(rest) = trimmed.strip_prefix(r"HKEY_CURRENT_USER\") {
        Ok((HKEY_CURRENT_USER, rest))
    } else if let Some(rest) = trimmed.strip_prefix(r"HKCU\") {
        Ok((HKEY_CURRENT_USER, rest))
    } else {
        anyhow::bail!("Unsupported registry hive in {full_path}")
    }
}

#[cfg(windows)]
fn delete_registry_key_elevated(full_key_path: &str) -> Result<()> {
    use winreg::RegKey;
    let (hive, rel) = split_reg_hive(full_key_path)?;
    RegKey::predef(hive).delete_subkey_all(rel)?;
    Ok(())
}

#[cfg(not(windows))]
fn delete_registry_key_elevated(_full_key_path: &str) -> Result<()> {
    anyhow::bail!("Registry deletion is Windows-only")
}

#[cfg(windows)]
fn delete_registry_value_elevated(full_key_path: &str, value_name: &str) -> Result<()> {
    use winreg::RegKey;
    use winreg::enums::KEY_SET_VALUE;
    let (hive, rel) = split_reg_hive(full_key_path)?;
    let key = RegKey::predef(hive).open_subkey_with_flags(rel, KEY_SET_VALUE)?;
    key.delete_value(value_name)?;
    Ok(())
}

#[cfg(not(windows))]
fn delete_registry_value_elevated(_full_key_path: &str, _value_name: &str) -> Result<()> {
    anyhow::bail!("Registry deletion is Windows-only")
}

/// Real-time execution events streamed back per task index from `run_elevated_batch`.
#[derive(Debug)]
pub enum ElevatedBatchEvent {
    Started(usize),
    Output(usize, ProgressEvent),
    Finished { index: usize, result: Result<()> },
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ElevatedMarker {
    Start(usize),
    Done(usize, i32),
}

#[cfg(test)]
pub(crate) fn escape_ps_single(raw: &str) -> String {
    raw.replace('\'', "''")
        .replace('\u{2018}', "\u{2018}\u{2018}")
        .replace('\u{2019}', "\u{2019}\u{2019}")
        .replace('\u{201A}', "\u{201A}\u{201A}")
        .replace('\u{201B}', "\u{201B}\u{201B}")
}

pub(crate) fn parse_elevated_marker(line: &str) -> Option<ElevatedMarker> {
    let clean = line.trim();
    if let Some(rest) = clean.strip_prefix("@@ALTAIR_START:") {
        let idx = rest.trim().parse::<usize>().ok()?;
        return Some(ElevatedMarker::Start(idx));
    }
    if let Some(rest) = clean.strip_prefix("@@ALTAIR_DONE:") {
        let (idx_raw, code_raw) = rest.split_once(':')?;
        let idx = idx_raw.trim().parse::<usize>().ok()?;
        let code = code_raw.trim().parse::<i32>().ok()?;
        return Some(ElevatedMarker::Done(idx, code));
    }
    None
}

/// Builds the PowerShell runner script executed under elevated UAC privileges.
#[cfg(test)]
pub(crate) fn build_elevated_script(specs: &[ElevatedCommandSpec], log_path: &Path) -> String {
    let mut out = String::new();
    let log_esc = escape_ps_single(&log_path.to_string_lossy());
    out.push_str("$ErrorActionPreference = 'Continue'\n");
    out.push_str(&format!(
        "$__log = [System.IO.StreamWriter]::new('{log_esc}', $true, [System.Text.UTF8Encoding]::new($false))\n"
    ));
    out.push_str("$__log.AutoFlush = $true\n");
    out.push_str("try {\n");

    for (idx, spec) in specs.iter().enumerate() {
        out.push_str(&format!("  $__log.WriteLine('@@ALTAIR_START:{idx}')\n"));
        if let Some(note) = &spec.note {
            out.push_str(&format!(
                "  $__log.WriteLine('{}')\n",
                escape_ps_single(note)
            ));
        }
        out.push_str(&format!(
            "  $__log.WriteLine('> {}')\n",
            escape_ps_single(&spec.display_cmd)
        ));
        let prog_esc = escape_ps_single(&spec.program);
        let args_list = spec
            .args
            .iter()
            .map(|a| format!("'{}'", escape_ps_single(a)))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("  $__args = @({args_list})\n"));
        out.push_str("  $global:LASTEXITCODE = 0\n");
        out.push_str("  $__msiLog = $null\n");
        out.push_str(&format!(
            "  & '{prog_esc}' @__args *>&1 | ForEach-Object {{ $__s = $_.ToString(); $__log.WriteLine($__s); if ($__s -match '^Installer log is available at:\\s*(.+)$') {{ $__msiLog = $Matches[1].Trim() }} }}\n"
        ));
        out.push_str(
            "  $__code = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }\n",
        );
        if let Some(fb_args) = &spec.machine_fallback_args {
            let fb_list = fb_args
                .iter()
                .map(|a| format!("'{}'", escape_ps_single(a)))
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str("  if ($__code -ne 0) {\n");
            out.push_str("    $__retry = ($__code -eq -1978335216 -or $__code -eq -1978335212)\n");
            out.push_str("    if (-not $__retry -and $__msiLog -and (Test-Path $__msiLog)) {\n");
            out.push_str(
                "      $__logRaw = Get-Content -Path $__msiLog -Raw -ErrorAction SilentlyContinue\n",
            );
            out.push_str(
                "      if ($__logRaw -match 'already installed for everyone|ALLUSERS=1') { $__retry = $true }\n",
            );
            out.push_str("    }\n");
            out.push_str("    if ($__retry) {\n");
            out.push_str(
                "      $__log.WriteLine('[admin] Retrying with fallback WinGet scope/arguments...')\n",
            );
            out.push_str(&format!("      $__fbArgs = @({fb_list})\n"));
            out.push_str("      $global:LASTEXITCODE = 0\n");
            out.push_str(&format!(
                "      & '{prog_esc}' @__fbArgs *>&1 | ForEach-Object {{ $__s = $_.ToString(); $__log.WriteLine($__s); if ($__s -match '^Installer log is available at:\\s*(.+)$') {{ $__msiLog = $Matches[1].Trim() }} }}\n"
            ));
            out.push_str(
                "      $__code = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }\n",
            );
            out.push_str("    }\n");
            out.push_str("  }\n");
        }
        if let Some(follow_args) = &spec.follow_up_args {
            let follow_list = follow_args
                .iter()
                .map(|a| format!("'{}'", escape_ps_single(a)))
                .collect::<Vec<_>>()
                .join(", ");
            let follow_disp = format!("{} {}", spec.program, follow_args.join(" "));
            out.push_str("  if ($__code -eq 0) {\n");
            out.push_str(&format!(
                "    $__log.WriteLine('> {}')\n",
                escape_ps_single(&follow_disp)
            ));
            out.push_str(&format!("    $__followArgs = @({follow_list})\n"));
            out.push_str("    $global:LASTEXITCODE = 0\n");
            out.push_str(&format!(
                "    & '{prog_esc}' @__followArgs *>&1 | ForEach-Object {{ $__s = $_.ToString(); $__log.WriteLine($__s); if ($__s -match '^Installer log is available at:\\s*(.+)$') {{ $__msiLog = $Matches[1].Trim() }} }}\n"
            ));
            out.push_str(
                "    $__code = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }\n",
            );
            out.push_str("  }\n");
        }
        out.push_str(&format!(
            "  $__log.WriteLine(\"@@ALTAIR_DONE:{idx}:$__code\")\n"
        ));
    }

    out.push_str("} finally {\n");
    out.push_str("  $__log.Dispose()\n");
    out.push_str("}\n");
    out
}

/// Resolves the companion `altair-elevator.exe` binary located next to `current_exe()`.
pub fn find_elevator_executable() -> Option<PathBuf> {
    let curr = altair_core::strip_verbatim_prefix(&std::env::current_exe().ok()?);
    let candidate = curr.with_file_name("altair-elevator.exe");
    candidate.is_file().then_some(candidate)
}

/// Returns an actionable error message when `altair-elevator.exe` is absent next to `altair.exe`.
pub fn missing_elevator_message() -> String {
    let dir_hint = std::env::current_exe()
        .ok()
        .and_then(|p| {
            let clean = altair_core::strip_verbatim_prefix(&p);
            clean.parent().map(|d| d.display().to_string())
        })
        .map(|d| format!(" (expected in '{d}')"))
        .unwrap_or_default();
    format!(
        "altair-elevator.exe helper binary was not found alongside Altair{dir_hint}. If you use the portable ZIP, make sure all files were extracted (do not launch altair.exe directly from inside the ZIP) and check that antivirus/Windows Defender did not quarantine altair-elevator.exe."
    )
}

/// Formats Win32 `ShellExecuteExW("runas", ...)` failures into clear user guidance.
pub fn format_shell_execute_error(raw_err: &str, hresult_code: Option<i32>) -> String {
    let code = hresult_code.map(|c| c as u32).unwrap_or(0);
    let win32 = if (code & 0xFFFF_0000) == 0x8007_0000 {
        code & 0xFFFF
    } else {
        code
    };
    let lower = raw_err.to_ascii_lowercase();
    if win32 == 1223 || lower.contains("canceled by the user") || lower.contains("cancelled") {
        "Administrator elevation (UAC) was cancelled by the user.".to_string()
    } else if win32 == 225 || win32 == 4551 || win32 == 1260 {
        format!(
            "Windows Defender / Smart App Control / policy blocked altair-elevator.exe (error {win32}). If you extracted the portable ZIP in Explorer, open File Properties -> Unblock on the extracted executables or add the folder to your antivirus exclusions."
        )
    } else if win32 == 5 {
        "Access denied launching altair-elevator.exe. Windows SmartScreen or antivirus may be blocking the extracted helper binary — check File Properties -> Unblock and antivirus exclusions.".to_string()
    } else if win32 == 2 || win32 == 3 {
        missing_elevator_message()
    } else {
        format!("Administrator elevation (UAC) was cancelled or failed: {raw_err}")
    }
}

#[cfg(windows)]
struct OwnedWinHandle(isize);

#[cfg(windows)]
impl OwnedWinHandle {
    fn raw(&self) -> windows::Win32::Foundation::HANDLE {
        windows::Win32::Foundation::HANDLE(self.0 as *mut std::ffi::c_void)
    }

    fn try_wait_exit(&self) -> Option<bool> {
        use windows::Win32::Foundation::WAIT_OBJECT_0;
        use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};

        // SAFETY: Valid Win32 process handle owned exclusively by this wrapper.
        unsafe {
            if WaitForSingleObject(self.raw(), 0) == WAIT_OBJECT_0 {
                let mut code = 1u32;
                let _ = GetExitCodeProcess(self.raw(), &mut code);
                Some(code == 0)
            } else {
                None
            }
        }
    }
}

#[cfg(windows)]
impl Drop for OwnedWinHandle {
    fn drop(&mut self) {
        use windows::Win32::Foundation::CloseHandle;
        if self.0 != 0 && self.0 != -1 {
            // SAFETY: Valid Win32 handle owned exclusively by this wrapper.
            unsafe {
                let _ = CloseHandle(self.raw());
            }
        }
    }
}

#[cfg(windows)]
fn spawn_native_elevator_uac(elevator_exe: &Path, manifest_path: &Path) -> Result<OwnedWinHandle> {
    use windows::Win32::UI::Shell::{
        SEE_MASK_NO_CONSOLE, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use windows::core::{PCWSTR, w};

    // Win32 ShellExecuteExW does not reliably accept `\\?\` verbatim prefixes.
    let clean_exe = altair_core::strip_verbatim_prefix(elevator_exe);
    let clean_manifest = altair_core::strip_verbatim_prefix(manifest_path);
    let clean_work_dir = clean_manifest.parent().map(Path::to_path_buf);

    let exe_wide: Vec<u16> = clean_exe
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let params = format!(
        "--job {}",
        quote_win32_arg(&clean_manifest.to_string_lossy())
    );
    let params_wide: Vec<u16> = params.encode_utf16().chain(std::iter::once(0)).collect();
    let dir_wide: Option<Vec<u16>> = clean_work_dir.as_ref().map(|d| {
        d.as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect()
    });

    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NO_CONSOLE,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe_wide.as_ptr()),
        lpParameters: PCWSTR(params_wide.as_ptr()),
        lpDirectory: dir_wide
            .as_ref()
            .map_or(PCWSTR::null(), |w| PCWSTR(w.as_ptr())),
        nShow: SW_HIDE.0,
        ..Default::default()
    };

    // SAFETY: Valid null-terminated UTF-16 strings and properly initialized SHELLEXECUTEINFOW.
    unsafe {
        ShellExecuteExW(&mut sei).map_err(|e| {
            anyhow!(
                "{}",
                format_shell_execute_error(&e.to_string(), Some(e.code().0))
            )
        })?;
    }
    if sei.hProcess.is_invalid() {
        anyhow::bail!("Elevated runner did not return a process handle.");
    }
    Ok(OwnedWinHandle(sei.hProcess.0 as isize))
}

/// Executes `specs` sequentially under a single UAC elevation prompt without elevating the GUI process.
#[cfg(windows)]
pub async fn run_elevated_batch(
    specs: Vec<ElevatedCommandSpec>,
    _prefer_pwsh7: bool,
    tx: mpsc::UnboundedSender<ElevatedBatchEvent>,
) {
    use std::io::{BufRead, BufReader, Seek, SeekFrom, Write};

    if specs.is_empty() {
        return;
    }

    let Some(elevator_exe) = find_elevator_executable() else {
        let msg = missing_elevator_message();
        for index in 0..specs.len() {
            let _ = tx.send(ElevatedBatchEvent::Finished {
                index,
                result: Err(anyhow!("{msg}")),
            });
        }
        return;
    };

    let temp_dir = match create_elevated_job_dir("altair-elev") {
        Ok(d) => d,
        Err(err) => {
            for index in 0..specs.len() {
                let _ = tx.send(ElevatedBatchEvent::Finished {
                    index,
                    result: Err(anyhow!("Could not prepare admin runner directory: {err}")),
                });
            }
            return;
        }
    };

    let log_path = temp_dir.join("output.log");
    let _ = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&log_path);

    let manifest_path = temp_dir.join("job.json");
    let manifest = ElevatedJobManifest {
        version: 1,
        log_path: log_path.clone(),
        specs: specs.clone(),
        startup_ops: Vec::new(),
        restore_point: None,
        restore_point_ops: Vec::new(),
        cleanup_ops: Vec::new(),
        debloat_ops: Vec::new(),
    };
    let body = match serde_json::to_string_pretty(&manifest) {
        Ok(s) => s,
        Err(err) => {
            for index in 0..specs.len() {
                let _ = tx.send(ElevatedBatchEvent::Finished {
                    index,
                    result: Err(anyhow!("Could not serialize admin job manifest: {err}")),
                });
            }
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
    };
    if let Err(err) = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&manifest_path)
        .and_then(|mut f| f.write_all(body.as_bytes()))
    {
        for index in 0..specs.len() {
            let _ = tx.send(ElevatedBatchEvent::Finished {
                index,
                result: Err(anyhow!("Could not write admin job manifest: {err}")),
            });
        }
        let _ = std::fs::remove_dir_all(&temp_dir);
        return;
    }
    let handle = match tokio::task::spawn_blocking(move || {
        spawn_native_elevator_uac(&elevator_exe, &manifest_path)
    })
    .await
    {
        Ok(Ok(handle)) => handle,
        Ok(Err(err)) => {
            for index in 0..specs.len() {
                let _ = tx.send(ElevatedBatchEvent::Finished {
                    index,
                    result: Err(ProviderError::Cancelled(err.to_string()).into()),
                });
            }
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(err) => {
            for index in 0..specs.len() {
                let _ = tx.send(ElevatedBatchEvent::Finished {
                    index,
                    result: Err(anyhow!("Elevated runner task failed: {err}")),
                });
            }
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
    };

    let mut offset: u64 = 0;
    let mut active_idx: Option<usize> = None;
    let mut completed = vec![false; specs.len()];
    let mut hints: Vec<Option<String>> = vec![None; specs.len()];
    let mut msi_logs: Vec<Option<String>> = vec![None; specs.len()];

    let drain_log = |offset: &mut u64,
                     active_idx: &mut Option<usize>,
                     completed: &mut [bool],
                     hints: &mut [Option<String>],
                     msi_logs: &mut [Option<String>]| {
        let Ok(mut file) = std::fs::File::open(&log_path) else {
            return;
        };
        if file.seek(SeekFrom::Start(*offset)).is_err() {
            return;
        }
        let mut reader = BufReader::new(file);
        let mut raw_line = Vec::new();
        while let Ok(read) = reader.read_until(b'\n', &mut raw_line) {
            if read == 0 {
                break;
            }
            *offset += read as u64;
            let decoded = String::from_utf8_lossy(&raw_line);
            for segment in decoded.split('\r') {
                let raw_clean = segment.trim_end_matches('\n');
                if raw_clean.trim().is_empty() {
                    continue;
                }
                // Lines starting with ELEVATED_DATA_PREFIX are strictly child stdout/stderr data
                // and can never spoof @@ALTAIR_* control markers.
                let is_data_line = raw_clean.starts_with(ELEVATED_DATA_PREFIX);
                let clean = raw_clean
                    .strip_prefix(ELEVATED_DATA_PREFIX)
                    .unwrap_or(raw_clean)
                    .trim();
                if clean.is_empty() || is_spinner_noise(clean) {
                    continue;
                }
                if !is_data_line && let Some(marker) = parse_elevated_marker(clean) {
                    match marker {
                        ElevatedMarker::Start(idx) if idx < specs.len() => {
                            *active_idx = Some(idx);
                            let _ = tx.send(ElevatedBatchEvent::Started(idx));
                        }
                        ElevatedMarker::Done(idx, code) if idx < specs.len() && !completed[idx] => {
                            completed[idx] = true;
                            let result = if code == 0 {
                                let _ = tx.send(ElevatedBatchEvent::Output(
                                    idx,
                                    ProgressEvent::Progress {
                                        percent: 100.0,
                                        speed_mbps: None,
                                    },
                                ));
                                Ok(())
                            } else {
                                let detail =
                                    msi_logs[idx].as_deref().and_then(read_msi_failure_detail);
                                let err_msg = format_winget_error_message(
                                    code,
                                    hints[idx].as_deref(),
                                    detail.as_deref(),
                                );
                                Err(anyhow!(err_msg))
                            };
                            let _ = tx.send(ElevatedBatchEvent::Finished { index: idx, result });
                        }
                        _ => {}
                    }
                    continue;
                }
                if let Some(idx) = *active_idx {
                    if let Some(p) = extract_installer_log_path(clean) {
                        msi_logs[idx] = Some(p.to_string());
                    }
                    if is_winget_failure_line(clean) {
                        hints[idx] = Some(clean.to_string());
                    }
                    if let Some(status_lbl) = classify_winget_status(clean) {
                        let _ = tx.send(ElevatedBatchEvent::Output(
                            idx,
                            ProgressEvent::Status(status_lbl.to_string()),
                        ));
                    }
                    if let Some(pct) = extract_percentage(clean).or_else(|| extract_mb_ratio(clean))
                    {
                        let _ = tx.send(ElevatedBatchEvent::Output(
                            idx,
                            ProgressEvent::Progress {
                                percent: pct,
                                speed_mbps: None,
                            },
                        ));
                    }
                    let _ = tx.send(ElevatedBatchEvent::Output(
                        idx,
                        ProgressEvent::LogLine(clean.to_string()),
                    ));
                }
            }
            raw_line.clear();
        }
    };

    let exit_ok = loop {
        drain_log(
            &mut offset,
            &mut active_idx,
            &mut completed,
            &mut hints,
            &mut msi_logs,
        );
        if let Some(ok) = handle.try_wait_exit() {
            break ok;
        }
        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    };
    drain_log(
        &mut offset,
        &mut active_idx,
        &mut completed,
        &mut hints,
        &mut msi_logs,
    );

    for (idx, done) in completed.into_iter().enumerate() {
        if !done {
            let err = if exit_ok {
                anyhow!("Elevated runner exited before completing task.")
            } else {
                anyhow!("Elevated runner exited with an error before completing task.")
            };
            let _ = tx.send(ElevatedBatchEvent::Finished {
                index: idx,
                result: Err(err),
            });
        }
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
}

/// Executes native Machine-scope startup toggles/deletions under a single UAC prompt via `altair-elevator.exe`.
#[cfg(windows)]
pub async fn run_elevated_startup_ops(ops: Vec<ElevatedStartupSpec>) -> Vec<(usize, Result<()>)> {
    use std::io::Write as _;

    if ops.is_empty() {
        return Vec::new();
    }
    let Some(elevator_exe) = find_elevator_executable() else {
        let msg = missing_elevator_message();
        return (0..ops.len()).map(|i| (i, Err(anyhow!("{msg}")))).collect();
    };
    let temp_dir = match create_elevated_job_dir("altair-startup-elev") {
        Ok(d) => d,
        Err(err) => {
            return (0..ops.len())
                .map(|i| (i, Err(anyhow!("Could not prepare admin directory: {err}"))))
                .collect();
        }
    };
    let log_path = temp_dir.join("output.log");
    let manifest_path = temp_dir.join("job.json");
    let manifest = ElevatedJobManifest {
        version: 1,
        log_path: log_path.clone(),
        specs: Vec::new(),
        startup_ops: ops.clone(),
        restore_point: None,
        restore_point_ops: Vec::new(),
        cleanup_ops: Vec::new(),
        debloat_ops: Vec::new(),
    };
    let Ok(body) = serde_json::to_string_pretty(&manifest) else {
        let _ = std::fs::remove_dir_all(&temp_dir);
        return (0..ops.len())
            .map(|i| {
                (
                    i,
                    Err(anyhow!("Failed to serialize startup elevation manifest.")),
                )
            })
            .collect();
    };
    if let Err(err) = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&manifest_path)
        .and_then(|mut f| f.write_all(body.as_bytes()))
    {
        let _ = std::fs::remove_dir_all(&temp_dir);
        return (0..ops.len())
            .map(|i| {
                (
                    i,
                    Err(anyhow!("Failed to write startup elevation manifest: {err}")),
                )
            })
            .collect();
    }

    let handle = match tokio::task::spawn_blocking(move || {
        spawn_native_elevator_uac(&elevator_exe, &manifest_path)
    })
    .await
    {
        Ok(Ok(h)) => h,
        Ok(Err(err)) => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return (0..ops.len()).map(|i| (i, Err(anyhow!("{err}")))).collect();
        }
        Err(err) => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return (0..ops.len()).map(|i| (i, Err(anyhow!("{err}")))).collect();
        }
    };

    while handle.try_wait_exit().is_none() {
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    }

    let mut outcomes: Vec<Option<Result<()>>> = (0..ops.len()).map(|_| None).collect();
    if let Ok(raw_log) = std::fs::read_to_string(&log_path) {
        for line in raw_log.lines() {
            if let Some(rest) = line.trim().strip_prefix("@@ALTAIR_STARTUP_DONE:") {
                let mut parts = rest.splitn(3, ':');
                if let (Some(idx_s), Some(code_s), err_s) =
                    (parts.next(), parts.next(), parts.next().unwrap_or(""))
                    && let Ok(idx) = idx_s.parse::<usize>()
                    && idx < outcomes.len()
                {
                    if code_s == "0" {
                        outcomes[idx] = Some(Ok(()));
                    } else {
                        let msg = if err_s.trim().is_empty() {
                            "Elevated startup action failed.".to_string()
                        } else {
                            err_s.trim().to_string()
                        };
                        outcomes[idx] = Some(Err(anyhow!(msg)));
                    }
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&temp_dir);
    outcomes
        .into_iter()
        .enumerate()
        .map(|(i, opt)| {
            (
                i,
                opt.unwrap_or_else(|| Err(anyhow!("Elevated startup runner exited unexpectedly."))),
            )
        })
        .collect()
}

#[cfg(not(windows))]
pub async fn run_elevated_startup_ops(ops: Vec<ElevatedStartupSpec>) -> Vec<(usize, Result<()>)> {
    (0..ops.len())
        .map(|i| {
            (
                i,
                Err(anyhow!(
                    "Administrator elevation is only supported on Windows"
                )),
            )
        })
        .collect()
}

#[cfg(not(windows))]
pub async fn run_elevated_batch(
    specs: Vec<ElevatedCommandSpec>,
    _prefer_pwsh7: bool,
    tx: mpsc::UnboundedSender<ElevatedBatchEvent>,
) {
    for index in 0..specs.len() {
        let _ = tx.send(ElevatedBatchEvent::Finished {
            index,
            result: Err(anyhow!(
                "Administrator elevation is only supported on Windows"
            )),
        });
    }
}

/// Escapes a single argument according to Windows `CommandLineToArgvW` quoting rules.
pub fn quote_win32_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.chars().any(|c| c.is_whitespace() || c == '"') {
        return arg.to_string();
    }
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        if ch == '\\' {
            backslashes += 1;
        } else if ch == '"' {
            for _ in 0..(backslashes * 2 + 1) {
                out.push('\\');
            }
            out.push('"');
            backslashes = 0;
        } else {
            for _ in 0..backslashes {
                out.push('\\');
            }
            backslashes = 0;
            out.push(ch);
        }
    }
    for _ in 0..(backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
    out
}

/// Launches `program` with `args` under UAC Administrator elevation (`ShellExecuteExW` `"runas"`)
/// and waits for its exit code.
#[cfg(windows)]
pub async fn run_elevated_executable(
    program: &Path,
    args: &[String],
    show_ui: bool,
) -> Result<i32> {
    let prog = program.to_path_buf();
    let args_owned = args.to_vec();
    tokio::task::spawn_blocking(move || {
        use windows::Win32::System::Threading::{
            GetExitCodeProcess, INFINITE, WaitForSingleObject,
        };
        use windows::Win32::UI::Shell::{
            SEE_MASK_NO_CONSOLE, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
        };
        use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
        use windows::core::{PCWSTR, w};

        let clean_prog = altair_core::strip_verbatim_prefix(&prog);
        let exe_wide: Vec<u16> = clean_prog
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let params = args_owned
            .iter()
            .map(|a| quote_win32_arg(a))
            .collect::<Vec<_>>()
            .join(" ");
        let params_wide: Vec<u16> = params.encode_utf16().chain(std::iter::once(0)).collect();

        let mut sei = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NO_CONSOLE,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(exe_wide.as_ptr()),
            lpParameters: if params.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(params_wide.as_ptr())
            },
            nShow: if show_ui { SW_SHOWNORMAL.0 } else { SW_HIDE.0 },
            ..Default::default()
        };

        // SAFETY: Valid null-terminated UTF-16 strings and properly initialized SHELLEXECUTEINFOW.
        unsafe {
            ShellExecuteExW(&mut sei).map_err(|e| {
                let msg = format_shell_execute_error(&e.to_string(), Some(e.code().0));
                if matches!(e.code().0 as u32, 0x8007_04C7 | 1223) {
                    anyhow::Error::new(ProviderError::Cancelled(msg))
                } else {
                    anyhow!(msg)
                }
            })?;
        }
        if sei.hProcess.is_invalid() {
            anyhow::bail!("Elevated process did not return a process handle.");
        }
        let handle = OwnedWinHandle(sei.hProcess.0 as isize);
        // SAFETY: Valid Win32 process handle owned exclusively by `handle`.
        unsafe {
            WaitForSingleObject(handle.raw(), INFINITE);
            let mut code = 1u32;
            let _ = GetExitCodeProcess(handle.raw(), &mut code);
            Ok(code as i32)
        }
    })
    .await?
}

#[cfg(not(windows))]
pub async fn run_elevated_executable(
    _program: &Path,
    _args: &[String],
    _show_ui: bool,
) -> Result<i32> {
    anyhow::bail!("Administrator elevation is only supported on Windows")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_parser_and_script_escaping_handle_quotes() {
        assert_eq!(
            parse_elevated_marker("@@ALTAIR_START:2"),
            Some(ElevatedMarker::Start(2))
        );
        assert_eq!(
            parse_elevated_marker("@@ALTAIR_DONE:1:1603"),
            Some(ElevatedMarker::Done(1, 1603))
        );
        assert_eq!(parse_elevated_marker("Starting package install..."), None);

        let script = build_elevated_script(
            &[ElevatedCommandSpec {
                display_cmd: "winget upgrade --id Foo'Bar".to_string(),
                program: "winget".to_string(),
                args: vec![
                    "upgrade".to_string(),
                    "--id".to_string(),
                    "Foo'Bar".to_string(),
                ],
                machine_fallback_args: None,
                follow_up_args: Some(vec!["install".to_string(), "Foo'Bar".to_string()]),
                note: Some("[admin] Preserving user settings".to_string()),
                skip_desktop_shortcut: false,
                skip_start_menu_shortcuts: false,
            }],
            Path::new(r"C:\Temp\it's\out.log"),
        );
        assert!(script.contains("'C:\\Temp\\it''s\\out.log'"));
        assert!(script.contains("'Foo''Bar'"));
        assert!(script.contains("$__followArgs = @('install', 'Foo''Bar')"));
    }

    #[test]
    fn validates_elevated_program_allowlist_and_manifest_roundtrip() {
        assert!(validate_elevated_program(r"C:\ProgramData\chocolatey\bin\choco.exe").is_ok());
        assert!(validate_elevated_program(
            r"C:\Program Files\WindowsApps\Microsoft.DesktopAppInstaller_1.24.0_x64__8wekyb3d8bbwe\winget.exe"
        )
        .is_ok());
        assert!(
            validate_elevated_program(
                r"C:\Users\Alice\AppData\Local\Microsoft\WindowsApps\winget.exe"
            )
            .is_ok()
        );
        assert!(
            validate_elevated_program(
                r"C:\Users\Alice\AppData\Local\Microsoft\WindowsApps\Microsoft.DesktopAppInstaller_8wekyb3d8bbwe\winget.exe"
            )
            .is_ok()
        );
        // Reject bare unqualified names, scoop, PowerShell hosts, scripts, and arbitrary paths.
        assert!(validate_elevated_program("winget").is_err());
        assert!(validate_elevated_program("choco.exe").is_err());
        assert!(validate_elevated_program(r"C:\Users\Alice\scoop\shims\scoop.exe").is_err());
        assert!(validate_elevated_program("pwsh.exe").is_err());
        assert!(validate_elevated_program("powershell.exe").is_err());
        assert!(validate_elevated_program(r"C:\ProgramData\chocolatey\bin\choco.bat").is_err());
        assert!(validate_elevated_program(r"C:\Temp\winget.exe").is_err());
        assert!(validate_elevated_program("cmd.exe").is_err());
        assert!(validate_elevated_program("winget & calc.exe").is_err());
        assert!(
            validate_elevated_program(
                r"C:\Users\Alice\AppData\Local\Microsoft\WindowsApps\Microsoft.DesktopAppInstaller_8wekyb3d8bbwe\sub\winget.exe"
            )
            .is_err()
        );
        assert!(
            validate_elevated_program(
                r"C:\Program Files\WindowsApps\Microsoft.DesktopAppInstaller_1.0\..\Evil\winget.exe"
            )
            .is_err()
        );
        assert!(
            validate_elevated_program(
                r"C:\Users\Alice\AppData\Local\Microsoft\WindowsApps\Microsoft.DesktopAppInstaller_8wekyb3d8bbwe\winget.exe"
            )
            .is_ok()
        );
        assert!(validate_elevated_program(r"C:\ProgramData\chocolatey\bin\evil.exe").is_err());
        assert!(validate_elevated_program("").is_err());
        assert_eq!(escape_ps_single("a\u{2019}b"), "a\u{2019}\u{2019}b");
        assert!(
            validate_elevated_args(
                r"C:\ProgramData\chocolatey\bin\choco.exe",
                &["upgrade".into(), "git".into()]
            )
            .is_ok()
        );
        assert!(
            validate_elevated_args(
                r"C:\ProgramData\chocolatey\bin\choco.exe",
                &["source".into(), "add".into()]
            )
            .is_err()
        );

        let manifest = ElevatedJobManifest {
            version: 1,
            log_path: PathBuf::from(r"C:\Temp\out.log"),
            specs: vec![ElevatedCommandSpec {
                display_cmd: "winget upgrade --id Git.Git".into(),
                program: "winget".into(),
                args: vec!["upgrade".into(), "--id".into(), "Git.Git".into()],
                machine_fallback_args: None,
                follow_up_args: None,
                note: None,
                skip_desktop_shortcut: true,
                skip_start_menu_shortcuts: false,
            }],
            startup_ops: Vec::new(),
            restore_point: None,
            restore_point_ops: Vec::new(),
            cleanup_ops: Vec::new(),
            debloat_ops: Vec::new(),
        };
        let json = serde_json::to_string(&manifest).unwrap();
        let decoded: ElevatedJobManifest = serde_json::from_str(&json).unwrap();
        assert_eq!(manifest, decoded);
    }

    #[test]
    fn shell_execute_error_and_missing_elevator_messages_are_actionable() {
        let cancelled = format_shell_execute_error(
            "The operation was canceled by the user.",
            Some(0x8007_04C7u32 as i32),
        );
        assert!(cancelled.to_ascii_lowercase().contains("cancelled"));

        let blocked = format_shell_execute_error("Application Control blocked", Some(4551));
        assert!(blocked.contains("Unblock"));

        let denied = format_shell_execute_error("Access is denied.", Some(0x8007_0005u32 as i32));
        assert!(denied.contains("SmartScreen") || denied.contains("antivirus"));

        let missing = format_shell_execute_error("File not found", Some(2));
        assert!(missing.contains("altair-elevator.exe"));
        assert!(missing.contains("portable ZIP"));
    }
}
