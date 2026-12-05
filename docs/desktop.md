# Desktop apps and Electron integration

This repository contains two desktop surfaces and an Electron integration layer:

1. **`apps/rdsh-desktop/`**: a standalone Rust GPUI (`0.2.2`) desktop client (`rdsh-desktop`) connecting to an existing `dsh` host without Electron or Node.js.
2. **`rdsh desktop`**: CLI commands in `rdsh` for managing plugins on the official Electron DeepSeek Harness Desktop `desktop` profile and running the native Web UI systemd user service.
3. **`desktop/`**: Node.js scripts that prepare, build, smoke-test, and archive an unsigned fork of the official Electron desktop app pinned in [desktop/upstream.lock.json](../desktop/upstream.lock.json).

## Native GPUI desktop app (`apps/rdsh-desktop/`)

`rdsh-desktop` (`0.1.0`, `publish = false`) is in its own Cargo workspace at [apps/rdsh-desktop/Cargo.toml](../apps/rdsh-desktop/Cargo.toml). On Linux it compiles GPUI with the `wayland` and `font-kit` features.

### Building and running

Inside `apps/rdsh-desktop/`, launch the window client:

```sh
cd apps/rdsh-desktop
cargo run --release
```

On Linux, `rdsh-desktop` requires `WAYLAND_DISPLAY` or `DISPLAY` for window mode, or you can use one of its headless diagnostic flags or the local browser mode (`--serve-web`).

### CLI flags

- `--theme light|dark|system`: set the window palette (defaults to `light`).
- `--serve-web [--port N]`: serve the harness session on loopback `127.0.0.1` (default port `8790`, no window) and save the tokenized URL to `~/.cache/rdsh-desktop/webui.url`.
- `--print-json`: print one native `rdsh` snapshot as JSON without opening a window.
- `--probe`: start or connect to the harness host, exchange its token, and print the session list and model catalog.
- `--dump-ui`, `--dump-titles [--limit N]`, `--dump-live [--listen N]`, `--new-session`, `--dump-session [--session ID]`: headless inspection commands for UI state, session titles, active SSE deltas, and session payloads.
- `--send <prompt> [--session ID] [--listen N] [--provider P --model M]`: submit a test prompt and print streaming stats.
- `--select-model --session <id> --provider <p> --model <m>`: change the active model on a session.
- `--check-host [--online]`, `--stop-host`: inspect or stop the cached harness host.

### Local Web UI API and systemd autostart

When `--serve-web` is active, the embedded page calls authenticated loopback endpoints requiring the per-process token (`x-rdsh-token` header): `GET /api/state`, `GET /api/events` (SSE stream), and `POST` endpoints `/api/select`, `/api/send`, `/api/cancel`, `/api/model`, `/api/approve`, and `/api/answer`.

`rdsh` manages a systemd user service (`rdsh-webui.service`) to keep `rdsh-desktop --serve-web --port 8790` running on `127.0.0.1`:

```sh
rdsh desktop web-ui status [--json]
rdsh desktop web-ui on [--json]
rdsh desktop web-ui off [--json]
```

Running `rdsh desktop web-ui on` creates `~/.config/rdsh-desktop/webui.env` (mode `0600`) with a persistent `RDSH_DESKTOP_WEB_TOKEN` and enables `$XDG_CONFIG_HOME/systemd/user/rdsh-webui.service`. Manual templates are also in [apps/rdsh-desktop/packaging/rdsh-webui.service](../apps/rdsh-desktop/packaging/rdsh-webui.service) and [apps/rdsh-desktop/packaging/rdsh-desktop.desktop](../apps/rdsh-desktop/packaging/rdsh-desktop.desktop).

### Environment variables and config paths

- `RDSH_DESKTOP_DSH`: explicit `dsh` launcher path.
- `RDSH_DESKTOP_BIN`: explicit `rdsh` executable path (falls back to `RDSH_BIN`).
- `RDSH_DESKTOP_NO_ATTACH`: force starting a fresh harness host rather than attaching to an existing one.
- `RDSH_DESKTOP_ORIGIN`: override the harness host HTTP origin.
- `RDSH_DESKTOP_THEME`: `light`, `dark`, or `system`.
- `RDSH_DESKTOP_UPDATE_CHECK`: set to `0` to disable update checks.
- `RDSH_DESKTOP_WEB_TOKEN`: pin the token accepted by `--serve-web`.
- `RDSH_DESKTOP_WEB_URL_FILE`: override `~/.cache/rdsh-desktop/webui.url`.
- `RDSH_DESKTOP_LOG`: path for saving `env_logger` output.
- `RDSH_SYSTEMD_NO_RELOAD`, `RDSH_SYSTEMD_DIR`, `RDSH_DESKTOP_CLIENT`: test and path overrides for `rdsh desktop web-ui`.
- `~/.config/rdsh-desktop/ui.json`, `~/.config/rdsh-desktop/webui.env`, and `~/.local/share/rdsh-desktop/icon.png`: persisted UI state, web token env file, and desktop icon.

### Quality checks and native packaging

From `apps/rdsh-desktop/`:

```sh
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked
```

Additional helper scripts and packaging files:

- Harness compatibility check: `./scripts/verify-harness.sh [/path/to/dsh]` (set `RDSH_VERIFY_PROMPT=1` to also submit a test prompt).
- Wayland composer smoke test: `tests/composer-wayland.py`.
- macOS `.app` bundle builder: run `apps/rdsh-desktop/packaging/macos/bundle.sh` after `cargo build --release`.
- Windows binary: run `cargo build --release` in `apps/rdsh-desktop/` to build `target/release/rdsh-desktop.exe`.

## Official Electron Desktop profile integration (`rdsh desktop`)

The official Electron DeepSeek Harness Desktop app owns the reserved `desktop` profile under `$DSH_HOME/profiles/desktop` and ships its own command runtime under `resources/runtime/cli/bin/dsh` (`dsh.cmd` on Windows). Because the npm `dsh` CLI refuses to edit or boot `desktop`, `rdsh` inspects that profile and forwards plugin attachment to the Desktop app's bundled runtime:

```sh
rdsh desktop status [--json]
rdsh desktop install [--plugins-dir <dir>] [--compute] [--no-sound] [--no-gitview] [--no-intelligent-ui] [--package <spec>] [--no-bundled] [--dry-run] [--json]
rdsh desktop verify [--require <plugin>] [--json]
```

`rdsh desktop verify` exits nonzero unless every required plugin (default `rdsh-settings`) is enabled in the desktop profile.

## Electron desktop fork build scripts (`desktop/`)

The scripts under `desktop/` patch and package an unsigned Electron desktop build from [deepseek-harness](https://github.com/deepseek-ai/deepseek-harness) pinned in [desktop/upstream.lock.json](../desktop/upstream.lock.json) (`revision` `d743267388641bc76f17c45ce8b4c231aed1d32c`, harness/SDK `0.2.1-alpha.2`). Native packaging targets `win:x64`, `mac:arm64`, and `mac:x64`.

```sh
cargo build --release --locked
npm ci --prefix desktop/sdk --ignore-scripts
npm ci --prefix tests/e2e
node desktop/prepare.mjs --checkout target/desktop-native-fork --rdsh-bin target/release/rdsh
node desktop/verify-prepared.mjs target/desktop-native-fork
pnpm --dir target/desktop-native-fork install --frozen-lockfile
node desktop/build.mjs --checkout target/desktop-native-fork
node desktop/smoke-packaged.mjs --checkout target/desktop-native-fork --output target/desktop-native-evidence
node desktop/archive.mjs --checkout target/desktop-native-fork --output target/desktop-native-artifacts
```

- `node desktop/check-upstream.mjs [--update-lock]`: check if upstream `master` has moved past `desktop/upstream.lock.json` (and optionally refresh the lockfile).
- `desktop/smoke-packaged.mjs` launches the unsigned app in isolated directories via `RDSH_DESKTOP_HOME` and `RDSH_DESKTOP_USER_DATA` without touching user profiles.
- [desktop/sdk/README.md](../desktop/sdk/README.md) documents `@jimoto-no-llm/rdsh-desktop-sdk` and remains beside `desktop/sdk/package.json` for `npm pack`.
