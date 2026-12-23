//! Zero-side-effect Windows system, hardware, and policy environment probe used by
//! Altair Debloater for build gating, MDM advisory mode, and contextual warnings.

use serde::{Deserialize, Serialize};

/// Detected OS build and hardware/enterprise context signals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemEnvironment {
    pub os_name: String,
    pub os_build: u32,
    pub display_version: String,
    pub is_laptop_or_battery: bool,
    pub is_mdm_or_domain_managed: bool,
    pub has_xbox_apps: bool,
    pub has_bluetooth: bool,
    pub has_printers: bool,
    pub system_restore_enabled: bool,
    pub is_elevated: bool,
}

impl Default for SystemEnvironment {
    fn default() -> Self {
        Self {
            os_name: "Windows".to_string(),
            os_build: 22631,
            display_version: String::new(),
            is_laptop_or_battery: false,
            is_mdm_or_domain_managed: false,
            has_xbox_apps: false,
            has_bluetooth: false,
            has_printers: false,
            system_restore_enabled: false,
            is_elevated: false,
        }
    }
}

impl SystemEnvironment {
    /// Returns `true` for Windows 11 (build 22000+).
    pub const fn is_windows_11(&self) -> bool {
        self.os_build >= 22000
    }

    /// Friendly OS summary string shown in the Debloater header.
    pub fn os_summary(&self) -> String {
        let base = if self.os_build == 0 {
            self.os_name.clone()
        } else if self.is_windows_11() {
            "Windows 11".to_string()
        } else {
            "Windows 10".to_string()
        };
        if self.display_version.is_empty() {
            if self.os_build > 0 {
                format!("{base} (Build {})", self.os_build)
            } else {
                base
            }
        } else {
            format!("{base} {} (Build {})", self.display_version, self.os_build)
        }
    }
}

/// Probes live Windows OS build, battery/laptop state, MDM/domain enrollment, and System Restore policy.
#[cfg(windows)]
pub fn detect_system_environment() -> SystemEnvironment {
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};

    let mut os_name = "Windows".to_string();
    let mut os_build = 0u32;
    let mut display_version = String::new();
    let mut system_restore_enabled = true;
    let mut is_mdm_or_domain_managed = false;

    if let Ok(cv) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", KEY_READ)
    {
        if let Ok(pn) = cv.get_value::<String, _>("ProductName") {
            os_name = pn;
        }
        if let Ok(dv) = cv.get_value::<String, _>("DisplayVersion") {
            display_version = dv;
        }
        if let Ok(bn) = cv.get_value::<String, _>("CurrentBuildNumber")
            && let Ok(parsed) = bn.trim().parse::<u32>()
        {
            os_build = parsed;
        }
    }

    if let Ok(sr) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore",
        KEY_READ,
    ) {
        let disable_sr: u32 = sr.get_value("DisableSR").unwrap_or(0);
        system_restore_enabled = disable_sr == 0;
    }

    // Detect Intune/MDM enrollment or domain join (non-empty JoinInfo or active Enrollments).
    if let Ok(join) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(
        r"SYSTEM\CurrentControlSet\Control\CloudDomainJoin\JoinInfo",
        KEY_READ,
    ) && join.enum_keys().next().is_some()
    {
        is_mdm_or_domain_managed = true;
    }
    if !is_mdm_or_domain_managed
        && let Ok(enroll) = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(r"SOFTWARE\Microsoft\Enrollments", KEY_READ)
    {
        for key_name in enroll.enum_keys().flatten() {
            if let Ok(sub) = enroll.open_subkey_with_flags(&key_name, KEY_READ)
                && let Ok(enrollment_type) = sub.get_value::<u32, _>("EnrollmentType")
                && enrollment_type == 6
            {
                is_mdm_or_domain_managed = true;
                break;
            }
        }
    }

    // Detect battery presence for laptop-aware power warnings.
    let is_laptop_or_battery = {
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut status = SYSTEM_POWER_STATUS::default();
        // SAFETY: Valid stack struct pointer for standard Win32 power query.
        let ok = unsafe { GetSystemPowerStatus(&mut status).is_ok() };
        ok && (status.BatteryFlag & 128) == 0 && status.BatteryFlag != 255
    };

    SystemEnvironment {
        os_name,
        os_build,
        display_version,
        is_laptop_or_battery,
        is_mdm_or_domain_managed,
        has_xbox_apps: false, // Refined after Appx enumeration
        has_bluetooth: false,
        has_printers: false,
        system_restore_enabled,
        is_elevated: crate::is_running_elevated(),
    }
}

#[cfg(not(windows))]
pub fn detect_system_environment() -> SystemEnvironment {
    SystemEnvironment {
        os_name: "Non-Windows (Preview Mode)".to_string(),
        os_build: 0,
        display_version: String::new(),
        is_laptop_or_battery: false,
        is_mdm_or_domain_managed: false,
        has_xbox_apps: false,
        has_bluetooth: false,
        has_printers: false,
        system_restore_enabled: false,
        is_elevated: false,
    }
}
