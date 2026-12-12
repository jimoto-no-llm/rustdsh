# Development, testing, and release tools

Run these commands from the repository root unless a section changes directories.
See the [development guide](DEVELOPMENT.md) for the branch and pull request workflow.
For component-specific commands, see [plugins](plugins.md), [desktop apps](desktop.md) and [the dashboard](dashboard.md).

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

Use [the release procedure](RELEASING.md) for version changes, publication and digest pinning.
To check the existing manifests without updating them, run

```sh
python3 scripts/update-packaging-manifests.py --check
python3 -m unittest discover -s tests -p 'test_release_*.py'
```

The manifest generator (`scripts/update-packaging-manifests.py`) regenerates [packaging/homebrew/rdsh.rb](../packaging/homebrew/rdsh.rb), [packaging/scoop/rdsh.json](../packaging/scoop/rdsh.json), and the three manifests in `packaging/winget/` from `release-digests.tsv`, `release-digests-windows.tsv`, and `CHANGELOG.md`.

## Compaction evaluation (`tools/compaction-eval/`)

The [compaction evaluator](../tools/compaction-eval/README.md) checks the configuration locally.
The `run` command sends prompts to the configured provider and may incur charges.
For a first run, copy the example to `eval.json`, then edit the provider, model and thresholds before running the checks.

```sh
cd tools/compaction-eval
cp -n eval.example.json eval.json
node cli.mjs check --config eval.json
node cli.mjs run --config eval.json
node cli.mjs status --config eval.json
RDSH_BIN=/path/to/rdsh RDSH_DSH_RUNTIME=/path/to/runtime npm test
```

## Responses API emulator (`tools/responses-emulator/`)

The [local emulator](../tools/responses-emulator/README.md) forwards requests to an OpenAI-compatible Chat Completions server.
It exposes `/v1/responses`, `/v1/responses/compact` and `/v1/messages`. Set `EMULATOR_UPSTREAM_KEY` in the environment and replace `your-model` with a model the server supports.

```sh
cd tools/responses-emulator
npm test
node server.mjs --upstream http://127.0.0.1:8000/v1 --model your-model
```
