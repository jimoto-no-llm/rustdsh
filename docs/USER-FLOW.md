# rdsh の使い方と設定の復旧

初めての方は[セットアップ手順](SETUP.md)に沿ってモデルを選び、短いメッセージを送ってみてください。

## 1. インストール後に動作を確かめる

[インストール](../README.ja.md#インストール)した `rdsh` のバージョンと、DSH が見つかるかどうかを確認します。

```sh
rdsh --version
rdsh doctor
```

[`rdsh doctor`](DOCTOR.md) は DSH の場所とバージョン、プロファイル、認証の状態を表示します。
選んだモデルが応答するかどうかは、会話を始めて確認してください。

## 2. 接続先や表示言語を変更する

モデルを切り替えるには、`rdsh setup --web` で設定画面を開き、「AIとつなぐ」で接続先を選び直します。
一覧にない接続先は[手動で登録](PROVIDERS.md)できます。

`rdsh` の表示を日本語にするには `rdsh settings set general.language ja` を実行します。
英語なら `ja` を `en`、簡体字中国語なら `zh-CN`、自動選択なら `auto` に置き換えてください。
この設定でモデルの応答、ファイル名、API の JSON は変わりません。
DSH の Web 画面には[専用の言語設定](RDSH-SETTINGS.md)があります。

## 3. 目的別のコマンド

| やりたいこと | コマンド | 必要なもの |
| --- | --- | --- |
| DSH のツールで作業する | 端末は `rdsh tui`、ブラウザは `rdsh --profile web` | DSH とモデルへの接続 |
| 内蔵エージェントで作業する | 端末は `rdsh native-tui --workspace .`、ブラウザは `rdsh native-web --workspace .` | [対応するモデルへの接続](NATIVE-SUBSCRIPTION-ROUTES.md) |
| トークン数を見積もる | `rdsh tokens README.md` | `rdsh` と対象ファイル |
| ファイル内の文字列を検索する | `rdsh search TODO --dir .` | `rdsh` |
| 文章を指定のトークン数に収める | `rdsh prune` | `rdsh` |
| この PC の状態を確認する | `rdsh serve --port 0` | 設定画面の Extras で `serve` を有効にする |
| プロジェクトの進捗を確認し、質問に答える | `node dashboard/cli.mjs project --project <path> --no-tailscale --open` | Node.js 22 以上とダッシュボードの依存パッケージ |
| Windows や WSL で DSH の Web 画面を中継する | `rdsh-dashboard harness` | 対応する Windows 環境または WSL |
| DSH Desktop の状態を確認し、プラグインを追加する | `rdsh desktop status`、`rdsh desktop install --plugins-dir <rustdsh>` | macOS または Windows で DSH Desktop を一度起動しておく |

`rdsh tui` は DSH の `tui` プロファイルがなくても、`web` プロファイルで[内蔵の端末画面](DSH-TUI-BACKEND.md)を開きます。
`rdsh --profile tui` と指定して起動するには、あらかじめ [`tui` プロファイル](TUI-SETUP.md)を作成してください。

[DSH Desktop](DESKTOP-INTEGRATION.md) のプロファイルは `$DSH_HOME/profiles/desktop` にあります。
プラグインを追加するときは先にアプリを終了し、追加後に開き直してください。

[Web 検索](WEB-SEARCH.md)は既定で有効です。
状態画面の `rdsh serve` は通常ポート 38080、DSH の Web 画面は 3080 で開きます。
`--port 0` を指定すると空いているポートを選びます。
`rdsh serve` が表示する URL には起動ごとに変わる鍵が含まれるので、公開しないでください。

スマートフォンからプロジェクトに接続するには、[ダッシュボードの設定手順](../dashboard/README.md#qr-access)に沿って Tailscale を設定します。

## 4. 設定が読めないとき

`$DSH_HOME/rdsh.json` が壊れていると、通常のコマンドは停止し、設定画面にも読み込みエラーが表示されます。
まず元のファイルを別の場所にコピーしてください。設定を残したい場合は、エラーに該当する箇所を直してから `rdsh settings show --json` で読み込めるか確認します。

**`rdsh settings init --force` は既存の設定を上書きします。**
通常の `settings init` なら既存のファイルを残します。すべての設定を初期値に戻すと決めた場合に限り、次のコマンドを実行してください。

```sh
rdsh settings init --force
rdsh settings show --json
```

初期化したら、保存したコピーと見比べて、必要な拒否ルール（`deny`）、Extras、独自の設定を戻してください。

## インストールから復旧までの流れ

![インストール後の確認、モデルの接続、設定を読み込めないときの復旧手順](diagrams/user-flow.svg)

[図の編集用ファイル](diagrams/user-flow.mmd)

## テストで確認した範囲

CLI、ローカル HTTP、設定画面、状態画面のテスト結果は[検証記録](evidence/e2e-20261008.md)にまとめています。

同梱の [`rdsh-mobile-ui`](../plugins/rdsh-mobile-ui/README.md) は、Smart-DSH のモバイル表示（MIT ライセンス）をもとにしています。
画面の幅が狭いときは、チャットと入力欄を画面いっぱいに広げます。
スマートフォン実機での操作、Tailscale 経由の接続、モデルの応答、Desktop 全体の動作は別途確認が必要です。
