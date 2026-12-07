use crate::process::{CREATE_NO_WINDOW, ChildJobGuard};
use crate::provider::{ProgressEvent, ProviderError};
use crate::winget::{
    classify_winget_status, extract_installer_log_path, extract_mb_ratio, extract_percentage,
    format_winget_error_message, is_spinner_noise, is_winget_failure_line, read_msi_failure_detail,
};
use anyhow::{Result, anyhow};
use std::path::Path;
use tokio::sync::mpsc;

/// A single CLI command (plus optional step-2 follow-up on success) queued inside a UAC-elevated batch runner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElevatedCommandSpec {
    pub display_cmd: String,
    pub program: String,
    pub args: Vec<String>,
    /// Optional fallback argument list used automatically if `1603` indicates machine scope (`ALLUSERS=1`) is needed.
    pub machine_fallback_args: Option<Vec<String>>,
    /// Optional second command step (e.g. `winget install` after `winget uninstall` for Clean Upgrade), executed only if step 1 succeeds (`exit 0`).
    pub follow_up_args: Option<Vec<String>>,
    pub note: Option<String>,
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
            out.push_str("  if ($__code -ne 0 -and $__msiLog -and (Test-Path $__msiLog)) {\n");
            out.push_str(
                "    $__logRaw = Get-Content -Path $__msiLog -Raw -ErrorAction SilentlyContinue\n",
            );
            out.push_str(
                "    if ($__logRaw -match 'already installed for everyone|ALLUSERS=1') {\n",
            );
            out.push_str(
                "      $__log.WriteLine('[admin] Retrying in Machine Scope (--scope machine --custom ALLUSERS=1)...')\n",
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

    let script_path = temp_dir.join("run.ps1");
    let log_path = temp_dir.join("output.log");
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
    let _ = std::fs::File::create(&log_path);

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

    let mut child = match cmd.spawn() {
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
    let _job = ChildJobGuard::attach(&child);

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
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) => tokio::time::sleep(std::time::Duration::from_millis(120)).await,
            Err(_) => break false,
        }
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
            }],
            Path::new(r"C:\Temp\it's\out.log"),
        );
        assert!(script.contains("'C:\\Temp\\it''s\\out.log'"));
        assert!(script.contains("'Foo''Bar'"));
        assert!(script.contains("$__followArgs = @('install', 'Foo''Bar')"));
    }
}
