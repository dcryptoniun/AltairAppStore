# WinGet & Scoop Submission Checklist

Once your target release (`v0.5.6+`) is tagged and published on GitHub Releases with `SHA256SUMS.txt`:

## 1. WinGet (`microsoft/winget-pkgs`)
1. Replace `REPLACE_WITH_SETUP_EXE_SHA256` and `REPLACE_WITH_PORTABLE_ZIP_SHA256` in `packaging/winget/Mayank.Altair.installer.yaml` with the SHA-256 digests from `SHA256SUMS.txt`.
2. Validate locally:
   ```powershell
   winget validate --manifest packaging\winget\
   ```
3. Submit to `microsoft/winget-pkgs` via `wingetcreate submit packaging\winget\` (or PR placing files under `manifests/m/Mayank/Altair/0.5.6/`).
   - Users will then be able to install via `winget install Mayank.Altair`.

## 2. Scoop (`dcryptoniun/scoop-bucket` & `ScoopInstaller/Extras`)
1. Update `"hash"` in `packaging/scoop/altair.json` with the `altair-v0.5.6-windows-x64-portable.zip` SHA-256 from `SHA256SUMS.txt`.
2. Publish immediately to your personal bucket (`dcryptoniun/scoop-bucket` under `bucket/altair.json`):
   ```powershell
   scoop bucket add dcryptoniun https://github.com/dcryptoniun/scoop-bucket
   scoop install dcryptoniun/altair
   ```
3. Once `dcryptoniun/AltairAppStore` reaches `ScoopInstaller/Extras` notability criteria (`>= 100` GitHub stars and/or `>= 50` forks), open a **Package Request** issue in `ScoopInstaller/Extras` first and then submit `bucket/altair.json` via PR.
