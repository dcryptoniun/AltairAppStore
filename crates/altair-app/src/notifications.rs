use std::path::Path;

pub const ALTAIR_AUMID: &str = if cfg!(debug_assertions) {
    "com.dc.Altair.Dev"
} else {
    "com.dc.Altair"
};
pub const ALTAIR_DISPLAY_NAME: &str = if cfg!(debug_assertions) {
    "Altair App Store [DEV]"
} else {
    "Altair App Store"
};

/// Escapes special XML characters for Windows WinRT Toast XML templates.
pub fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Builds a ToastGeneric XML payload displaying `title` and `message`.
pub fn build_toast_xml(title: &str, message: &str) -> String {
    format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape_xml(title),
        escape_xml(message)
    )
}

/// Registers `com.dc.Altair` in HKCU AppUserModelId and sets the process explicit AUMID so
/// Windows 10/11 displays "Altair App Store" notifications cleanly in Notification Center history.
#[cfg(windows)]
pub fn init_windows_notifications(cache_dir: &Path, icon_png: &[u8]) {
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    use windows::core::PCWSTR;
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let icon_path = cache_dir.join("altair-toast.png");
    if !icon_path.exists() {
        let _ = std::fs::write(&icon_path, icon_png);
    }

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let subkey = format!(r"Software\Classes\AppUserModelId\{ALTAIR_AUMID}");
    if let Ok((key, _)) = hkcu.create_subkey(&subkey) {
        let _ = key.set_value("DisplayName", &ALTAIR_DISPLAY_NAME);
        let _ = key.set_value("ShowInSettings", &1u32);
        if icon_path.exists() {
            let uri = icon_path.to_string_lossy().into_owned();
            let _ = key.set_value("IconUri", &uri);
        }
    }

    let wide: Vec<u16> = ALTAIR_AUMID
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: Null-terminated UTF-16 AUMID string remains valid for the duration of the call.
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(wide.as_ptr()));
    }
}

#[cfg(not(windows))]
pub fn init_windows_notifications(_cache_dir: &Path, _icon_png: &[u8]) {}

/// Emits a native Windows Toast Notification persisted in Windows Notification Center history.
#[cfg(windows)]
pub fn show_windows_toast(title: &str, message: &str) -> bool {
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::core::HSTRING;

    let xml_str = build_toast_xml(title, message);
    let Ok(doc) = XmlDocument::new() else {
        return false;
    };
    if doc.LoadXml(&HSTRING::from(xml_str)).is_err() {
        return false;
    }
    let Ok(toast) = ToastNotification::CreateToastNotification(&doc) else {
        return false;
    };
    let Ok(notifier) =
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(ALTAIR_AUMID))
    else {
        return false;
    };
    notifier.Show(&toast).is_ok()
}

#[cfg(not(windows))]
pub fn show_windows_toast(_title: &str, _message: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_xml_escapes_special_chars() {
        let xml = build_toast_xml("Altair <Store>", "Updated 3 & 4 'apps'");
        assert!(xml.contains("Altair &lt;Store&gt;"));
        assert!(xml.contains("Updated 3 &amp; 4 &apos;apps&apos;"));
    }
}
