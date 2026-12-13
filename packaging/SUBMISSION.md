# WinGet & Scoop Submission & Automation

Once your target release (`v0.5.6+`) is tagged and published on GitHub Releases with `SHA256SUMS.txt`:

## Automated Post-Release Sync (`.github/workflows/release.yml`)
When a new stable release publishes, `security-scan-and-attest` automatically:
1. Runs `python3 .github/scripts/release_helper.py update-manifests` against `SHA256SUMS.txt` and opens a PR (`chore/packaging-vX.Y.Z`) updating `packaging/winget/` and `packaging/scoop/altair.json` in this repository (requires **Allow GitHub Actions to create and approve pull requests** in Repository Settings → Actions → General).
2. Submits the updated `Mayank.Altair` manifest PR to `microsoft/winget-pkgs` via `vedantmgoyal9/winget-releaser` when `secrets.WINGET_TOKEN` (`public_repo` PAT) is configured.
3. Dispatches `dcryptoniun/scoop-bucket`'s Excavator workflow immediately via `repository_dispatch` (`altair-release`) when `secrets.SCOOP_BUCKET_TOKEN` is configured (and `scoop-bucket` also runs scheduled `excavator` checks daily via `checkver`/`autoupdate`).

## Manual Fallback / First-Time Submission

### 1. WinGet (`microsoft/winget-pkgs`)
1. Populate `packaging/winget/Mayank.Altair.installer.yaml` from `SHA256SUMS.txt` (`python .github/scripts/release_helper.py update-manifests --sums SHA256SUMS.txt`).
2. Validate locally:
   ```powershell
   winget validate --manifest packaging\winget\
   ```
3. Submit to `microsoft/winget-pkgs` via `wingetcreate submit packaging\winget\` (or PR placing files under `manifests/m/Mayank/Altair/<version>/`).
   - Users will then be able to install via `winget install Mayank.Altair`.

### 2. Scoop (`dcryptoniun/scoop-bucket` & `ScoopInstaller/Extras`)
1. `packaging/scoop/altair.json` is kept up to date by `update-manifests`.
2. Publish immediately via your personal bucket (`dcryptoniun/scoop-bucket` under `bucket/altair.json`):
   ```powershell
   scoop bucket add dcryptoniun https://github.com/dcryptoniun/scoop-bucket
   scoop install dcryptoniun/altair
   ```
3. Once `dcryptoniun/AltairAppStore` reaches `ScoopInstaller/Extras` notability criteria (`>= 100` GitHub stars and/or `>= 50` forks), open a **Package Request** issue in `ScoopInstaller/Extras` first and then submit `bucket/altair.json` via PR.
