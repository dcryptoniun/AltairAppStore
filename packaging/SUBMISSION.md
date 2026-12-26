# WinGet, Scoop & Chocolatey Submission & Automation

Once your target release (`v0.7.0+`) is tagged and published on GitHub Releases with `SHA256SUMS.txt`:

## Automated Post-Release Sync (`.github/workflows/release.yml`)
When a new stable release publishes, `security-scan-and-attest` automatically:
1. Runs `python3 .github/scripts/release_helper.py update-manifests` against `SHA256SUMS.txt` and opens a PR (`chore/packaging-vX.Y.Z`) updating `packaging/winget/`, `packaging/scoop/altair.json`, and `packaging/chocolatey/altair-app-store/` in this repository (requires **Allow GitHub Actions to create and approve pull requests** in Repository Settings → Actions → General).
   - `git push` authenticates ephemerally using `GIT_CONFIG_COUNT`/`http.https://github.com/.extraheader` while keeping `persist-credentials: false` on checkout.
   - **Auto-merge setup (optional):** Because PRs created by the default `GITHUB_TOKEN` do **not** trigger `CI` checks, configure a repository secret named `PACKAGING_PR_TOKEN` (a fine-grained PAT or GitHub App token with `Contents: Read and write` + `Pull requests: Read and write` scoped to this repository). When set, the workflow creates the PR with that token and enables `gh pr merge --auto --squash --delete-branch`.
   - Note that the `Protect main` ruleset also enforces `required_approving_review_count: 1` and `require_code_owner_review: true` (`@dcryptoniun`). To merge completely hands-free, add a dedicated GitHub App to the ruleset's bypass list (for admin/automated packaging sync) — otherwise, auto-merge waits cleanly for your 1-click approval and merges automatically after checks pass.
2. Submits the updated `Mayank.Altair` manifest PR to `microsoft/winget-pkgs` via `vedantmgoyal9/winget-releaser` when `secrets.WINGET_TOKEN` (`public_repo` PAT) is configured (currently paused until the initial `microsoft/winget-pkgs` PR merges).
3. Dispatches `dcryptoniun/scoop-bucket`'s Excavator workflow immediately via `repository_dispatch` (`altair-release`) when `secrets.SCOOP_BUCKET_TOKEN` is configured (runs even if the manifest PR step hits an error; `scoop-bucket` also runs daily `checkver`/`autoupdate`).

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
3. **`ScoopInstaller/Extras`:** Use the distinct manifest name **`altair-app-store.json`** because `bucket/altair.json` in `ScoopInstaller/Extras` is already occupied by **Altair GraphQL Client** (`altair-graphql/altair`). Open a **Package Request** issue first (`>= 100` GitHub stars criterion met), then submit `bucket/altair-app-store.json` via PR (comment `/verify` on the PR to run Scoop's automated manifest verifier).

### 3. Chocolatey (`community.chocolatey.org`)
1. Uses the distinct package ID **`altair-app-store`** (to avoid confusion with `altair-graphql`) under `packaging/chocolatey/altair-app-store/`.
2. Pack, test locally, and push from Windows (requires a Chocolatey community account and API key from https://community.chocolatey.org/account):
   ```powershell
   choco pack packaging\chocolatey\altair-app-store\altair-app-store.nuspec --out dist
   choco install altair-app-store --source dist -y
   choco uninstall altair-app-store -y
   choco apikey --key <YOUR_CHOCO_API_KEY> --source https://push.chocolatey.org/
   choco push dist\altair-app-store.0.7.0.nupkg --source https://push.chocolatey.org/
   ```
