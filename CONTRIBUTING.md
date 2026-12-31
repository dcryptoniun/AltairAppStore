# Contributing to Altair App Store

Thank you for helping build Altair! Every contribution—from curating a great Windows app to fixing UI bugs or improving package backends—helps make Windows software discovery fast, clean, and open source.

## Development Setup

1. Install **Rust** via [rustup](https://rustup.rs/) (edition 2024; the workspace pins the exact toolchain in `rust-toolchain.toml`).
2. Ensure **MSVC Build Tools** and the **Windows 10/11 SDK** are installed.
3. Clone the repository and verify everything builds and passes tests with `Cargo.lock`:

```powershell
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
```

## Code Guidelines

- **Static Typing & Clarity:** Keep functions focused, small, and strongly typed across crate boundaries (`altair-core`, `altair-catalog`, `altair-pm`, `altair-app`).
- **Crate Boundaries:**
  - `altair-core`: Pure domain structs, settings, `.toml` themes, `.toml` bundles (no GUI/WinGet subprocess dependencies).
  - `altair-catalog`: SQLite + FTS5 queries, `source2.msix` parsing, and catalog sync.
  - `altair-pm`: Package manager backends (`WinGet`, `Scoop`, `Chocolatey`, `GitHub Releases`, opt-in global `npm` / `pipx` / `uv tool` / `.NET`), Windows Credential Manager token helpers, Registry ARP detection, and leftover cleanup scanning.
  - `altair-app`: GPUI + `gpui-kit` UI, state wiring, and theming.
- **Formatting & Lints:** Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked` before opening a pull request. Commit `Cargo.lock` only when updating dependencies intentionally.

## Versioning & Changelog Rules

- **Do not change `[workspace.package].version` in `Cargo.toml` in contributor PRs.** Only authorized maintainers (`@dcryptoniun`) may bump the application version, as pushing a version change to `main` triggers an automated GitHub Release. CI automatically rejects unauthorized version-bump PRs.
- **Always check `CHANGELOG.md`:**
  - For any user-facing feature, bug fix, or catalog addition under `crates/` or `assets/`, add a bullet point under `## [Unreleased]` (`Added`, `Changed`, `Fixed`, `Removed`, or `Security`).
  - For internal-only refactors or CI/docs tweaks, a maintainer can apply the `skip-changelog` PR label if no entry is needed.
  - Validate changelog syntax locally before pushing:

```powershell
python .github/scripts/release_helper.py test
python .github/scripts/release_helper.py check
python .github/scripts/release_helper.py notes --if-present
```

## Roles & Permissions

- **Contributors:** May open PRs for features, bug fixes, docs, themes, or catalog entries (keeping `Cargo.toml` version unchanged and adding notes under `## [Unreleased]` in `CHANGELOG.md`, or requesting `skip-changelog` for internal refactors).
- **Maintainers (`maintain` / `admin`):** May review PRs, apply labels (`skip-changelog`, `catalog`, `release`, etc.), and run maintainer release checks.
- **Repository Admin (`@dcryptoniun`, `.github/CODEOWNERS`):** Solely authorized to approve and trigger `[workspace.package].version` bumps and automated Windows GitHub Releases.

### Maintainer Release Checklist

1. Confirm with the project owner/maintainer before bumping the version.
2. Inspect all commits since the previous version tag (`git log v<prev>..HEAD --oneline`) and ensure every notable change is listed under `## [Unreleased]`.
3. Move `## [Unreleased]` items into `## [X.Y.Z] - YYYY-MM-DD` (optionally adding `### Highlights` and `### Contributors` subsections for concise GitHub Release notes generated via `--compact`), keep an empty `## [Unreleased]` header at the top, and update the comparison links at the bottom of `CHANGELOG.md`.
4. Update `[workspace.package].version = "X.Y.Z"` in `Cargo.toml` and verify `python .github/scripts/release_helper.py check --require-version-section`.
5. Push/merge to `main`—`.github/workflows/release.yml` will verify everything, tag `vX.Y.Z`, build release binaries + checksums, and publish the GitHub Release automatically.

## Curating Apps (`dcryptoniun/altair-catalog`)

The curated catalog (apps, categories, Discover collections, and Starter Packs) lives exclusively in [**dcryptoniun/altair-catalog**](https://github.com/dcryptoniun/altair-catalog) — there is no longer a bundled catalog in `AltairAppStore`. Submit new apps and taxonomy updates there so users receive nightly updates without waiting for an app binary release:

1. **Verify Every Package ID & Scope:**
   - **WinGet:** Run `winget show --id <Id> --exact` (case-sensitive!) and confirm the package exists. Also run `winget show --id <Id> --exact --scope user`—only set `no_admin_required = true` / badge `"no-admin"` if a user-scoped installer (or Scoop/portable user install) actually exists.
   - **Scoop:** Always specify the bucket prefix (`extras/<pkg>`, `games/<pkg>`, `main/<pkg>`) and verify the manifest JSON exists in that official bucket.
   - **GitHub Releases:** Provide `owner/repo` cleanly (no `https://` prefix), verify the repo is active and has native Windows `.msi`/`.msix`/`.exe`/`.zip` assets.
2. **Minimum Quality & Safety Bar:**
   - Must come from the **official publisher/upstream source** (no third-party repacks, bundleware/adware installers, or unmaintained/abandonware mirrors).
   - Provide an accurate `https://` homepage, clear summary (`12+` characters), valid category slug(s), and verified trust badges only (`foss`, `portable`, `verified`, `no-telemetry`, `self-updating`, `no-admin`).
3. Add a file under `catalog/apps/<slug>.toml` in `dcryptoniun/altair-catalog` using any active category slug defined in `catalog/categories.toml` (for example `browsers`, `developer`, `media`, `design`, `productivity`, `utilities`, `customization`, `hardware`, `gaming`, `security`, `communication`, `ai`, `cloud`, `education`, `finance`, `foss-gems`, `office-documents`, `backup-sync`). Category, Discover collection, and Starter Pack metadata + translations live in `catalog/{categories,discover_collections,starter_packs}.toml`.
4. Run `python3 scripts/build_catalog.py --check` and `python3 -m unittest discover -s tests` in `dcryptoniun/altair-catalog` to verify TOML schema, taxonomy/collection integrity, URL/identifier rules, and starter pack checks.

## Adding a Built-in Theme (`assets/themes/`)

Drop a `.toml` file in `assets/themes/` following the schema in `altair-midnight.toml` and run `cargo test -p altair-app` to validate all hex color values.

## Translating Altair UI (`assets/locales/`)

Altair uses [Project Fluent](https://projectfluent.org/) (`fluent-bundle`) with `assets/locales/en-US/main.ftl` as the canonical source of truth:

1. Copy `assets/locales/en-US/main.ftl` to `assets/locales/<BCP47-tag>/main.ftl` (e.g., `es-ES`, `de-DE`, `fr-FR`, `pt-BR`, `ja-JP`) or submit requests via the **Translation** issue template. New locales are **auto-discovered** by both Altair and CI tests—no edits to `crates/altair-core/src/i18n.rs` are needed, and pure `.ftl` PRs automatically run fast Linux locale checks (skipping the Windows build and Clippy).
2. Keep every Fluent variable placeholder (`{ $count }`, `{ $version }`, `{ $query }`) intact while translating human-facing strings cleanly. Missing keys fall back automatically to `en-US` at runtime.
3. **Do not edit other languages you don't know just to keep parity at 100%.** Embedded community locales only need to stay at or above a `90%` safety floor in CI—when a PR adds new `en-US` keys, merging it automatically opens/updates a single tracking issue on `main` (`.github/workflows/i18n-parity-issue.yml`) listing the exact missing keys for each locale, and closes it once all reach `100%`. (Aim for `100%` when submitting a brand-new language.)
4. Validate syntax, placeholders, and coverage against `en-US` before opening a PR:

```powershell
python .github/scripts/i18n_check.py --strict
```

5. You can also test translations live without recompiling by dropping `<tag>/main.ftl` inside Altair's data `locales/` folder (**Settings → General → Open Locales Folder** → **Reload Translations**).
6. **(Optional) Catalog taxonomy:** Category, Discover collection, and Starter Pack translations live in [**dcryptoniun/altair-catalog**](https://github.com/dcryptoniun/altair-catalog) (`catalog/categories.toml`, `catalog/discover_collections.toml`, and `catalog/starter_packs.toml`). Add matching `[*.i18n.<tag>]` tables and validate with `python3 scripts/build_catalog.py --check` — catalog translations also earn the 🌐 **Polyglot** stamp.

## Pull Request Process

1. Create a descriptive branch (`feat/...`, `fix/...`, `catalog/...`).
2. Keep PRs focused and include screenshots for UI changes.
3. Use a clear Conventional Commit PR title (`feat(...)`, `fix(...)`, `i18n(...)`, `docs(...)`). **You do not need to edit `CHANGELOG.md`** — release notes and `### Contributors` credits are generated automatically when cutting a release (and `thanks.yml` credits your merged PR right away).

## Contributor Ranks & Stamps

Every merged PR from a community contributor across **`AltairAppStore`**, **`altair-catalog`**, and **`altair-website`** earns a thank-you comment with your Altair crew rank and stamps, and appears live inside **About → Community Contributors** and on [altair.gerstudio.com/contributors](https://altair.gerstudio.com/contributors).

> Bots (e.g. `dependabot[bot]`, `github-actions[bot]`) and maintainers (`@dcryptoniun`) do not receive automated thank-you PR comments.

### Crew Ranks

Your rank is based on your **total merged pull requests** across all three Altair repositories. Embed your badge in your GitHub profile README if you like!

| Rank | Merged PRs | Badge |
| --- | :---: | --- |
| **Stargazer** | 1 | <img src="assets/contributors/ranks/stargazer.svg" width="216" alt="Stargazer badge"> |
| **Navigator** | 3 | <img src="assets/contributors/ranks/navigator.svg" width="216" alt="Navigator badge"> |
| **Pathfinder** | 10 | <img src="assets/contributors/ranks/pathfinder.svg" width="216" alt="Pathfinder badge"> |
| **Pilot** | 25 | <img src="assets/contributors/ranks/pilot.svg" width="216" alt="Pilot badge"> |
| **Commander** | 50 | <img src="assets/contributors/ranks/commander.svg" width="216" alt="Commander badge"> |

### Stamp Collection

You collect each stamp the first time you contribute that kind of work. PR labels, titles, and changed files determine which stamps are awarded:

| Stamp | Earned for |
| --- | --- |
| 📦 **Curator** | Adding a new curated app manifest (`catalog/apps/*.toml` in `dcryptoniun/altair-catalog`) |
| 🌠 **Supernova** | Adding **50+ new apps** in a single merged PR |
| 📋 **Catalog** | Improving an existing listed app, category, Discover collection, or Starter Pack |
| 🌐 **Polyglot** | Adding or improving UI or catalog translations (`assets/locales/`, `i18n` tables) |
| 🔧 **Fixer** | Fixing a bug in Altair (`fix` label or `fix:` PR title) |
| ⚙️ **Builder** | Shipping a new feature in Altair (`feat` label or `feat:` PR title) |
| 🎨 **Stylist** | Working on themes (`assets/themes/`), UI polish, or `altair-website` |
| 🏗️ **Engineer** | Working on packaging, CI workflows, scripts, or CLI tooling |
| 🧭 **Scribe** | Improving documentation (`README.md`, `CONTRIBUTING.md`, guides, `/docs`) |
| 💡 **Spark** | Credited via `Idea by @username` in a merged PR body (awards the stamp & contributor listing without requiring a PR; does not count toward rank) |

