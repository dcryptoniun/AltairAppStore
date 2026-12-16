use anyhow::Result;

const TARGET_RELEASE: &str = "AltairAppStore:github_pat";
const TARGET_DEV: &str = "AltairAppStoreDev:github_pat";
const CRED_USERNAME: &str = "github-api-pat";

fn target_name() -> &'static str {
    if altair_core::is_debug_build() {
        TARGET_DEV
    } else {
        TARGET_RELEASE
    }
}

/// Returns a redacted preview of a token (e.g., `ghp_••••abcd`) without exposing secrets.
pub fn mask_token_preview(token: &str) -> String {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_string();
    }
    let prefix: String = chars.iter().take(4).collect();
    let suffix: String = chars.iter().skip(chars.len() - 4).collect();
    format!("{prefix}••••{suffix}")
}

/// Returns `true` when an optional GitHub Personal Access Token is saved in Credential Manager.
pub fn has_github_token() -> bool {
    load_github_token().is_some()
}

/// Loads the optional GitHub PAT from Windows Credential Manager for the active build profile.
pub fn load_github_token() -> Option<String> {
    load_secret_for_target(target_name())
}

/// Saves an optional read-only GitHub PAT into Windows Credential Manager (never `settings.toml`).
pub fn save_github_token(token: &str) -> Result<()> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return Err(anyhow::anyhow!("GitHub token cannot be empty"));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(anyhow::anyhow!("GitHub token contains invalid characters"));
    }
    save_secret_for_target(target_name(), trimmed)
}

/// Removes any saved GitHub PAT from Windows Credential Manager.
pub fn clear_github_token() -> Result<()> {
    clear_secret_for_target(target_name())
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn load_secret_for_target(target: &str) -> Option<String> {
    use windows::Win32::Security::Credentials::{
        CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW,
    };
    use windows::core::PCWSTR;

    let target_w = to_wide_null(target);
    let mut cred_ptr: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: `target_w` is null-terminated UTF-16 and `cred_ptr` is freed via `CredFree`.
    let ok = unsafe {
        CredReadW(
            PCWSTR::from_raw(target_w.as_ptr()),
            CRED_TYPE_GENERIC,
            Some(0),
            &mut cred_ptr,
        )
    };
    if ok.is_err() || cred_ptr.is_null() {
        return None;
    }
    // SAFETY: `cred_ptr` was populated by `CredReadW` and remains valid until `CredFree`.
    unsafe {
        let cred = &*cred_ptr;
        let out = if !cred.CredentialBlob.is_null() && cred.CredentialBlobSize > 0 {
            let bytes =
                std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize);
            String::from_utf8(bytes.to_vec())
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        } else {
            None
        };
        CredFree(cred_ptr.cast());
        out
    }
}

#[cfg(not(windows))]
fn load_secret_for_target(_target: &str) -> Option<String> {
    None
}

#[cfg(windows)]
fn save_secret_for_target(target: &str, secret: &str) -> Result<()> {
    use windows::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredWriteW,
    };
    use windows::core::PWSTR;

    let mut target_w = to_wide_null(target);
    let mut user_w = to_wide_null(CRED_USERNAME);
    let mut blob = secret.as_bytes().to_vec();
    if blob.len() > 2048 {
        return Err(anyhow::anyhow!("GitHub token exceeds maximum length"));
    }

    let cred = CREDENTIALW {
        Flags: windows::Win32::Security::Credentials::CRED_FLAGS(0),
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR::from_raw(target_w.as_mut_ptr()),
        Comment: PWSTR::null(),
        LastWritten: Default::default(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: std::ptr::null_mut(),
        TargetAlias: PWSTR::null(),
        UserName: PWSTR::from_raw(user_w.as_mut_ptr()),
    };

    // SAFETY: All pointers in `CREDENTIALW` remain valid for the duration of `CredWriteW`.
    unsafe { CredWriteW(&cred, 0) }
        .map_err(|e| anyhow::anyhow!("Failed to save token to Windows Credential Manager: {e}"))?;
    Ok(())
}

#[cfg(not(windows))]
fn save_secret_for_target(_target: &str, _secret: &str) -> Result<()> {
    Err(anyhow::anyhow!(
        "Credential Manager storage is only supported on Windows"
    ))
}

#[cfg(windows)]
fn clear_secret_for_target(target: &str) -> Result<()> {
    use windows::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredDeleteW};
    use windows::core::PCWSTR;

    let target_w = to_wide_null(target);
    // SAFETY: `target_w` is valid null-terminated UTF-16. Ignore "element not found".
    if let Err(err) = unsafe {
        CredDeleteW(
            PCWSTR::from_raw(target_w.as_ptr()),
            CRED_TYPE_GENERIC,
            Some(0),
        )
    } {
        let code = err.code().0 as u32;
        // ERROR_NOT_FOUND (0x80070490)
        if code != 0x8007_0490 {
            return Err(anyhow::anyhow!(
                "Failed to clear token from Windows Credential Manager: {err}"
            ));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn clear_secret_for_target(_target: &str) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_token_without_leaking_middle() {
        assert_eq!(mask_token_preview(""), "");
        assert_eq!(mask_token_preview("short"), "••••••••");
        assert_eq!(
            mask_token_preview("github_pat_11ABCDEF1234"),
            "gith••••1234"
        );
    }

    #[test]
    fn rejects_empty_or_control_char_tokens() {
        assert!(save_github_token("   ").is_err());
        assert!(save_github_token("ghp_abc\ndef").is_err());
    }
}
