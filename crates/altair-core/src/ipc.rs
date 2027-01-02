//! Versioned JSON protocol types and pure validators for CLI ↔ GUI Named Pipe IPC (`ControlPipe`).
//!
//! Kept strictly free of OS/Win32/GUI/network dependencies so protocol rules are unit-tested
//! on both Linux and Windows CI runners.

use crate::models::{PackageSourceKind, QueueTask, QueueTaskKind, QueueTaskStatus};
use serde::{Deserialize, Serialize};

/// Current wire protocol version for `ControlPipe` messages.
pub const IPC_PROTOCOL_VERSION: u32 = 1;

/// Maximum accepted UTF-8 JSON request payload length in bytes.
pub const MAX_IPC_REQUEST_BYTES: usize = 4096;

/// Maximum accepted UTF-8 JSON response payload length in bytes.
pub const MAX_IPC_RESPONSE_BYTES: usize = 65_536;

/// Maximum accepted package identifier or version string length in IPC payloads.
pub const MAX_IPC_FIELD_BYTES: usize = 256;

/// Returns the profile-scoped Windows Named Pipe path used for bidirectional CLI ↔ GUI RPC.
///
/// Strictly separated from `UriPipe` so untrusted browser `altair://` protocol launches can
/// never send control/install JSON commands.
pub const fn control_pipe_name(debug_profile: bool) -> &'static str {
    if debug_profile {
        r"\\.\pipe\AltairAppStoreDev_ControlPipe"
    } else {
        r"\\.\pipe\AltairAppStore_ControlPipe"
    }
}

/// Versioned request envelope sent from `altair-cli` to the running GUI over `ControlPipe`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IpcRequest {
    pub v: u32,
    pub command: IpcCommand,
}

impl IpcRequest {
    pub const fn new(command: IpcCommand) -> Self {
        Self {
            v: IPC_PROTOCOL_VERSION,
            command,
        }
    }
}

/// Control commands supported over `ControlPipe`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub enum IpcCommand {
    Ping,
    Status,
    ListQueue,
    Install {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<PackageSourceKind>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<String>,
        #[serde(default)]
        focus: bool,
    },
    UpdateAll {
        #[serde(default)]
        focus: bool,
    },
    RefreshInventory {
        #[serde(default)]
        check_updates: bool,
    },
    PauseQueue,
    ResumeQueue,
    CancelTask {
        task_id: u64,
    },
}

/// Compact serializable summary of a [`QueueTask`] returned by `list-queue`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QueueTaskSummary {
    pub id: u64,
    pub app_slug: Option<String>,
    pub app_name: String,
    pub package_id: String,
    pub source: PackageSourceKind,
    pub kind: QueueTaskKind,
    pub status: QueueTaskStatus,
    pub cancelling: bool,
    pub progress: f32,
    pub error: Option<String>,
}

impl From<&QueueTask> for QueueTaskSummary {
    fn from(t: &QueueTask) -> Self {
        Self {
            id: t.id,
            app_slug: t.app_slug.clone(),
            app_name: t.app_name.clone(),
            package_id: t.package_id.clone(),
            source: t.source,
            kind: t.kind,
            status: t.status,
            cancelling: t.cancelling,
            progress: t.progress,
            error: t.error.clone(),
        }
    }
}

/// Response envelope returned from the GUI over `ControlPipe`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum IpcResponse {
    Ok {
        message: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task_id: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        already_queued: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        data: Option<serde_json::Value>,
    },
    Error {
        code: IpcErrorCode,
        message: String,
    },
}

impl IpcResponse {
    pub fn ok(message: impl Into<String>) -> Self {
        Self::Ok {
            message: message.into(),
            task_id: None,
            already_queued: None,
            data: None,
        }
    }

    pub fn ok_with_data(message: impl Into<String>, data: serde_json::Value) -> Self {
        Self::Ok {
            message: message.into(),
            task_id: None,
            already_queued: None,
            data: Some(data),
        }
    }

    pub fn error(code: IpcErrorCode, message: impl Into<String>) -> Self {
        Self::Error {
            code,
            message: message.into(),
        }
    }
}

/// Typed error codes returned inside [`IpcResponse::Error`].
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum IpcErrorCode {
    ProtocolMismatch,
    InvalidRequest,
    Offline,
    NotFound,
    Conflict,
    Timeout,
    Internal,
}

impl IpcErrorCode {
    /// Maps an IPC error code to the matching Altair CLI exit code.
    pub const fn to_cli_exit_code(self) -> i32 {
        match self {
            Self::ProtocolMismatch | Self::InvalidRequest => 2,
            Self::NotFound => 3,
            Self::Offline | Self::Conflict | Self::Timeout | Self::Internal => 1,
        }
    }
}

fn validate_ipc_text_field(raw: &str, label: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(format!("{label} cannot be empty"));
    }
    if trimmed.len() > MAX_IPC_FIELD_BYTES {
        return Err(format!("{label} exceeds {MAX_IPC_FIELD_BYTES} bytes"));
    }
    if trimmed.chars().any(|c| c == '\0' || c.is_control()) {
        return Err(format!("{label} contains invalid control characters"));
    }
    Ok(trimmed.to_string())
}

/// Validates and normalizes an incoming [`IpcCommand`].
pub fn validate_ipc_command(cmd: IpcCommand) -> Result<IpcCommand, (IpcErrorCode, String)> {
    match cmd {
        IpcCommand::Install {
            id,
            source,
            version,
            focus,
        } => {
            let clean_id = validate_ipc_text_field(&id, "package id")
                .map_err(|e| (IpcErrorCode::InvalidRequest, e))?;
            let clean_version = match version {
                Some(v) => Some(
                    validate_ipc_text_field(&v, "version")
                        .map_err(|e| (IpcErrorCode::InvalidRequest, e))?,
                ),
                None => None,
            };
            Ok(IpcCommand::Install {
                id: clean_id,
                source,
                version: clean_version,
                focus,
            })
        }
        IpcCommand::CancelTask { task_id: 0 } => Err((
            IpcErrorCode::InvalidRequest,
            "task_id must be greater than 0".to_string(),
        )),
        other => Ok(other),
    }
}

/// Parses and validates a raw UTF-8 JSON `ControlPipe` request payload.
pub fn parse_and_validate_ipc_request(bytes: &[u8]) -> Result<IpcRequest, (IpcErrorCode, String)> {
    if bytes.is_empty() {
        return Err((
            IpcErrorCode::InvalidRequest,
            "Empty IPC request payload".to_string(),
        ));
    }
    if bytes.len() > MAX_IPC_REQUEST_BYTES {
        return Err((
            IpcErrorCode::InvalidRequest,
            format!("IPC request exceeds {MAX_IPC_REQUEST_BYTES} bytes"),
        ));
    }
    if bytes.contains(&0) {
        return Err((
            IpcErrorCode::InvalidRequest,
            "IPC request contains NUL byte".to_string(),
        ));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| {
        (
            IpcErrorCode::InvalidRequest,
            "IPC request is not valid UTF-8".to_string(),
        )
    })?;
    let req: IpcRequest = serde_json::from_str(text).map_err(|err| {
        (
            IpcErrorCode::InvalidRequest,
            format!("Malformed IPC JSON: {err}"),
        )
    })?;
    if req.v != IPC_PROTOCOL_VERSION {
        return Err((
            IpcErrorCode::ProtocolMismatch,
            format!(
                "Unsupported IPC protocol version {} (expected {IPC_PROTOCOL_VERSION})",
                req.v
            ),
        ));
    }
    let command = validate_ipc_command(req.command)?;
    Ok(IpcRequest { v: req.v, command })
}

/// Serializes an [`IpcResponse`] safely within [`MAX_IPC_RESPONSE_BYTES`].
pub fn encode_ipc_response(resp: &IpcResponse) -> Vec<u8> {
    if let Ok(bytes) = serde_json::to_vec(resp)
        && bytes.len() <= MAX_IPC_RESPONSE_BYTES
    {
        return bytes;
    }
    let fallback = IpcResponse::error(
        IpcErrorCode::Internal,
        format!("IPC response exceeded {MAX_IPC_RESPONSE_BYTES} bytes"),
    );
    serde_json::to_vec(&fallback).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn control_pipe_names_are_profile_disjoint() {
        assert_ne!(control_pipe_name(true), control_pipe_name(false));
        assert!(control_pipe_name(false).contains("ControlPipe"));
        assert!(!control_pipe_name(false).contains("UriPipe"));
    }

    #[test]
    fn request_and_response_roundtrip_and_validation() {
        let req = IpcRequest::new(IpcCommand::Install {
            id: "  vlc  ".to_string(),
            source: Some(PackageSourceKind::Winget),
            version: Some("3.0.21".to_string()),
            focus: true,
        });
        let raw = serde_json::to_vec(&req).unwrap();
        let parsed = parse_and_validate_ipc_request(&raw).unwrap();
        assert_eq!(
            parsed.command,
            IpcCommand::Install {
                id: "vlc".to_string(),
                source: Some(PackageSourceKind::Winget),
                version: Some("3.0.21".to_string()),
                focus: true,
            }
        );

        let resp = IpcResponse::Ok {
            message: "Queued VLC".into(),
            task_id: Some(42),
            already_queued: Some(false),
            data: None,
        };
        let encoded = encode_ipc_response(&resp);
        let decoded: IpcResponse = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(decoded, resp);
    }

    #[test]
    fn rejects_invalid_version_size_nul_and_control_chars() {
        let bad_ver = serde_json::to_vec(&IpcRequest {
            v: 99,
            command: IpcCommand::Ping,
        })
        .unwrap();
        assert_eq!(
            parse_and_validate_ipc_request(&bad_ver).unwrap_err().0,
            IpcErrorCode::ProtocolMismatch
        );

        let huge = vec![b' '; MAX_IPC_REQUEST_BYTES + 1];
        assert_eq!(
            parse_and_validate_ipc_request(&huge).unwrap_err().0,
            IpcErrorCode::InvalidRequest
        );

        assert_eq!(
            parse_and_validate_ipc_request(b"{\"v\":1,\"command\":{\"op\":\"ping\"}}\0")
                .unwrap_err()
                .0,
            IpcErrorCode::InvalidRequest
        );

        let bad_id = serde_json::to_vec(&IpcRequest::new(IpcCommand::Install {
            id: "vlc\nmalicious".into(),
            source: None,
            version: None,
            focus: false,
        }))
        .unwrap();
        assert_eq!(
            parse_and_validate_ipc_request(&bad_id).unwrap_err().0,
            IpcErrorCode::InvalidRequest
        );

        let zero_task =
            serde_json::to_vec(&IpcRequest::new(IpcCommand::CancelTask { task_id: 0 })).unwrap();
        assert_eq!(
            parse_and_validate_ipc_request(&zero_task).unwrap_err().0,
            IpcErrorCode::InvalidRequest
        );
    }

    #[test]
    fn queue_task_summary_preserves_fields() {
        let now = Utc::now();
        let task = QueueTask {
            id: 7,
            app_slug: Some("vlc".into()),
            app_name: "VLC media player".into(),
            package_id: "VideoLAN.VLC".into(),
            source: PackageSourceKind::Winget,
            kind: QueueTaskKind::Install,
            status: QueueTaskStatus::Downloading,
            cancelling: false,
            progress: 0.45,
            speed_mbps: Some(12.3),
            previous_version: None,
            target_version: None,
            logs: vec!["line".into()],
            error: None,
            created_at: now,
            finished_at: None,
        };
        let summary = QueueTaskSummary::from(&task);
        assert_eq!(summary.id, 7);
        assert_eq!(summary.app_slug.as_deref(), Some("vlc"));
        assert_eq!(summary.status, QueueTaskStatus::Downloading);
        assert_eq!(summary.progress, 0.45);
    }
}
