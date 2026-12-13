# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in **Altair App Store** (for example, installer verification issues, command injection in package manager wrappers, or unsafe leftover path deletion), please **do not open a public issue**.

Instead, please report it privately via [GitHub Security Advisories](https://github.com/dcryptoniun/AltairAppStore/security/advisories/new) or contact `@dcryptoniun` directly.

Please include:
- Steps to reproduce the issue
- Affected version (`Altair vX.Y.Z`) and Windows version
- Potential impact and any suggested remediation

We will acknowledge receipt promptly and coordinate a fix before public disclosure.

## Built-In Security Guarantees (v0.5.1+)

- **Fail-Closed Self-Updater Verification:** Altair refuses to apply self-updates if `SHA256SUMS.txt` is unavailable, malformed, or lacks a matching 64-character SHA-256 digest for the selected asset. Downloads and redirects are restricted to trusted GitHub release hosts (`github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`), verified against expected byte sizes, and guarded against Zip Slip (`enclosed_name()`) during portable archive extraction.
- **HTTPS + Verified Catalog Sync:** Remote `altair-catalog` sync strictly enforces `https://` URLs (outside unit tests), bounded streaming/decompression sizes, mandatory SHA-256 verification, read-only SQLite `PRAGMA integrity_check` + schema validation, stale WAL/SHM cleanup, and recoverable `.bak` rollback before committing changes.
- **Command & Flag Injection Guards:** Package identifiers, versions, and buckets are validated before invoking `winget`, `scoop`, `choco`, or elevated PowerShell batches, rejecting leading `-`/`/` flag arguments and shell metacharacters. Scoop resolves `scoop.ps1` directly under `pwsh.exe` / `powershell.exe` when present instead of `cmd /C` shell interpolation.
- **Standard-User UI & In-House UAC Scope Isolation:** The GPUI desktop shell runs unprivileged by default and batches admin-required Machine-scope/Chocolatey operations via single-shot UAC elevation (`auto_elevate_admin_packages`) using the native Rust `altair-elevator.exe` binary (`ShellExecuteExW("runas")`) with a strict package-manager program allowlist—without elevating the main GUI process or invoking PowerShell UAC prompts. Standard user-scoped **Scoop** operations strictly report `requires_elevation() == false` and are never routed into UAC elevation batches. Notification protocol handlers (`altair://` / `altair-dev://`) register only under `HKCU\Software\Classes` and execute only built-in window/screen focus routing.
- **Release Antivirus, VirusTotal & SLSA Build Provenance (v0.5.4+):** CI runs `cargo-audit` against `Cargo.lock` advisories, and `.github/workflows/release.yml` runs ClamAV scans, VirusTotal API v3 artifact scans (appending detection summaries onto GitHub Releases), and GitHub Build Provenance Attestations (`actions/attest`) across published Windows `.exe` / `.zip` binaries. Because releases are currently unsigned prior to Authenticode code signing, newly built Rust / Inno Setup binaries can trigger SmartScreen warnings or minor ML heuristic false positives; users can verify `SHA256SUMS.txt` and `gh attestation verify <file> --repo dcryptoniun/AltairAppStore` prior to running.
- **Installer SHA-256 Transparency & Scoped Shortcut Guards:** App Detail surfaces published installer SHA-256 checksums (`winget show` manifests and GitHub Release `SHA256SUMS.txt` / `.sha256` assets) and leaves WinGet hash verification enabled by default unless the user explicitly enables `skip_hash_check`. Desktop and Start Menu shortcut suppression (`shortcuts_guard.rs`) snapshots shortcut directories strictly around active operations and removes only newly created `.lnk`/`.url` files created during that install. Custom tool executable overrides (`ToolCustomPaths`) are explicitly user-configured local paths.
