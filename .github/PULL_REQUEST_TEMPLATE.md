## Summary

<!-- Describe what this PR changes and why. -->

## Type of Change

- [ ] Bug fix
- [ ] New feature
- [ ] Catalog curation (`assets/catalog/curated.toml`)
- [ ] Documentation / UI polish
- [ ] Authorized maintainer release / version bump (requires maintainer approval)

## Checklist

- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] `cargo test --workspace` passes
- [ ] `python .github/scripts/release_helper.py check` passes
- [ ] Updated `CHANGELOG.md` under `## [Unreleased]` (unless trivial/docs-only)
- [ ] I did **not** modify `[workspace.package].version` in `Cargo.toml` without explicit maintainer authorization
