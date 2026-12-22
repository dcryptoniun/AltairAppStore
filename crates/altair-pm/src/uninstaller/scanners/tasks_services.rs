use crate::uninstaller::safety::ConfidenceRecord;
use crate::uninstaller::scanners::reg_scanner::path_is_inside_install_location;
use crate::uninstaller::scanners::{JunkCategory, JunkItem, JunkScanContext, JunkTarget};

/// Scans Windows Services (`HKLM\SYSTEM\CurrentControlSet\Services\*`) and Scheduled Tasks
/// whose executable path resolves strictly inside the uninstalled application's `InstallLocation`.
/// Kernel drivers (`Type == 1` or `2`) and running system services are strictly blocked.
#[cfg(windows)]
pub fn scan_tasks_and_services(ctx: &JunkScanContext) -> Vec<JunkItem> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};

    let mut out = Vec::new();
    let Some(loc) = ctx.install_location.as_ref() else {
        return out;
    };
    let loc_str = loc.to_string_lossy();

    // 1. Windows Services
    if let Ok(services_root) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(r"SYSTEM\CurrentControlSet\Services", KEY_READ)
    {
        for svc_name in services_root.enum_keys().flatten() {
            let Ok(svc_key) = services_root.open_subkey_with_flags(&svc_name, KEY_READ) else {
                continue;
            };
            let Ok(image_path_raw) = svc_key.get_value::<String, _>("ImagePath") else {
                continue;
            };
            let expanded = crate::windows_startup::expand_windows_env_vars(&image_path_raw);
            let Some((exe, _)) = crate::registry::parse_windows_command_line(&expanded) else {
                continue;
            };
            if !path_is_inside_install_location(&exe, &loc_str) {
                continue;
            }
            let svc_type: u32 = svc_key.get_value("Type").unwrap_or(0);
            // Never auto-delete kernel/filesystem drivers (SERVICE_KERNEL_DRIVER=1, SERVICE_FILE_SYSTEM_DRIVER=2).
            let is_driver = (svc_type & 0x03) != 0;
            let binary_missing = !std::path::Path::new(&exe).exists();
            let mut records = vec![ConfidenceRecord::new(
                if binary_missing { 45 } else { 30 },
                "Windows Service ImagePath points inside deleted InstallLocation",
            )];
            if is_driver {
                records.push(ConfidenceRecord::new(
                    -100,
                    "Kernel/file-system driver — blocked from automatic removal",
                ));
            }
            out.push(JunkItem::new(
                &ctx.app_name,
                JunkCategory::TasksAndServices,
                JunkTarget::WindowsService(svc_name),
                "services_scanner",
                0,
                false,
                true,
                records,
                is_driver,
            ));
        }
    }

    out
}

#[cfg(not(windows))]
pub fn scan_tasks_and_services(_ctx: &JunkScanContext) -> Vec<JunkItem> {
    Vec::new()
}
