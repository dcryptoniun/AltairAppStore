use crate::process::{CREATE_NO_WINDOW, ChildJobGuard};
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

/// Validates that `program` refers to an allowlisted Windows package manager or PowerShell host.
pub fn validate_elevated_program(program: &str) -> Result<()> {
    let trimmed = program.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|c| c.is_control() || matches!(c, '&' | '|' | ';' | '<' | '>' | '`'))
    {
        anyhow::bail!("Invalid elevated program path");
    }
    let stem = Path::new(trimmed)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if matches!(
        stem.as_str(),
        "winget" | "choco" | "scoop" | "pwsh" | "powershell"
    ) {
        Ok(())
    } else {
        anyhow::bail!("Program '{trimmed}' is not permitted for elevated execution")
    }
}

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
                    let _ = writeln!(guard, "{clean}");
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

    let raw = match std::fs::read_to_string(manifest_path) {
        Ok(s) => s,
        Err(_) => return 2,
    };
    let manifest: ElevatedJobManifest = match serde_json::from_str::<ElevatedJobManifest>(&raw) {
        Ok(m) if m.version == 1 => m,
        _ => return 2,
    };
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

    let run_one = |program: &str, args: &[String]| -> (i32, Option<String>) {
        let mut cmd = Command::new(program);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(err) => {
                write_log(&log_file, &format!("Failed to start {program}: {err}"));
                return (1, None);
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
            write_log(&log_file, note);
        }
        write_log(&log_file, &format!("> {}", spec.display_cmd));

        if let Err(err) = validate_elevated_program(&spec.program) {
            write_log(&log_file, &format!("[admin] Rejected command: {err}"));
            write_log(&log_file, &format!("@@ALTAIR_DONE:{idx}:1"));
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
                    "[admin] Retrying with fallback WinGet scope/arguments...",
                );
                (code, _) = run_one(&spec.program, fb_args);
            }
        }
        if code == 0
            && let Some(follow_args) = &spec.follow_up_args
        {
            write_log(
                &log_file,
                &format!("> {} {}", spec.program, follow_args.join(" ")),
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
                    &format!("[shortcut-guard] Suppressed shortcut: {}", path.display()),
                );
            }
        }
        write_log(&log_file, &format!("@@ALTAIR_DONE:{idx}:{code}"));
    }

    for (idx, sop) in manifest.startup_ops.iter().enumerate() {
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
                let json = serde_json::to_string(&outcome).unwrap_or_else(|_| "{}".to_string());
                write_log(&log_file, &format!("@@ALTAIR_RP_CREATE:{idx}:{json}"));
            }
            crate::uninstaller::RestorePointBatchOp::Delete { sequence_number } => {
                match crate::uninstaller::delete_restore_point(*sequence_number) {
                    Ok(()) => write_log(&log_file, &format!("@@ALTAIR_RP_DELETE:{idx}:0:")),
                    Err(err) => {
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
                let single_line = err.to_string().replace(['\r', '\n'], " ");
                write_log(
                    &log_file,
                    &format!("@@ALTAIR_DEBLOAT_DONE:{idx}:1:{single_line}"),
                );
            }
        }
    }
    0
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
        let errs = (0..ops.len())
            .map(|i| {
                (
                    i,
                    Err(anyhow!(
                        "altair-elevator.exe helper binary was not found alongside Altair."
                    )),
                )
            })
            .collect();
        return (None, errs);
    };
    let nonce = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let temp_dir = std::env::temp_dir().join(format!("altair_debloat_{nonce}"));
    if let Err(err) = std::fs::create_dir_all(&temp_dir) {
        let errs = (0..ops.len())
            .map(|i| (i, Err(anyhow!("Could not prepare temp dir: {err}"))))
            .collect();
        return (None, errs);
    }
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
        .and_then(|s| std::fs::write(&manifest_path, s).map_err(anyhow::Error::from))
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
        anyhow::bail!("altair-elevator.exe helper binary was not found alongside Altair.");
    };
    let nonce = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let temp_dir = std::env::temp_dir().join(format!("altair_rp_{nonce}"));
    std::fs::create_dir_all(&temp_dir)?;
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
    std::fs::write(&manifest_path, serde_json::to_string_pretty(&manifest)?)?;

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
            .or_else(|| line.strip_prefix("@@ALTAIR_RP_DELETE:0:"))
        {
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
            if meta.is_dir() {
                std::fs::remove_dir_all(path)?;
            } else {
                std::fs::remove_file(path)?;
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

pub(crate) fn escape_ps_single(raw: &str) -> String {
    raw.replace('\'', "''")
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
    let curr = std::env::current_exe().ok()?;
    let candidate = curr.with_file_name("altair-elevator.exe");
    candidate.is_file().then_some(candidate)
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

    let exe_wide: Vec<u16> = elevator_exe
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let params = format!("--job \"{}\"", manifest_path.to_string_lossy());
    let params_wide: Vec<u16> = params.encode_utf16().chain(std::iter::once(0)).collect();

    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NO_CONSOLE,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe_wide.as_ptr()),
        lpParameters: PCWSTR(params_wide.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };

    // SAFETY: Valid null-terminated UTF-16 strings and properly initialized SHELLEXECUTEINFOW.
    unsafe {
        ShellExecuteExW(&mut sei)
            .map_err(|e| anyhow!("Administrator elevation (UAC) was cancelled or failed: {e}"))?;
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
    prefer_pwsh7: bool,
    tx: mpsc::UnboundedSender<ElevatedBatchEvent>,
) {
    use std::io::{BufRead, BufReader, Seek, SeekFrom};
    use std::process::Stdio;
    use tokio::process::Command;

    if specs.is_empty() {
        return;
    }

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let temp_dir = std::env::temp_dir().join(format!("altair-elev-{}-{stamp}", std::process::id()));
    if let Err(err) = std::fs::create_dir_all(&temp_dir) {
        for index in 0..specs.len() {
            let _ = tx.send(ElevatedBatchEvent::Finished {
                index,
                result: Err(anyhow!("Could not prepare admin runner directory: {err}")),
            });
        }
        return;
    }

    let log_path = temp_dir.join("output.log");
    let _ = std::fs::File::create(&log_path);

    enum RunnerHandle {
        Native(OwnedWinHandle),
        Fallback {
            child: Box<tokio::process::Child>,
            _job: Option<ChildJobGuard>,
        },
    }

    let mut runner = if let Some(elevator_exe) = find_elevator_executable() {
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
        if let Err(err) = std::fs::write(&manifest_path, body) {
            for index in 0..specs.len() {
                let _ = tx.send(ElevatedBatchEvent::Finished {
                    index,
                    result: Err(anyhow!("Could not write admin job manifest: {err}")),
                });
            }
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        match tokio::task::spawn_blocking(move || {
            spawn_native_elevator_uac(&elevator_exe, &manifest_path)
        })
        .await
        {
            Ok(Ok(handle)) => RunnerHandle::Native(handle),
            Ok(Err(_)) | Err(_) => {
                for index in 0..specs.len() {
                    let _ = tx.send(ElevatedBatchEvent::Finished {
                        index,
                        result: Err(ProviderError::Cancelled(
                            "Administrator elevation (UAC) was cancelled.".into(),
                        )
                        .into()),
                    });
                }
                let _ = std::fs::remove_dir_all(&temp_dir);
                return;
            }
        }
    } else {
        let script_path = temp_dir.join("run.ps1");
        let script_body = build_elevated_script(&specs, &log_path);
        if let Err(err) = std::fs::write(&script_path, script_body) {
            for index in 0..specs.len() {
                let _ = tx.send(ElevatedBatchEvent::Finished {
                    index,
                    result: Err(anyhow!("Could not write admin runner script: {err}")),
                });
            }
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }

        let script_esc = escape_ps_single(&script_path.to_string_lossy());
        let ps_exe = crate::powershell::resolve_powershell_exe(prefer_pwsh7);
        let ps_esc = escape_ps_single(&ps_exe);
        let launcher_cmd = format!(
            "$p = Start-Process -FilePath '{ps_esc}' -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-WindowStyle','Hidden','-File','{script_esc}' -Verb RunAs -Wait -PassThru; if ($p) {{ exit $p.ExitCode }} else {{ exit 1 }}"
        );

        let mut cmd = Command::new(&ps_exe);
        cmd.args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &launcher_cmd,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);

        let child = match cmd.spawn() {
            Ok(c) => c,
            Err(err) => {
                for index in 0..specs.len() {
                    let _ = tx.send(ElevatedBatchEvent::Finished {
                        index,
                        result: Err(anyhow!("Failed to launch UAC elevation prompt: {err}")),
                    });
                }
                let _ = std::fs::remove_dir_all(&temp_dir);
                return;
            }
        };
        let job = ChildJobGuard::attach(&child);
        RunnerHandle::Fallback {
            child: Box::new(child),
            _job: job,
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
        let mut line = String::new();
        while let Ok(read) = reader.read_line(&mut line) {
            if read == 0 {
                break;
            }
            *offset += read as u64;
            for segment in line.split('\r') {
                let clean = segment.trim();
                if clean.is_empty() || is_spinner_noise(clean) {
                    continue;
                }
                if let Some(marker) = parse_elevated_marker(clean) {
                    match marker {
                        ElevatedMarker::Start(idx) if idx < specs.len() => {
                            *active_idx = Some(idx);
                            let _ = tx.send(ElevatedBatchEvent::Started(idx));
                        }
                        ElevatedMarker::Done(idx, code) if idx < specs.len() => {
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
            line.clear();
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
        let done_status = match &mut runner {
            RunnerHandle::Native(handle) => handle.try_wait_exit(),
            RunnerHandle::Fallback { child, .. } => match child.try_wait() {
                Ok(Some(status)) => Some(status.success()),
                Ok(None) => None,
                Err(_) => Some(false),
            },
        };
        if let Some(ok) = done_status {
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
                ProviderError::Cancelled("Administrator elevation (UAC) was cancelled.".into())
                    .into()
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
    if ops.is_empty() {
        return Vec::new();
    }
    let Some(elevator_exe) = find_elevator_executable() else {
        return (0..ops.len())
            .map(|i| {
                (
                    i,
                    Err(anyhow!(
                        "altair-elevator.exe helper binary was not found alongside Altair."
                    )),
                )
            })
            .collect();
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let temp_dir = std::env::temp_dir().join(format!(
        "altair-startup-elev-{}-{stamp}",
        std::process::id()
    ));
    if let Err(err) = std::fs::create_dir_all(&temp_dir) {
        return (0..ops.len())
            .map(|i| (i, Err(anyhow!("Could not prepare admin directory: {err}"))))
            .collect();
    }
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
    if let Err(err) = std::fs::write(&manifest_path, body) {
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

        let exe_wide: Vec<u16> = prog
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
                ProviderError::Cancelled(format!(
                    "Administrator elevation (UAC) was cancelled or failed: {e}"
                ))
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
        assert!(validate_elevated_program("winget").is_ok());
        assert!(validate_elevated_program(r"C:\ProgramData\chocolatey\bin\choco.exe").is_ok());
        assert!(validate_elevated_program("pwsh.exe").is_ok());
        assert!(validate_elevated_program("cmd.exe").is_err());
        assert!(validate_elevated_program("winget & calc.exe").is_err());
        assert!(validate_elevated_program("").is_err());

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
}
