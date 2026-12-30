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
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum NotificationTarget {
    #[default]
    Home,
    Browse,
    Packs,
    Library,
    Startup,
    Cleaner,
    Debloater,
    Recovery,
    Updates,
    Queue,
    Logs,
    Settings,
    Support,
    About,
    App {
        id: String,
        source: Option<String>,
    },
}

pub const PENDING_URI_WPARAM: usize = 3;

impl NotificationTarget {
    pub fn to_wparam(&self) -> usize {
        match self {
            Self::Home => 0,
            Self::Updates => 1,
            Self::Queue => 2,
            Self::Browse
            | Self::Packs
            | Self::Library
            | Self::Startup
            | Self::Cleaner
            | Self::Debloater
            | Self::Recovery
            | Self::Logs
            | Self::Settings
            | Self::Support
            | Self::About
            | Self::App { .. } => PENDING_URI_WPARAM,
        }
    }

    pub const fn from_wparam(val: usize) -> Self {
        match val {
            1 => Self::Updates,
            2 => Self::Queue,
            _ => Self::Home,
        }
    }

    pub fn to_uri(&self) -> String {
        match self {
            Self::Home => format!("{ALTAIR_PROTOCOL_SCHEME}://open"),
            Self::Browse => format!("{ALTAIR_PROTOCOL_SCHEME}://browse"),
            Self::Packs => format!("{ALTAIR_PROTOCOL_SCHEME}://packs"),
            Self::Library => format!("{ALTAIR_PROTOCOL_SCHEME}://library"),
            Self::Startup => format!("{ALTAIR_PROTOCOL_SCHEME}://startup"),
            Self::Cleaner => format!("{ALTAIR_PROTOCOL_SCHEME}://cleaner"),
            Self::Debloater => format!("{ALTAIR_PROTOCOL_SCHEME}://debloater"),
            Self::Recovery => format!("{ALTAIR_PROTOCOL_SCHEME}://recovery"),
            Self::Updates => format!("{ALTAIR_PROTOCOL_SCHEME}://updates"),
            Self::Queue => format!("{ALTAIR_PROTOCOL_SCHEME}://queue"),
            Self::Logs => format!("{ALTAIR_PROTOCOL_SCHEME}://logs"),
            Self::Settings => format!("{ALTAIR_PROTOCOL_SCHEME}://settings"),
            Self::Support => format!("{ALTAIR_PROTOCOL_SCHEME}://support"),
            Self::About => format!("{ALTAIR_PROTOCOL_SCHEME}://about"),
            Self::App { id, source } => {
                if let Some(src) = source {
                    format!("{ALTAIR_PROTOCOL_SCHEME}://install?id={id}&source={src}")
                } else {
                    format!("{ALTAIR_PROTOCOL_SCHEME}://app/{id}")
                }
            }
        }
    }

    pub fn from_uri(uri: &str) -> Option<Self> {
        let trimmed = uri.trim().trim_matches('"');
        let rest = strip_altair_scheme(trimmed)?;
        let (path_part, query_part) = match rest.split_once('?') {
            Some((p, q)) => (p, Some(q)),
            None => (rest, None),
        };
        let route = path_part.trim_end_matches('/');
        let route_lower = route.to_ascii_lowercase();

        match route_lower.as_str() {
            "" | "open" | "home" | "discover" => return Some(Self::Home),
            "browse" => return Some(Self::Browse),
            "packs" | "starter-packs" => return Some(Self::Packs),
            "library" => return Some(Self::Library),
            "startup" | "startup-apps" => return Some(Self::Startup),
            "cleaner" => return Some(Self::Cleaner),
            "debloater" => return Some(Self::Debloater),
            "recovery" => return Some(Self::Recovery),
            "updates" => return Some(Self::Updates),
            "queue" => return Some(Self::Queue),
            "logs" => return Some(Self::Logs),
            "settings" => return Some(Self::Settings),
            "support" => return Some(Self::Support),
            "about" => return Some(Self::About),
            _ => {}
        }
        if let Some(raw_slug) = route
            .split_once('/')
            .filter(|(prefix, _)| prefix.eq_ignore_ascii_case("app"))
            .map(|(_, slug)| slug)
        {
            let decoded = percent_decode_uri_component(raw_slug)?;
            let clean = validate_deeplink_id(&decoded)?;
            return Some(Self::App {
                id: clean,
                source: None,
            });
        }
        if route_lower == "install"
            && let Some(query) = query_part
        {
            let mut id: Option<String> = None;
            let mut source: Option<String> = None;
            for pair in query.split('&') {
                let Some((k, v)) = pair.split_once('=') else {
                    continue;
                };
                if k.eq_ignore_ascii_case("id") {
                    if let Some(decoded) = percent_decode_uri_component(v) {
                        id = validate_deeplink_id(&decoded);
                    }
                } else if k.eq_ignore_ascii_case("source")
                    && let Some(decoded) = percent_decode_uri_component(v)
                {
                    let canonical = match decoded.trim().to_ascii_lowercase().as_str() {
                        "winget" => Some("winget"),
                        "scoop" => Some("scoop"),
                        "choco" | "chocolatey" => Some("choco"),
                        "github" | "gh" => Some("github"),
                        "msstore" | "store" => Some("msstore"),
                        "npm" => Some("npm"),
                        "pipx" => Some("pipx"),
                        "uv" | "uv-tool" => Some("uv"),
                        "dotnet" | "dotnet-tool" => Some("dotnet"),
                        "cargo" => Some("cargo"),
                        "psgallery" | "powershell" => Some("psgallery"),
                        "bun" => Some("bun"),
                        "pip" => Some("pip"),
                        "vcpkg" => Some("vcpkg"),
                        _ => None,
                    };
                    if let Some(canon) = canonical {
                        source = Some(canon.to_string());
                    }
                }
            }
            if let Some(clean_id) = id {
                return Some(Self::App {
                    id: clean_id,
                    source,
                });
            }
        }
        Some(Self::Home)
    }
}

fn strip_altair_scheme(input: &str) -> Option<&str> {
    if input.len() >= "altair-dev://".len()
        && input[.."altair-dev://".len()].eq_ignore_ascii_case("altair-dev://")
    {
        return Some(&input["altair-dev://".len()..]);
    }
    if input.len() >= "altair://".len()
        && input[.."altair://".len()].eq_ignore_ascii_case("altair://")
    {
        return Some(&input["altair://".len()..]);
    }
    None
}

fn percent_decode_uri_component(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                if i + 2 >= bytes.len() {
                    return None;
                }
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
                let val = u8::from_str_radix(hex, 16).ok()?;
                out.push(val);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// Validates untrusted browser `altair://` package/slug identifiers strictly.
fn validate_deeplink_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 160
        || trimmed.contains("..")
        || trimmed.starts_with('-')
    {
        return None;
    }
    let slash_count = trimmed.chars().filter(|&c| c == '/').count();
    if slash_count > 1 || trimmed.starts_with('/') || trimmed.ends_with('/') {
        return None;
    }
    if trimmed.starts_with('@') && slash_count != 1 {
        return None;
    }
    if trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/' | '+' | '@'))
        && trimmed.chars().filter(|&c| c == '@').count() <= 1
        && (!trimmed.contains('@') || trimmed.starts_with('@'))
    {
        Some(trimmed.to_string())
    } else {
        None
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

    let xml_str = build_toast_xml_for(title, message, target.clone());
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

    #[test]
    fn notification_target_parses_app_and_install_deeplinks_safely() {
        assert_eq!(
            NotificationTarget::from_uri("altair://app/powertoys"),
            Some(NotificationTarget::App {
                id: "powertoys".to_string(),
                source: None,
            })
        );
        assert_eq!(
            NotificationTarget::from_uri(
                "altair://install?id=kangfenmao.CherryStudio&source=winget"
            ),
            Some(NotificationTarget::App {
                id: "kangfenmao.CherryStudio".to_string(),
                source: Some("winget".to_string()),
            })
        );
        assert_eq!(
            NotificationTarget::from_uri("altair://install?source=scoop&id=extras%2Fvlc"),
            Some(NotificationTarget::App {
                id: "extras/vlc".to_string(),
                source: Some("scoop".to_string()),
            })
        );
        assert_eq!(
            NotificationTarget::from_uri("altair://install?id=../../cmd.exe&source=winget"),
            Some(NotificationTarget::Home)
        );
        assert_eq!(
            NotificationTarget::from_uri("altair://install?id=foo;whoami&source=winget"),
            Some(NotificationTarget::Home)
        );
        assert_eq!(
            NotificationTarget::from_uri("altair://install?id=%40scope%2Fpkg&source=npm"),
            Some(NotificationTarget::App {
                id: "@scope/pkg".to_string(),
                source: Some("npm".to_string()),
            })
        );
        assert_eq!(
            NotificationTarget::from_uri("altair://install?id=ripgrep&source=cargo"),
            Some(NotificationTarget::App {
                id: "ripgrep".to_string(),
                source: Some("cargo".to_string()),
            })
        );
        assert_eq!(
            NotificationTarget::from_uri("altair://install?id=vlc&source=chocolatey"),
            Some(NotificationTarget::App {
                id: "vlc".to_string(),
                source: Some("choco".to_string()),
            })
        );
        // Reject malformed @ IDs (missing scope slash or embedded @)
        assert_eq!(
            NotificationTarget::from_uri("altair://install?id=%40evil&source=npm"),
            Some(NotificationTarget::Home)
        );
        assert_eq!(
            NotificationTarget::from_uri("altair://install?id=foo%40bar&source=npm"),
            Some(NotificationTarget::Home)
        );
    }

    #[test]
    fn parses_all_screen_routes_and_round_trips() {
        for (uri, expected) in [
            ("altair://discover", NotificationTarget::Home),
            ("altair://browse", NotificationTarget::Browse),
            ("altair://packs", NotificationTarget::Packs),
            ("altair://starter-packs/", NotificationTarget::Packs),
            ("altair://library", NotificationTarget::Library),
            ("altair://startup", NotificationTarget::Startup),
            ("altair://startup-apps", NotificationTarget::Startup),
            ("altair://cleaner", NotificationTarget::Cleaner),
            ("altair://debloater", NotificationTarget::Debloater),
            ("altair://recovery", NotificationTarget::Recovery),
            ("altair://updates", NotificationTarget::Updates),
            ("altair://queue", NotificationTarget::Queue),
            ("altair://logs", NotificationTarget::Logs),
            ("altair://settings", NotificationTarget::Settings),
            ("altair://support", NotificationTarget::Support),
            ("altair://about", NotificationTarget::About),
        ] {
            assert_eq!(NotificationTarget::from_uri(uri), Some(expected.clone()));
            assert_eq!(
                NotificationTarget::from_uri(&expected.to_uri()),
                Some(expected)
            );
        }
        assert_eq!(NotificationTarget::Settings.to_wparam(), PENDING_URI_WPARAM);
        assert_eq!(NotificationTarget::Browse.to_wparam(), PENDING_URI_WPARAM);
    }
}
