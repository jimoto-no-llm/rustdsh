<img src="assets/icon.png" width="96" alt="rdsh icon">

# rustDSH

[![ci](https://github.com/jimoto-no-llm/rustdsh/actions/workflows/ci.yml/badge.svg)](https://github.com/jimoto-no-llm/rustdsh/actions/workflows/ci.yml)
[![dashboard](https://github.com/jimoto-no-llm/rustdsh/actions/workflows/dashboard.yml/badge.svg)](https://github.com/jimoto-no-llm/rustdsh/actions/workflows/dashboard.yml)
[![docs](https://github.com/jimoto-no-llm/rustdsh/actions/workflows/docs.yml/badge.svg)](https://github.com/jimoto-no-llm/rustdsh/actions/workflows/docs.yml)
[![codecov](https://codecov.io/gh/jimoto-no-llm/rustdsh/graph/badge.svg)](https://codecov.io/gh/jimoto-no-llm/rustdsh)
[![release](https://img.shields.io/github/v/release/jimoto-no-llm/rustdsh.svg)](https://github.com/jimoto-no-llm/rustdsh/releases)
[![crates.io](https://img.shields.io/crates/v/rdsh.svg)](https://crates.io/crates/rdsh)
[![license](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)
[![rust](https://img.shields.io/badge/rust-1.85%2B-orange.svg)](https://www.rust-lang.org/)

English, [日本語](README.ja.md), [简体中文](README.zh-CN.md).

`rdsh` (`rustDSH`) is a Rust wrapper for DeepSeek Harness (`dsh`), the `@deepseek-ai/dsh` Node.js AI coding agent. It provides installers, built-in Rust terminal and browser UIs, a native GPUI desktop client, a local project dashboard, and bundled plugins and MCP tools.

## Installation

### CLI

On Linux, macOS, and WSL, run the release installer or build from source.

```sh
./install.sh --from-release
./install.sh
```

On Windows PowerShell, run the Windows installer.

```powershell
.\install.ps1 -FromRelease
.\install.ps1
```

Both installers set up the private `dsh` runtime and launch initial setup page with essential plugins. You can also install only the binary with `cargo install rdsh`.

Run `./install.sh --help` for installer flags.

### Desktop

Build or install the native Rust GPUI desktop app in `apps/rdsh-desktop/` :

```sh
cargo install --path apps/rdsh-desktop --locked
```

```sh
cd apps/rdsh-desktop
cargo run --release
```

On macOS, run `apps/rdsh-desktop/packaging/macos/bundle.sh` after `cargo build --release` to build a `.app` bundle. On Linux, run `rdsh desktop web-ui on` to run the native client as a background local web service.

To attach bundled plugins to the official Electron DeepSeek Harness Desktop app, pass `--desktop` to `./install.sh`, pass `-Desktop` to `.\install.ps1`, or run `rdsh desktop install`. Build scripts for an unsigned Electron fork live in `desktop/`, documented in [docs/desktop.md](docs/desktop.md).

### Update

Rerun `./install.sh --from-release` (or `./install.sh`) on Linux, macOS, and WSL, or `.\install.ps1 -FromRelease` (or `.\install.ps1`) on Windows PowerShell. Refresh bundled plugins with `rdsh plugins update`.

```sh
rdsh plugins update
rdsh update auto on
```

Use `rdsh update auto status` and `rdsh update auto off` to check or stop the daily auto-update timer on Linux. For Cargo installs, rerun `cargo install rdsh --force` or `cargo install --path apps/rdsh-desktop --locked --force`.

### Uninstall

If you shadowed `dsh` with `--as-dsh` or `-AsDsh`, restore the original binary first.

```sh
./install.sh --restore
```

```powershell
.\install.ps1 -Restore
```

Stop any background services with `rdsh update auto off` and `rdsh desktop web-ui off`. Then remove the installed binary (`~/.local/bin/rdsh` on Linux, macOS, and WSL, `%LOCALAPPDATA%\rdsh\bin\rdsh.exe` on Windows, or `cargo uninstall rdsh` and `cargo uninstall rdsh-desktop`), and optionally delete the private runtime and config directories (`~/.local/share/rdsh`, `~/.config/rdsh`, and `~/.dsh`).

## Quick start

```sh
rdsh setup --web
rdsh doctor
rdsh web
```

Use `rdsh web` or `rdsh tui` to launch the `dsh` interfaces.

Use `rdsh native-web --workspace .` or `rdsh native-tui --workspace .` to run the built-in Rust agent loop and UI directly without starting Node.js `dsh` (`native-tui` also accepts `--backend dsh`).

## Plugins

Managed via `rdsh plugins status`, `rdsh plugins install`, `rdsh plugins update`, and `plugins/install.sh` (catalog in [src/plugin_catalog.json](src/plugin_catalog.json)).

- Essential bundled plugins include [`rdsh-settings`](docs/plugins.md#rdsh-settings), [`rdsh-mobile-ui`](docs/plugins.md#rdsh-mobile-ui), [`dsh-mobile-maxxing`](docs/plugins.md#dsh-mobile-maxxing), [`rdsh-answer-guard`](docs/plugins.md#rdsh-answer-guard), [`rdsh-web-search-searxng`](docs/plugins.md#rdsh-web-search-searxng), [`rdsh-update-banner`](docs/plugins.md#rdsh-update-banner), [`rdsh-web-cache`](docs/plugins.md#rdsh-web-cache), [`rdsh-no-feedback`](docs/plugins.md#rdsh-no-feedback), and [`rdsh-no-feedback-client`](docs/plugins.md#rdsh-no-feedback-client).
- Essential upstream npm packages attached alongside them include [`@deepseek-ai/dsh-tool-present`](docs/plugins.md#dsh-tool-present), [`@deepseek-ai/dsh-tool-ask-user`](docs/plugins.md#dsh-tool-ask-user), [`@deepseek-ai/dsh-tool-str-replace-editor`](docs/plugins.md#dsh-tool-str-replace-editor), [`@deepseek-ai/dsh-skill-office`](docs/plugins.md#dsh-skill-office), [`@deepseek-ai/dsh-hooks-claude-code`](docs/plugins.md#dsh-hooks-claude-code), [`@deepseek-ai/dsh-tool-bash-persistent`](docs/plugins.md#dsh-tool-bash-persistent), and [`@deepseek-ai/dsh-mcp-client`](docs/plugins.md#dsh-mcp-client).
- Recommended starter plugins enabled by default on `web` and `desktop` include bundled [`rdsh-translation`](docs/plugins.md#rdsh-translation), [`rdsh-subagent-optimizer`](docs/plugins.md#rdsh-subagent-optimizer), and [`dsh-intelligent-ui`](docs/plugins.md#dsh-intelligent-ui), plus GitHub packages [`dsh-sound-notifications`](docs/plugins.md#dsh-sound-notifications) and [`dsh-gitview`](docs/plugins.md#dsh-gitview).
- Recommended opt-in bundled plugins include [`rdsh-compaction`](docs/plugins.md#rdsh-compaction), [`rdsh-llm-native`](docs/plugins.md#rdsh-llm-native), [`rdsh-compute`](docs/plugins.md#rdsh-compute), [`rdsh-easy-work`](docs/plugins.md#rdsh-easy-work), [`rdsh-ui-comfort`](docs/plugins.md#rdsh-ui-comfort), and [`rdsh-subagent-route`](docs/plugins.md#rdsh-subagent-route).
- Extra bundled plugins, patches, and skills under `plugins/` include [`rdsh-agent-ui`](docs/plugins.md#rdsh-agent-ui), [`rdsh-budget-guard`](docs/plugins.md#rdsh-budget-guard), [`rdsh-devin-cli`](docs/plugins.md#rdsh-devin-cli), [`rdsh-direct-models`](docs/plugins.md#rdsh-direct-models), [`rdsh-llm-muse-code-subscription`](docs/plugins.md#rdsh-llm-muse-code-subscription), [`rdsh-mcp-exposure`](docs/plugins.md#rdsh-mcp-exposure), [`rdsh-mcp-oauth`](docs/plugins.md#rdsh-mcp-oauth), [`rdsh-model-call`](docs/plugins.md#rdsh-model-call), [`rdsh-ptc-catalog`](docs/plugins.md#rdsh-ptc-catalog), [`rdsh-release-probe`](docs/plugins.md#rdsh-release-probe), [`rdsh-session-cleanup`](docs/plugins.md#rdsh-session-cleanup), [`rdsh-tui-admin`](docs/plugins.md#rdsh-tui-admin), [`mcp-resource-artifacts`](docs/plugins.md#mcp-resource-artifacts), [`workflow-board`](docs/plugins.md#workflow-board), and the [`rdsh-docs`](docs/plugins.md#rdsh-docs) skill (`plugins/skills/rdsh-docs/`, installed with `plugins/install-skills.sh`). See [docs/plugins.md](docs/plugins.md).

## Documentation

- [docs/plugins.md](docs/plugins.md) covers plugin tiers, checkout install scripts, extra plugins, and `rdsh features` switches.
- [docs/desktop.md](docs/desktop.md) covers the native GPUI app, `rdsh desktop` commands, and Electron fork build scripts.
- [docs/dashboard.md](docs/dashboard.md) covers `dashboard/` modes, ports, CLI adapters, and MCP tools.
- [docs/development.md](docs/development.md) covers tests, packaging scripts, icon generation, and local evaluation tools.
- [SECURITY.md](SECURITY.md) covers vulnerability reporting and `--share-file` isolation scope.
- [CHANGELOG.md](CHANGELOG.md), [CONTRIBUTING.md](CONTRIBUTING.md), and [SUPPORT.md](SUPPORT.md) cover release history, contribution guidelines, and support.

## Credits

External runtime `@deepseek-ai/dsh` (MIT) and third-party plugins listed in [src/plugin_catalog.json](src/plugin_catalog.json) include `dsh-mobile-maxxing` by `kuraneko1`, `dsh-intelligent-ui` and `dsh-sound-notifications` by `cwd514`, `dsh-gitview` by `yugapor`, and `rdsh-mobile-ui` adapted from `Smart-DSH` by `hikarioyama`, all under the MIT License.

## License

MIT License.

See [LICENSE](LICENSE), [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md), and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
