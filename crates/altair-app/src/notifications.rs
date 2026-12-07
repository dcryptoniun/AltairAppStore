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
pub const ALTAIR_PROTOCOL_SCHEME: &str = if cfg!(debug_assertions) {
    "altair-dev"
} else {
    "altair"
};

/// Screen target opened when clicking a Windows toast notification or protocol link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotificationTarget {
    #[default]
    Home,
    Updates,
    Queue,
}

impl NotificationTarget {
    pub const fn to_wparam(self) -> usize {
        match self {
            Self::Home => 0,
            Self::Updates => 1,
            Self::Queue => 2,
        }
    }

    pub const fn from_wparam(val: usize) -> Self {
        match val {
            1 => Self::Updates,
            2 => Self::Queue,
            _ => Self::Home,
        }
    }

    pub fn to_uri(self) -> String {
        let host = match self {
            Self::Home => "open",
            Self::Updates => "updates",
            Self::Queue => "queue",
        };
        format!("{ALTAIR_PROTOCOL_SCHEME}://{host}")
    }

    pub fn from_uri(uri: &str) -> Option<Self> {
        let trimmed = uri.trim().trim_matches('"');
        let lower = trimmed.to_ascii_lowercase();
        let rest = lower
            .strip_prefix("altair-dev://")
            .or_else(|| lower.strip_prefix("altair://"))?;
        let route = rest.trim_end_matches('/');
        match route {
            "updates" => Some(Self::Updates),
            "queue" => Some(Self::Queue),
            "" | "open" | "home" => Some(Self::Home),
            _ => Some(Self::Home),
        }
    }
}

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

/// Builds a clickable ToastGeneric XML payload displaying `title`, `message`, and protocol launch target.
pub fn build_toast_xml_for(title: &str, message: &str, target: NotificationTarget) -> String {
    let launch_uri = escape_xml(&target.to_uri());
    format!(
        "<toast activationType=\"protocol\" launch=\"{launch_uri}\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape_xml(title),
        escape_xml(message)
    )
}

/// Registers `com.dc.Altair` AUMID + HKCU URL protocol (`altair://` / `altair-dev://`) so
/// clicking Windows Action Center notifications opens or focuses Altair even after `--background-check` exits.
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

    if let Ok(exe) = std::env::current_exe() {
        let proto_key = format!(r"Software\Classes\{ALTAIR_PROTOCOL_SCHEME}");
        if let Ok((key, _)) = hkcu.create_subkey(&proto_key) {
            let _ = key.set_value("", &format!("URL:{ALTAIR_DISPLAY_NAME}"));
            let _ = key.set_value("URL Protocol", &"");
            if let Ok((cmd_key, _)) = hkcu.create_subkey(format!(r"{proto_key}\shell\open\command"))
            {
                let cmd_val = format!("\"{}\" --open-uri \"%1\"", exe.to_string_lossy());
                let _ = cmd_key.set_value("", &cmd_val);
            }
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

/// Emits a clickable native Windows Toast Notification persisted in Windows Notification Center history.
#[cfg(windows)]
pub fn show_windows_toast_for(title: &str, message: &str, target: NotificationTarget) -> bool {
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::core::{HSTRING, IInspectable};

    let xml_str = build_toast_xml_for(title, message, target);
    let Ok(doc) = XmlDocument::new() else {
        return false;
    };
    if doc.LoadXml(&HSTRING::from(xml_str)).is_err() {
        return false;
    }
    let Ok(toast) = ToastNotification::CreateToastNotification(&doc) else {
        return false;
    };
    let wparam_code = target.to_wparam();
    let handler = TypedEventHandler::<ToastNotification, IInspectable>::new(move |_, _| {
        let _ = crate::single_instance::signal_existing_instance_with_target(wparam_code);
        Ok(())
    });
    let _ = toast.Activated(&handler);

    let Ok(notifier) =
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(ALTAIR_AUMID))
    else {
        return false;
    };
    notifier.Show(&toast).is_ok()
}

#[cfg(not(windows))]
pub fn show_windows_toast_for(_title: &str, _message: &str, _target: NotificationTarget) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_xml_escapes_special_chars_and_includes_protocol_launch() {
        let xml = build_toast_xml_for(
            "Altair <Store>",
            "Updated 3 & 4 'apps'",
            NotificationTarget::Updates,
        );
        assert!(xml.contains("Altair &lt;Store&gt;"));
        assert!(xml.contains("Updated 3 &amp; 4 &apos;apps&apos;"));
        assert!(xml.contains("activationType=\"protocol\""));
        assert!(xml.contains("://updates\""));
    }

    #[test]
    fn notification_target_uri_roundtrips() {
        assert_eq!(
            NotificationTarget::from_uri("altair://updates"),
            Some(NotificationTarget::Updates)
        );
        assert_eq!(
            NotificationTarget::from_uri("\"altair-dev://queue/\""),
            Some(NotificationTarget::Queue)
        );
        assert_eq!(
            NotificationTarget::from_uri("altair://open"),
            Some(NotificationTarget::Home)
        );
        assert_eq!(NotificationTarget::from_uri("https://example.com"), None);
    }
}
