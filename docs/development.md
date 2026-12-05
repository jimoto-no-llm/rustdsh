# Development, testing, and release tools

This page documents contributor setup, test suites, native compaction tests, browser E2E suites, icon generation, packaging manifests, and local evaluation tools.

## Environment setup and PR checks

Run [scripts/dev-setup.sh](../scripts/dev-setup.sh) to inspect local tool versions (`git >= 2.38`, Rust `>= 1.85` with `rustfmt` and `clippy`, `node >= 22`, `npm`, `python3 >= 3.11`, and `zstd`, `gh`, `shellcheck` when installed), configure local `.githooks`, and optionally install `dashboard/node_modules`:

```sh
sh scripts/dev-setup.sh --check
sh scripts/dev-setup.sh --with-node-deps
```

Run [scripts/check.sh](../scripts/check.sh) for CI-equivalent local verification and [scripts/check-conflicts.sh](../scripts/check-conflicts.sh) before pushing:

```sh
sh scripts/check.sh            # checks for files changed vs origin/main
sh scripts/check.sh quick      # cargo fmt, clippy -D warnings, cargo test
sh scripts/check.sh full       # full matrix using release builds
sh scripts/check.sh --list     # list checks without running them
sh scripts/check-conflicts.sh --open-prs
```

## Rust builds, unit tests, and regression tests

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --release
cargo test --release --example benchmark_extended
cargo test --release --example benchmark_models
node --test tests/plugin-catalog.test.mjs
sh tests/regress.sh
tests/install-isolated.sh --source local
```

## Native compaction library (`src/native_compaction/`, `crates/native-compaction/`)

`native_compaction` provides I/O-free compaction helpers (thresholds, cut selection, break-even cost, capability tables, and audit records) shared with [Cargo.toml](../Cargo.toml) (`[lib]`) and [crates/native-compaction/Cargo.toml](../crates/native-compaction/Cargo.toml):

```sh
cargo test --locked --lib
cargo test --locked --manifest-path crates/native-compaction/Cargo.toml
```

## Browser, Discord, and TTY E2E tests (`tests/e2e/`)

Build the release binary first, install dependencies in `tests/e2e/`, and point `RDSH_E2E_BIN` at `./target/release/rdsh`:

```sh
cargo build --release
npm ci --prefix tests/e2e
RDSH_E2E_BIN=./target/release/rdsh npm test --prefix tests/e2e
```

Targeted scripts in [tests/e2e/package.json](../tests/e2e/package.json):

- `test:harness` (`harness-settings.mjs`, requires `RDSH_HARNESS_BIN`)
- `test:language` (`harness-language.mjs`)
- `test:answer-guard` (`answer-guard-native.mjs`, requires `RDSH_NATIVE_MODULES`)
- `test:translation` (`translation-native.mjs`, requires `RDSH_NATIVE_MODULES`)
- `test:muse` (`muse-subscription.mjs`)
- `test:review` (`review-evidence.mjs`)
- `test:updates` (`update-banner.mjs`)
- `test:timeline` (`causal-timeline.mjs`)

Additional Node, Discord, and TTY test runners:

```sh
node --test tests/discord-presence.test.mjs tests/settings-client.test.mjs tests/plugin-security.test.mjs
RDSH_NATIVE_MODULES=/path/to/original/dsh/node_modules node tests/e2e/discord-native.mjs
node tests/e2e/discord-wsl.mjs
RDSH_NATIVE_MODULES=/path/to/original/dsh/node_modules node tests/e2e/discord-live.mjs --hold-seconds 60
python3 tests/e2e/cli-tty.py
```

Common E2E environment variables: `DSH_HOME`, `RDSH_E2E_BIN`, `RDSH_HARNESS_BIN`, `RDSH_NATIVE_MODULES`, `RDSH_CHROME_PATH`, `RDSH_PLAYWRIGHT_MODULE`, `RDSH_E2E_LANGUAGE`, `RDSH_E2E_OUTPUT`, `RDSH_E2E_RECORD_VIDEO`, `RDSH_LANGUAGE_BASELINE_CLIENT`, `RDSH_OUTCOMES_BASELINE`, `RDSH_OUTCOMES_OUTPUT`, `RDSH_OUTCOME_LANGUAGES_OUTPUT`, `RDSH_OUTCOME_RECORD_FLOW`, `RDSH_PREVIEW_BASELINE_APP`, `RDSH_PREVIEW_OUTPUT`, `RDSH_TIMELINE_BASELINE_APP`, `RDSH_TIMELINE_BASELINE_HTML`, `RDSH_TIMELINE_E2E_OUTPUT`, and `RDSH_UPDATE_BASELINE_CLIENT`.

On Windows, run `tests/e2e/cli-tty-windows.ps1` for TTY setup prompt checks.

## Application icons (`assets/`)

[scripts/generate-icons.py](../scripts/generate-icons.py) generates `assets/icon-256.png` and `assets/icon.ico` (with a PNG-compressed 256px entry and smaller DIB entries) from `assets/icon.png` using ImageMagick `convert`:

```sh
python3 scripts/generate-icons.py
python3 -m unittest discover -s tests -p 'test_icon_generation.py'
```

## Packaging and release manifests (`packaging/`, `scripts/`)

Release preparation, digest pinning, and package manager manifest updates run deterministically from checked-in registries:

```sh
python3 scripts/prepare-release.py vX.Y.Z
python3 scripts/pin-release-digests.py vX.Y.Z
python3 scripts/update-packaging-manifests.py --version vX.Y.Z
python3 scripts/update-packaging-manifests.py --check
python3 -m unittest discover -s tests -p 'test_release_*.py'
```

The manifest generator (`scripts/update-packaging-manifests.py`) regenerates [packaging/homebrew/rdsh.rb](../packaging/homebrew/rdsh.rb), [packaging/scoop/rdsh.json](../packaging/scoop/rdsh.json), and the three manifests in `packaging/winget/` from `release-digests.tsv`, `release-digests-windows.tsv`, and `CHANGELOG.md`.

## Compaction evaluation (`tools/compaction-eval/`)

Offline prompt and threshold evaluation harness against `rdsh-compaction.json`:

```sh
cd tools/compaction-eval
cp eval.example.json eval.json
node cli.mjs check --config eval.json
node cli.mjs run --config eval.json [--retry-interrupted]
node cli.mjs status --config eval.json
RDSH_BIN=/path/to/rdsh RDSH_DSH_RUNTIME=/path/to/runtime npm test
```

## Responses API emulator (`tools/responses-emulator/`)

Local loopback emulator implementing `/responses`, `/responses/compact`, and Anthropic `/messages` endpoints over an OpenAI-compatible Chat Completions upstream (8 MiB body limit, default compaction trigger `50000` tokens):

```sh
cd tools/responses-emulator
EMULATOR_UPSTREAM_KEY=your-key node server.mjs --upstream http://127.0.0.1:8000/v1 --model your-model [--port N] [--min-trigger N]
npm test
```
