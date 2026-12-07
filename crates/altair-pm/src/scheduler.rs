use altair_core::UpdateSchedule;
use anyhow::{Context, Result};
use std::path::Path;

/// Scheduled task name registered under the current user in Windows Task Scheduler.
pub const BACKGROUND_TASK_NAME: &str = if cfg!(debug_assertions) {
    "AltairAppStoreDevBackgroundCheck"
} else {
    "AltairAppStoreBackgroundCheck"
};

/// Builds `schtasks.exe` CLI arguments to create or update the periodic background check task.
pub fn build_schtasks_create_args(exe_path: &Path, schedule: UpdateSchedule) -> Vec<String> {
    let exe_str = exe_path.to_string_lossy();
    let tr = format!("\"{exe_str}\" --background-check");
    let mut args = vec![
        "/Create".to_string(),
        "/TN".to_string(),
        BACKGROUND_TASK_NAME.to_string(),
        "/TR".to_string(),
        tr,
    ];
    match schedule {
        UpdateSchedule::OnStartup => {
            args.push("/SC".to_string());
            args.push("ONLOGON".to_string());
        }
        UpdateSchedule::Every4Hours => {
            args.push("/SC".to_string());
            args.push("HOURLY".to_string());
            args.push("/MO".to_string());
            args.push("4".to_string());
        }
        UpdateSchedule::Every6Hours => {
            args.push("/SC".to_string());
            args.push("HOURLY".to_string());
            args.push("/MO".to_string());
            args.push("6".to_string());
        }
        UpdateSchedule::Every12Hours => {
            args.push("/SC".to_string());
            args.push("HOURLY".to_string());
            args.push("/MO".to_string());
            args.push("12".to_string());
        }
        UpdateSchedule::Every24Hours => {
            args.push("/SC".to_string());
            args.push("DAILY".to_string());
            args.push("/MO".to_string());
            args.push("1".to_string());
        }
    }
    args.push("/F".to_string());
    args
}

/// Builds `schtasks.exe` CLI arguments to delete the scheduled background check task.
pub fn build_schtasks_delete_args() -> Vec<String> {
    vec![
        "/Delete".to_string(),
        "/TN".to_string(),
        BACKGROUND_TASK_NAME.to_string(),
        "/F".to_string(),
    ]
}

/// Registers or removes the current-user Windows Task Scheduler background check task.
#[cfg(windows)]
pub fn sync_background_scheduler(enabled: bool, schedule: UpdateSchedule) -> Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    if enabled {
        let exe = std::env::current_exe().context("Resolve current executable path")?;
        let args = build_schtasks_create_args(&exe, schedule);
        let out = Command::new("schtasks")
            .args(&args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .context("Failed to launch schtasks.exe")?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let detail = if !stderr.is_empty() { stderr } else { stdout };
            anyhow::bail!("schtasks /Create failed: {detail}");
        }
    } else {
        let args = build_schtasks_delete_args();
        let out = Command::new("schtasks")
            .args(&args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .context("Failed to launch schtasks.exe")?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).to_ascii_lowercase();
            // Ignoring missing task when disabling is safe and expected.
            if !stderr.contains("cannot find") && !stderr.contains("does not exist") {
                anyhow::bail!("schtasks /Delete failed: {}", stderr.trim());
            }
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn sync_background_scheduler(_enabled: bool, _schedule: UpdateSchedule) -> Result<()> {
    Ok(())
}

/// Returns `true` when Windows Visual Effects *"Animation effects"* (`SPI_GETCLIENTAREAANIMATION`) is disabled.
#[cfg(windows)]
pub fn os_animations_disabled() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };

    let mut animations_enabled: i32 = 1;
    // SAFETY: `pvParam` points to a stack-allocated 4-byte BOOL (`i32`) matching `SPI_GETCLIENTAREAANIMATION`.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut animations_enabled).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .is_ok();
    ok && animations_enabled == 0
}

#[cfg(not(windows))]
pub fn os_animations_disabled() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn schtasks_args_cover_schedules_and_delete() {
        let exe = PathBuf::from(r"C:\Apps\Altair\altair.exe");

        let logon = build_schtasks_create_args(&exe, UpdateSchedule::OnStartup);
        assert!(logon.contains(&"ONLOGON".to_string()));
        assert!(
            logon
                .iter()
                .any(|a| a == r#""C:\Apps\Altair\altair.exe" --background-check"#)
        );

        let every6 = build_schtasks_create_args(&exe, UpdateSchedule::Every6Hours);
        assert!(every6.windows(4).any(|w| w == ["HOURLY", "/MO", "6", "/F"]));

        let daily = build_schtasks_create_args(&exe, UpdateSchedule::Every24Hours);
        assert!(daily.contains(&"DAILY".to_string()));

        let del = build_schtasks_delete_args();
        assert_eq!(del, vec!["/Delete", "/TN", BACKGROUND_TASK_NAME, "/F"]);
    }
}
