# rdsh

[English](README.md) · [简体中文](README.zh-CN.md) · [リリース](https://github.com/jimoto-no-llm/rustdsh/releases) · [変更履歴](CHANGELOG.md)

`rdsh` は端末やブラウザで AI エージェントを動かす Rust 製のコマンドです。
[DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness)（DSH）のプロファイルやプラグインを管理し、過去の会話を一覧できます。
DSH を起動せずに動く Rust 製のエージェントも内蔵しています。

`rdsh` はコミュニティが独自に開発しています。
初めて端末を使う方は、[端末の開き方から始めるセットアップ手順](docs/SETUP.md)をご覧ください。

## インストール

インストーラはユーザーごとに `rdsh` をインストールします。
不足している [Node.js、pnpm、DSH はインストーラが用意します](docs/AUTO-PROVISION.md)。
この処理を省くには、Unix では `--no-runtime`、Windows では `-NoRuntime` を付けてください。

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

### その他の方法

Rust 1.85 以上があれば `cargo install rdsh` でソースからビルドできます。
パッケージでインストールする場合は [Linux x86_64 向けの .deb と .rpm](https://github.com/jimoto-no-llm/rustdsh/releases/latest)、
または [Homebrew、Scoop、winget の手順](docs/PACKAGE-MANAGERS.md)をご覧ください。

## 最初の会話

インストール中にブラウザで設定画面が開かなかったときは、新しい端末で次のコマンドを実行してください。

```sh
rdsh setup --web
```

「AIとつなぐ」で接続先を 1 つ選びます。クラウドの API に接続するには、ログイン済みのアカウントを選ぶか、API キーを入力します。
提供元によっては料金がかかります。手元の PC で動かすなら、Ollama 用のモデルをダウンロードしてください。

モデルを選んで「セットアップを終える」を押したら、作業するフォルダで推奨プラグインをインストールし、会話を始めます。

```sh
rdsh plugins install --recommended=starter
rdsh tui
```

`rdsh tui` は DSH の `tui` プロファイルを優先します。まだ作成していなくても、
DSH の `web` プロファイルで[内蔵の端末画面](docs/DSH-TUI-BACKEND.md)が開きます。
ブラウザで会話するには `rdsh --profile web` を実行してください。

## よく使うコマンド

| 目的 | コマンド |
| --- | --- |
| [実行環境を診断する](docs/DOCTOR.md) | `rdsh doctor` |
| [モデルの接続先を確認する](docs/PROVIDERS.md) | `rdsh provider list` |
| [不足しているプラグインを調べる](plugins/recommended.md) | `rdsh plugins status` |
| 会話履歴を表示する | `rdsh sessions` |
| [会話で共有したファイルを探す](docs/FILES.md) | `rdsh files list` |
| [rdsh の表示言語を日本語にする](docs/RDSH-SETTINGS.md) | `rdsh settings set general.language ja` |
| [内蔵エージェントを端末で起動する](docs/NATIVE-TUI.md) | `rdsh native-tui --workspace .` |
| [内蔵エージェントをブラウザで開く](docs/NATIVE-SUBSCRIPTION-ROUTES.md) | `rdsh native-web --workspace .` |

## 更新と削除

リリース版を更新するには、インストーラをもう一度実行します。同梱プラグインの更新には `rdsh plugins update` を使います。

`rdsh` を削除しても、DSH の設定と認証情報は残してください。削除の手順はインストール方法によって変わります。

1. [Linux での日次更新](docs/AUTO-UPDATE.md)を有効にした方は、`rdsh update auto off` で停止します。
2. `dsh` コマンドを `rdsh` に置き換えた方は、先に元の `dsh` を復元します。インストーラに Unix では `--restore`、Windows では `-Restore` を付けて実行してください。
3. インストーラを使った方は、Unix では `~/.local/bin/rdsh`、Windows では `%LOCALAPPDATA%\rdsh\bin\rdsh.exe` を削除します。パッケージマネージャでインストールした方は同じツールで削除します。

## 安全設計

プラグインやプロファイルは信頼できるものを選んでください。
`--share-file` を指定すると、ファイルの調査用に `rdsh_inspect` が加わります。
このツールは指定したファイルを読み取り専用で開きます。ほかのファイルへのアクセスもネットワーク接続もできません。

ほかの DSH ツールの権限は変わりません。読み取った内容がモデルの提供元に送信されることもあります。

セッションの計測データの送信と Discord への状態表示は既定で無効です。
Web 検索やプラグインの更新では[外部サービスと通信します](docs/PRIVACY.md)。

## 保護付き起動に対応しているバージョン

保護付き起動には Linux x86_64、bubblewrap、prlimit、非特権ユーザー名前空間が必要です。
macOS と Windows では利用できません。

DSH とツールの実行環境のバージョンを、次のいずれかにそろえてください。

`0.2.0-rc.2`、`0.2.1-alpha.1`、`0.2.1-alpha.3`、`0.2.1-rc.3`、
`0.2.1-rc.4`、`0.2.2-alpha.2`、`0.2.2-alpha.3`、`0.2.2-rc.1`、
`0.2.2-rc.2`、`0.2.2-rc.3`、`0.2.2-rc.4`、`0.2.2-rc.5`。

一覧にないバージョンや異なるバージョンの組み合わせでは起動できません。
実行環境の改変や想定外の依存先を検出したときも、`rdsh` は起動を中止します。
詳しくは[機能別の対応範囲](docs/DSH-COMPATIBILITY.md)と[監査記録](docs/evidence/dsh-rc5/README.md)をご覧ください。

## 関連資料

- [使い方と設定の復旧](docs/USER-FLOW.md)・[Web 検索](docs/WEB-SEARCH.md)
- [デスクトップアプリ](apps/rdsh-desktop/README.md)・[DSH Desktop との連携](docs/DESKTOP-INTEGRATION.md)
- [プロジェクト用ダッシュボード](dashboard/README.md)・[MCP クライアント](docs/MCP-CLIENTS.md)
- [設計](docs/ARCHITECTURE.md)・[ベンチマーク](docs/BENCHMARKS.md)・[開発手順](docs/DEVELOPMENT.md)
- [問い合わせ](SUPPORT.md)・[開発への参加](CONTRIBUTING.md)・[脆弱性の非公開報告](SECURITY.md)

## ライセンスと謝辞

[MIT](LICENSE) · [協力者とプラグインの作者](README.md#credits) · [第三者のライセンス](THIRD_PARTY_LICENSES.md) · [権利表示](THIRD_PARTY_NOTICES.md)
