# Agent rules

- Always use period and comma instead of semicolon. This applies to every user-facing and agent-facing instructions, including comments.
- Do not write comments or descriptions inside the code that are more than one(1) line unless absolutely necessary and user agreed.

## Documentation layout

- Root front pages: [README.md](README.md), [README.ja.md](README.ja.md), [README.zh-CN.md](README.zh-CN.md).
- Detailed reference docs: [docs/plugins.md](docs/plugins.md), [docs/desktop.md](docs/desktop.md), [docs/dashboard.md](docs/dashboard.md), [docs/development.md](docs/development.md).
- Keep [desktop/sdk/README.md](desktop/sdk/README.md) in place for `npm pack` and keep `plugins/skills/rdsh-docs/` intact for `plugins/install-skills.sh` and `dashboard/test/rdsh-docs-skill.test.mjs`.

## Local checks before pushing

- Check toolchain and hooks: `sh scripts/dev-setup.sh --check`.
- Run CI-matched checks for changed areas: `sh scripts/check.sh`.
- Check merge conflicts and open PR overlap: `sh scripts/check-conflicts.sh --open-prs`.
- Run CLI regression tests: `sh tests/regress.sh`.

## Cross-file invariants

- Keep [src/plugin_catalog.json](src/plugin_catalog.json) and [plugins/install.sh](plugins/install.sh) aligned (`node --test tests/plugin-catalog.test.mjs`).
- Keep `AUDITED_ADAPTERS` in [src/tool_security.rs](src/tool_security.rs), `adapters` in [security/preload.mjs](security/preload.mjs), and the allowlist in [SECURITY.md](SECURITY.md) aligned (`python3 -m unittest tests/test_release_audit_contracts.py`).
- Keep `dashboard/adapter-catalog.mjs` aligned with [docs/dashboard.md](docs/dashboard.md) and `FEATURES` in [src/rdsh_config.rs](src/rdsh_config.rs) aligned with [docs/plugins.md](docs/plugins.md).
- Never hand-edit SHA-256 rows in `release-digests.tsv`, `release-digests-windows.tsv`, `release-plugins-digests.tsv`, or `packaging/`. Update them with `scripts/pin-release-digests.py` and `scripts/update-packaging-manifests.py`.

## Workspace hygiene

- Respect `CARGO_TARGET_DIR` and `TMPDIR` when building or running tests.
- Never commit local runtime or state directories such as `~/.local/share/rdsh/`.
