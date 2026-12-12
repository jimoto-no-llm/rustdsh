# rdsh

[English](README.md) · [简体中文](README.zh-CN.md) · [リリース](https://github.com/jimoto-no-llm/rustdsh/releases) · [変更履歴](CHANGELOG.md)

`rdsh` は、端末やブラウザで AI エージェントを使うための Rust 製コマンドです。
クラウドの API や手元の Ollama に接続し、[DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness)（`dsh`）のプロファイル、プラグイン、会話履歴を管理できます。
DSH を起動せずに、内蔵の Rust 製エージェントを使うこともできます。

このプロジェクトはコミュニティが独自に開発しています。
端末を初めて使う方は[セットアップ手順](docs/SETUP.md)に沿って進めてください。

## インストール

インストーラは利用者ごとに `rdsh` を導入し、不足している [Node.js、pnpm、DSH を準備](docs/AUTO-PROVISION.md)します。
実行環境の準備を省くには、Unix では `--no-runtime`、Windows では `-NoRuntime` を付けます。

### Linux・macOS・WSL

```sh
curl -fsSL https://github.com/jimoto-no-llm/rustdsh/releases/latest/download/install.sh | bash -s -- --from-release
```

### Windows PowerShell

```powershell
$f = Join-Path $env:TEMP 'rdsh-install.ps1'
Invoke-WebRequest -Uri https://github.com/jimoto-no-llm/rustdsh/releases/latest/download/install.ps1 -OutFile $f -UseBasicParsing
& $f -FromRelease
```

Rust 1.85 以上をお使いなら `cargo install rdsh` でも導入できます。
[Linux x86_64 向けの .deb と .rpm](https://github.com/jimoto-no-llm/rustdsh/releases/latest)や
[Homebrew、Scoop、winget](docs/PACKAGE-MANAGERS.md)も利用できます。

## 最初の会話

インストール中に設定画面が開いたら、そのまま使います。開かなければ、新しい端末で次のコマンドを実行してください。

```sh
rdsh setup --web
```

「AIとつなぐ」で接続先を 1 つ選びます。ログイン済みのアカウントや API キーを使うか、Ollama で動かすモデルをダウンロードします。
モデルを選んで「セットアップを終える」を押し、作業するフォルダで次のコマンドを順に実行します。

```sh
rdsh plugins install --recommended=starter
rdsh tui
```

`rdsh tui` は DSH の `tui` プロファイルがあればそれを使います。このプロファイルがない場合は、
[内蔵の端末画面](docs/DSH-TUI-BACKEND.md)から DSH の `web` プロファイルを使います。
ブラウザで会話するには `rdsh --profile web` を実行してください。クラウドの利用には料金がかかる場合があります。

## よく使うコマンド

| 目的 | コマンド |
| --- | --- |
| [実行環境を診断する](docs/DOCTOR.md) | `rdsh doctor` |
| [モデルの接続先を確認する](docs/PROVIDERS.md) | `rdsh provider list` |
| [プラグインの導入状況を調べる](plugins/recommended.md) | `rdsh plugins status` |
| 会話履歴を表示する | `rdsh sessions` |
| [会話で共有したファイルを探す](docs/FILES.md) | `rdsh files list` |
| [表示言語を日本語にする](docs/RDSH-SETTINGS.md) | `rdsh settings set general.language ja` |
| [内蔵エージェントを端末で使う](docs/NATIVE-TUI.md) | `rdsh native-tui --workspace .` |
| [内蔵エージェントをブラウザで使う](docs/NATIVE-SUBSCRIPTION-ROUTES.md) | `rdsh native-web --workspace .` |

## 更新と削除

リリース版を更新するにはインストーラを再実行します。同梱プラグインは `rdsh plugins update` で更新できます。
[Linux での日次更新](docs/AUTO-UPDATE.md)を有効にした場合は、削除前に `rdsh update auto off` で停止してください。

`rdsh` を `dsh` として導入した場合は、先にインストーラの `--restore` または `-Restore` で元のコマンドに戻します。
その後、Unix では `~/.local/bin/rdsh`、Windows では `%LOCALAPPDATA%\rdsh\bin\rdsh.exe` を削除します。
パッケージで導入した場合は同じパッケージマネージャで削除します。DSH の設定や認証情報は残してください。

## 安全設計

信頼できるプラグインとプロファイルだけを使ってください。
`--share-file` を指定すると、ファイルを調べるための `rdsh_inspect` ツールが加わります。
このツールは指定したファイルだけを読み取ることができ、ネットワークには接続できません。
ほかの DSH ツールの権限は変わりません。ファイルの内容はモデルの提供元に送信される場合があります。

セッションの計測データの送信と Discord への状態表示は既定で無効です。
Web 検索やプラグインの更新では[外部との通信](docs/PRIVACY.md)が発生します。

## 保護付き起動に対応しているバージョン

Linux x86_64 で bubblewrap、prlimit、非特権ユーザー名前空間が必要です。
DSH とツールの実行環境には、次のうち同じバージョンを使ってください。

`0.2.0-rc.2`、`0.2.1-alpha.1`、`0.2.1-alpha.3`、`0.2.1-rc.3`、
`0.2.1-rc.4`、`0.2.2-alpha.2`、`0.2.2-alpha.3`、`0.2.2-rc.1`、
`0.2.2-rc.2`、`0.2.2-rc.3`、`0.2.2-rc.4`、`0.2.2-rc.5`。

バージョンが一覧にない場合や一致しない場合、改変や想定外の依存先を検出した場合は起動を中止します。
macOS と Windows は保護付き起動に対応していません。
[機能別の対応範囲](docs/DSH-COMPATIBILITY.md)と[監査記録](docs/evidence/dsh-rc5/README.md)も参照してください。

## 関連資料

- [利用と設定の復旧](docs/USER-FLOW.md)・[Web 検索](docs/WEB-SEARCH.md)
- [デスクトップアプリ](apps/rdsh-desktop/README.md)・[DSH Desktop との連携](docs/DESKTOP-INTEGRATION.md)
- [プロジェクト用ダッシュボード](dashboard/README.md)・[MCP クライアント](docs/MCP-CLIENTS.md)
- [設計](docs/ARCHITECTURE.md)・[ベンチマーク](docs/BENCHMARKS.md)・[開発手順](docs/DEVELOPMENT.md)
- [問い合わせ](SUPPORT.md)・[開発への参加](CONTRIBUTING.md)・[脆弱性の非公開報告](SECURITY.md)

## ライセンスと謝辞

[MIT](LICENSE) · [協力者とプラグインの作者](README.md#credits) · [第三者のライセンス](THIRD_PARTY_LICENSES.md) · [権利表示](THIRD_PARTY_NOTICES.md)
