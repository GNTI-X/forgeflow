## Summary

<!-- What does this PR change and why? Link related issues: Fixes #123 -->

## Type of change

- [ ] Bug fix
- [ ] New feature
- [ ] Agent integration / MCP wiring
- [ ] Documentation / templates
- [ ] Packaging / CI / release
- [ ] Refactor / internal

## Testing

<!-- Commands run and results. Include OS/platform and (if relevant) agent tested. -->

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace --locked`
- [ ] `sh scripts/check-versions.sh` (if version/package files changed)
- [ ] `(cd npm && npm pack --dry-run)` (if npm package changed)
- [ ] Relevant end-to-end check (e.g. `forgeflow init` / `forgeflow connect` / `forgeflow doctor` in a temp project)

## Checklist

- [ ] I have read [CONTRIBUTING.md](CONTRIBUTING.md) and follow the [Code of Conduct](CODE_OF_CONDUCT.md).
- [ ] Managed-block/non-destructive behavior and config preservation are respected.
- [ ] Tests added/updated where practical.
- [ ] Docs (`README.md`) and `CHANGELOG.md` (`[Unreleased]`) updated for user-visible changes.
- [ ] No secrets, tokens, or build artifacts committed.
- [ ] Security implications considered (see [SECURITY.md](SECURITY.md) for private reporting).
