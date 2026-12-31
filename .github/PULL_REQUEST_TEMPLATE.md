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

- [ ] `cargo fmt --all -- --check` passes *(if changing Rust code)*
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes *(if changing Rust code)*
- [ ] `cargo test --workspace` passes *(if changing Rust code; `.ftl`-only PRs run fast Linux `altair-core` locale tests in CI)*
- [ ] `python .github/scripts/i18n_check.py --strict` passes (if adding or editing locales — new `assets/locales/<tag>/main.ftl` files are auto-discovered, no `i18n.rs` edit needed)
- [ ] *(Optional)* Updated matching taxonomy translations in [dcryptoniun/altair-catalog](https://github.com/dcryptoniun/altair-catalog) (`catalog/{categories,discover_collections,starter_packs}.toml`) if adding a new locale
- [ ] `python .github/scripts/release_helper.py check` passes
- [ ] PR title uses a clear Conventional Commit prefix (e.g. `feat:`, `fix:`, `refactor:`, `docs:`, `chore:`) — **no need to edit `CHANGELOG.md`** (notes & contributor credits are generated at release time!)
- [ ] I did **not** modify `[workspace.package].version` in `Cargo.toml` without explicit maintainer authorization
