## Summary

<!-- Describe what this PR changes and why. -->

## Type of Change

- [ ] Bug fix
- [ ] New feature
- [ ] Localization / Translation (`assets/locales/`)
- [ ] Catalog sync / schema update (app manifests live in `dcryptoniun/altair-catalog`)
- [ ] Documentation / UI polish
- [ ] Authorized maintainer release / version bump (requires maintainer approval)

## Checklist

- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] `cargo test --workspace` passes
- [ ] `python .github/scripts/i18n_check.py --strict` passes (if adding or editing locales)
- [ ] `python .github/scripts/release_helper.py check` passes
- [ ] Updated `CHANGELOG.md` under `## [Unreleased]` (unless trivial/docs-only)
- [ ] I did **not** modify `[workspace.package].version` in `Cargo.toml` without explicit maintainer authorization
