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

[English](README.md), 日本語, [简体中文](README.zh-CN.md).

`rdsh`（`rustDSH`）は、DeepSeek Harness（`dsh`）向けの Rust ラッパーです。インストーラー、組み込みの Rust ターミナルおよびブラウザー UI、ネイティブ GPUI デスクトップクライアント、ローカルプロジェクトダッシュボード、同梱プラグインおよび MCP ツールを提供します。

## インストール

### CLI

Linux、macOS、WSL では、リリースインストーラーを実行するか、ソースからビルドします。

```sh
./install.sh --from-release
./install.sh
```

Windows PowerShell では、Windows 用インストーラーを実行します。

```powershell
.\install.ps1 -FromRelease
.\install.ps1
```

どちらのインストーラーも専用の `dsh` ランタイムをセットアップし、必須プラグインを含む初期設定ページを起動します。`cargo install rdsh` でバイナリのみをインストールすることもできます。

インストーラーのフラグについては `./install.sh --help` を実行してください。

### デスクトップ

`apps/rdsh-desktop/` にあるネイティブ Rust GPUI デスクトップアプリをビルドまたはインストールします。

```sh
cargo install --path apps/rdsh-desktop --locked
```

```sh
cd apps/rdsh-desktop
cargo run --release
```

macOS では、`cargo build --release` の後に `apps/rdsh-desktop/packaging/macos/bundle.sh` を実行して `.app` バンドルを作成します。Linux では、`rdsh desktop web-ui on` を実行すると、ネイティブクライアントをバックグラウンドのローカル Web サービスとして起動できます。

公式の Electron 版 DeepSeek Harness Desktop アプリに同梱プラグインを組み込むには、`./install.sh` に `--desktop` を渡すか、`.\install.ps1` に `-Desktop` を渡すか、または `rdsh desktop install` を実行します。署名なし Electron フォークのビルドスクリプトは `desktop/` にあり、[docs/desktop.md](docs/desktop.md) に説明があります。

### 更新

Linux、macOS、WSL では `./install.sh --from-release`（または `./install.sh`）を、Windows PowerShell では `.\install.ps1 -FromRelease`（または `.\install.ps1`）を再実行します。同梱プラグインは `rdsh plugins update` で更新します。

```sh
rdsh plugins update
rdsh update auto on
```

Linux で日次自動更新タイマーを確認または停止するには、`rdsh update auto status` と `rdsh update auto off` を使用します。Cargo でインストールした場合は、`cargo install rdsh --force` または `cargo install --path apps/rdsh-desktop --locked --force` を再実行します。

### アンインストール

`--as-dsh` または `-AsDsh` で `dsh` を上書きしていた場合は、まず元のバイナリを復元します。

```sh
./install.sh --restore
```

```powershell
.\install.ps1 -Restore
```

`rdsh update auto off` と `rdsh desktop web-ui off` でバックグラウンドサービスを停止します。その後、インストール済みバイナリ（Linux、macOS、WSL では `~/.local/bin/rdsh`、Windows では `%LOCALAPPDATA%\rdsh\bin\rdsh.exe`、または `cargo uninstall rdsh` と `cargo uninstall rdsh-desktop`）を削除し、必要に応じて専用のランタイムおよび設定ディレクトリ（`~/.local/share/rdsh`、`~/.config/rdsh`、`~/.dsh`）を削除します。

## クイックスタート

```sh
rdsh setup --web
rdsh doctor
rdsh web
```

`dsh` インターフェースを起動するには、`rdsh web` または `rdsh tui` を使用します。

Node.js の `dsh` を起動せずに組み込みの Rust エージェントループと UI を直接実行するには、`rdsh native-web --workspace .` または `rdsh native-tui --workspace .` を使用します（`native-tui` では `--backend dsh` も指定できます）。

## プラグイン

`rdsh plugins status`、`rdsh plugins install`、`rdsh plugins update`、`plugins/install.sh` で管理します（カタログは [src/plugin_catalog.json](src/plugin_catalog.json) にあります）。

- 必須の同梱プラグインには、[`rdsh-settings`](docs/plugins.md#rdsh-settings)、[`rdsh-mobile-ui`](docs/plugins.md#rdsh-mobile-ui)、[`dsh-mobile-maxxing`](docs/plugins.md#dsh-mobile-maxxing)、[`rdsh-answer-guard`](docs/plugins.md#rdsh-answer-guard)、[`rdsh-web-search-searxng`](docs/plugins.md#rdsh-web-search-searxng)、[`rdsh-update-banner`](docs/plugins.md#rdsh-update-banner)、[`rdsh-web-cache`](docs/plugins.md#rdsh-web-cache)、[`rdsh-no-feedback`](docs/plugins.md#rdsh-no-feedback)、[`rdsh-no-feedback-client`](docs/plugins.md#rdsh-no-feedback-client) が含まれます。
- これらとともに導入される必須のアップストリーム npm パッケージには、[`@deepseek-ai/dsh-tool-present`](docs/plugins.md#dsh-tool-present)、[`@deepseek-ai/dsh-tool-ask-user`](docs/plugins.md#dsh-tool-ask-user)、[`@deepseek-ai/dsh-tool-str-replace-editor`](docs/plugins.md#dsh-tool-str-replace-editor)、[`@deepseek-ai/dsh-skill-office`](docs/plugins.md#dsh-skill-office)、[`@deepseek-ai/dsh-hooks-claude-code`](docs/plugins.md#dsh-hooks-claude-code)、[`@deepseek-ai/dsh-tool-bash-persistent`](docs/plugins.md#dsh-tool-bash-persistent)、[`@deepseek-ai/dsh-mcp-client`](docs/plugins.md#dsh-mcp-client) が含まれます。
- `web` および `desktop` で既定で有効になる推奨スタータープラグインには、同梱の [`rdsh-translation`](docs/plugins.md#rdsh-translation)、[`rdsh-subagent-optimizer`](docs/plugins.md#rdsh-subagent-optimizer)、[`dsh-intelligent-ui`](docs/plugins.md#dsh-intelligent-ui) に加え、GitHub パッケージの [`dsh-sound-notifications`](docs/plugins.md#dsh-sound-notifications) および [`dsh-gitview`](docs/plugins.md#dsh-gitview) が含まれます。
- 任意で有効化できる推奨同梱プラグインには、[`rdsh-compaction`](docs/plugins.md#rdsh-compaction)、[`rdsh-llm-native`](docs/plugins.md#rdsh-llm-native)、[`rdsh-compute`](docs/plugins.md#rdsh-compute)、[`rdsh-easy-work`](docs/plugins.md#rdsh-easy-work)、[`rdsh-ui-comfort`](docs/plugins.md#rdsh-ui-comfort)、[`rdsh-subagent-route`](docs/plugins.md#rdsh-subagent-route) が含まれます。
- `plugins/` 配下の追加の同梱プラグイン、パッチ、スキルには、[`rdsh-agent-ui`](docs/plugins.md#rdsh-agent-ui)、[`rdsh-budget-guard`](docs/plugins.md#rdsh-budget-guard)、[`rdsh-devin-cli`](docs/plugins.md#rdsh-devin-cli)、[`rdsh-direct-models`](docs/plugins.md#rdsh-direct-models)、[`rdsh-llm-muse-code-subscription`](docs/plugins.md#rdsh-llm-muse-code-subscription)、[`rdsh-mcp-exposure`](docs/plugins.md#rdsh-mcp-exposure)、[`rdsh-mcp-oauth`](docs/plugins.md#rdsh-mcp-oauth)、[`rdsh-model-call`](docs/plugins.md#rdsh-model-call)、[`rdsh-ptc-catalog`](docs/plugins.md#rdsh-ptc-catalog)、[`rdsh-release-probe`](docs/plugins.md#rdsh-release-probe)、[`rdsh-session-cleanup`](docs/plugins.md#rdsh-session-cleanup)、[`rdsh-tui-admin`](docs/plugins.md#rdsh-tui-admin)、[`mcp-resource-artifacts`](docs/plugins.md#mcp-resource-artifacts)、[`workflow-board`](docs/plugins.md#workflow-board)、および [`rdsh-docs`](docs/plugins.md#rdsh-docs) スキル（`plugins/skills/rdsh-docs/`、`plugins/install-skills.sh` でインストール）が含まれます。[docs/plugins.md](docs/plugins.md) を参照してください。

## ドキュメント

- [docs/plugins.md](docs/plugins.md) では、プラグイン階層、チェックアウト用インストールスクリプト、追加プラグイン、`rdsh features` スイッチを解説しています。
- [docs/desktop.md](docs/desktop.md) では、ネイティブ GPUI アプリ、`rdsh desktop` コマンド、Electron フォークのビルドスクリプトを解説しています。
- [docs/dashboard.md](docs/dashboard.md) では、`dashboard/` のモード、ポート、CLI アダプター、MCP ツールを解説しています。
- [docs/development.md](docs/development.md) では、テスト、パッケージングスクリプト、アイコン生成、ローカル評価ツールを解説しています。
- [SECURITY.md](SECURITY.md) では、脆弱性報告と `--share-file` の分離範囲を解説しています。
- [CHANGELOG.md](CHANGELOG.md)、[CONTRIBUTING.md](CONTRIBUTING.md)、[SUPPORT.md](SUPPORT.md) では、リリース履歴、コントリビューションガイドライン、サポートを解説しています。

## クレジット

外部ランタイム `@deepseek-ai/dsh`（MIT）および [src/plugin_catalog.json](src/plugin_catalog.json) に記載されたサードパーティ製プラグインには、`kuraneko1` による `dsh-mobile-maxxing`、`cwd514` による `dsh-intelligent-ui` および `dsh-sound-notifications`、`yugapor` による `dsh-gitview`、`hikarioyama` による `Smart-DSH` をもとに改変された `rdsh-mobile-ui` が含まれ、いずれも MIT License の下で提供されています。

## License

MIT.

[LICENSE](LICENSE)、[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)、[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) を参照。
