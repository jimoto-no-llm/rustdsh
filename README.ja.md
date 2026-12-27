# rdsh

[English](README.md) · [简体中文](README.zh-CN.md) · [リリース](https://github.com/jimoto-no-llm/rustdsh/releases) · [変更履歴](CHANGELOG.md)

`rdsh` は端末やブラウザで AI エージェントを動かす Rust・C・アセンブリ製のネイティブ CLI です。
クラウド API やローカルの Ollama モデルへの接続、[DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness)（DSH）のプロファイル・プラグイン管理、高速なトークン見積もりや検索に加え、DSH を起動せずに動く内蔵 Rust エージェントも備えています。

`rdsh` はコミュニティが独自に開発しています。
初めて端末を使う方は、[端末の開き方から始めるセットアップ手順](docs/SETUP.md)をご覧ください。

## 主な特長

- **Rust + C11 + ASM ネイティブエンジン**: 制御文字スキャン・UTF-8 文字数集計・トークン見積もり等のホットパスを Unix（x86_64 SSE2 / AArch64 NEON）アセンブリおよび Windows 向け C11 で高速化しつつ、`--no-default-features` で同一挙動の純 Rust フォールバックも維持します。
- **強化された秘密情報・プロセス境界**: 定数時間トークン照合、コンパイラに除去されない秘密値ゼロ化、ローカルサーバーのコアダンプ抑止（`PR_SET_DUMPABLE=0` / `RLIMIT_CORE=0`）、子プロセス FD の `CLOEXEC` 化、Linux `bwrap` + `seccomp` 隔離を備えます。
- **内蔵エージェント＋DSH ランチャー**: DSH のツールやプラグインを使う `rdsh tui` と、Rust 単体ループの `rdsh native-tui` / `rdsh native-web`、GPUI ネイティブデスクトップ（`apps/rdsh-desktop`）の両方を利用できます。
- **安全なインプレース更新**: SHA-256 固定台帳の検証、`rdsh --version` 確認、`.prev` バックアップ付きのアトミック置換、musl/glibc 自動判定により既存環境からそのまま安全に更新できます。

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

Rust 1.88 以上と C コンパイラがあれば `cargo install rdsh` でソースからビルドできます（純 Rust ビルドは `--no-default-features`）。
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
| [表示言語を設定する](docs/RDSH-SETTINGS.md)（`auto` / `en` / `zh-CN` / `ja`） | `rdsh settings set general.language ja` |
| [内蔵エージェントを端末で起動する](docs/NATIVE-TUI.md) | `rdsh native-tui --workspace .` |
| [内蔵エージェントをブラウザで開く](docs/NATIVE-SUBSCRIPTION-ROUTES.md) | `rdsh native-web --workspace .` |

## 更新と削除

既存のインストールをそのまま更新するには、インストーラをもう一度実行します。`install.sh` と `sync-dsh.sh` は固定台帳の SHA-256 検証と `rdsh --version` 起動確認を行ったうえで `.prev` バックアップを残してアトミックに置換します。同梱プラグインの更新には `rdsh plugins update` を使い、Linux では任意の[日次自動更新](docs/AUTO-UPDATE.md)（`rdsh update auto on`）も利用できます。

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

保護付き起動には Linux x86_64、`bubblewrap`、`prlimit`、非特権ユーザー名前空間が必要です。
macOS と Windows では利用できません。

DSH とツールの実行環境のバージョンを、次のいずれかにそろえてください。

`0.2.0-rc.2`、`0.2.1-alpha.1`、`0.2.1-alpha.3`、`0.2.1-rc.3`、
`0.2.1-rc.4`、`0.2.2-alpha.2`、`0.2.2-alpha.3`、`0.2.2-rc.1`、
`0.2.2-rc.2`、`0.2.2-rc.3`、`0.2.2-rc.4`、`0.2.2-rc.5`、`0.4.0-rc.1`。

一覧にないバージョンや異なるバージョンの組み合わせでは起動できません。
実行環境の改変や想定外の依存先を検出したときも、`rdsh` は起動を中止します。
詳しくは[機能別の対応範囲](docs/DSH-COMPATIBILITY.md)と[監査記録](docs/evidence/dsh-rc5/README.md)をご覧ください。

## 関連資料

- [使い方と設定の復旧](docs/USER-FLOW.md) · [Web 検索](docs/WEB-SEARCH.md)
- [デスクトップアプリ](apps/rdsh-desktop/README.md) · [DSH Desktop との連携](docs/DESKTOP-INTEGRATION.md)
- [プロジェクト用ダッシュボード](dashboard/README.md) · [MCP クライアント](docs/MCP-CLIENTS.md) · [外部エージェント連携](docs/AGENT-RUNNERS.md)
- [設計](docs/ARCHITECTURE.md) · [ベンチマーク](docs/BENCHMARKS.md) · [開発手順](docs/DEVELOPMENT.md)
- [問い合わせ](SUPPORT.md) · [開発への参加](CONTRIBUTING.md) · [行動規範](CODE_OF_CONDUCT.md) · [脆弱性の非公開報告（英語）](SECURITY.md)

## ライセンスと謝辞

[MIT](LICENSE) · [協力者とプラグインの作者](README.md#credits) · [第三者のライセンス](THIRD_PARTY_LICENSES.md) · [権利表示](THIRD_PARTY_NOTICES.md)
