# rdsh の使い方と設定の復旧

初めて使う方は、[セットアップ手順](SETUP.md)に沿ってモデルから返事が届くところまで確認してください。

## 1. 導入を確認する

[インストール](../README.ja.md#インストール)後に環境を確認するには、次のコマンドを実行します。

```sh
rdsh --version
rdsh doctor
```

[`rdsh doctor`](DOCTOR.md) は DSH の場所やバージョン、プロファイル、認証の概要を表示します。
モデルに接続できるかどうかは、実際にメッセージを送って確認してください。

## 2. 接続先や表示言語を変更する

`rdsh setup --web` で設定画面を開き、「AIとつなぐ」で接続先を選び直します。
[接続先を手動で登録する方法](PROVIDERS.md)もあります。

rdsh の表示言語は `rdsh settings set general.language ja` で日本語に変更できます。
`ja` のほかに、英語の `en`、簡体字中国語の `zh-CN`、自動選択の `auto` を指定できます。
モデルの応答、ファイル名、API の JSON は変わりません。DSH の Web 画面では[言語を別に設定します](RDSH-SETTINGS.md)。

[Web 検索](WEB-SEARCH.md)は既定で有効です。ローカルの状態画面を開くには、
設定画面の Extras で `serve` を有効にします。

## 3. 目的に合う入口を選ぶ

| 目的 | 入口 | 必要なもの |
| --- | --- | --- |
| DSH のツールを使って会話する | `rdsh tui` / `rdsh --profile web` | DSH とモデルへの接続 |
| 内蔵エージェントと会話する | `rdsh native-tui --workspace .` / `rdsh native-web --workspace .` | [対応するモデルへの接続](NATIVE-SUBSCRIPTION-ROUTES.md) |
| トークン推定・検索・圧縮 | `rdsh tokens` / `search` / `prune` | rdshバイナリ |
| 手元の状態確認 | `rdsh serve --port 0` | Extrasでの `serve` の有効化 |
| プロジェクト指標・人への質問と回答 | `node dashboard/cli.mjs project --project <path> --no-tailscale --open` | Node.js 22+、dashboard依存関係の導入 |
| Windows/WSL上の本家Web画面の中継 | `rdsh-dashboard harness` | 対応するWindows/WSL環境 |
| デスクトップアプリの確認とプラグイン組み込み | `rdsh desktop status` / `rdsh desktop install --plugins-dir <rustdsh>` | 本家デスクトップアプリ（初回起動でプロファイル作成済み）、macOSまたはWindows |

`rdsh tui` は DSH の `tui` プロファイルを優先し、なければ[内蔵の端末画面](DSH-TUI-BACKEND.md)で
DSH の `web` プロファイルを使います。`rdsh --profile tui` と明示した場合は、
[`tui` プロファイル](TUI-SETUP.md)が必要です。

[DSH Desktop](DESKTOP-INTEGRATION.md) は専用のプロファイル（`$DSH_HOME/profiles/desktop`）を使います。
アプリを終了してからプラグインを追加し、完了後に開き直してください。

既定のポートは `rdsh serve` が 38080、DSH の Web 画面が 3080 です。
`rdsh serve` の URL には起動ごとに変わる鍵が含まれるので、公開しないでください。
スマートフォンから接続するには、[ダッシュボードの設定手順](../dashboard/README.md#qr-access)に沿って Tailscale を設定します。

## 4. 設定が読めないとき

通常のコマンドは破損した `rdsh.json` を読み飛ばさずに停止します。設定画面でも
正常な既定値としては表示されず、読み込みエラーを返します。
元のファイルを退避して確認し、設定をすべて既定値へ戻すと決めた場合のみ実行してください。

```sh
rdsh settings init --force
rdsh settings show --json
```

復旧後は、denyルール、Extras、独自の設定を再確認してください。`--force` は既存の設定を
置き換えます。既存の設定を保持する通常の `settings init` とは異なります。

## 動線の図

![導入・設定・利用・復旧の動線](diagrams/user-flow.svg)

[図の編集用ファイル](diagrams/user-flow.mmd)

## 検証されている範囲

CLI、ローカル HTTP、設定画面、状態画面のテスト結果は[検証記録](evidence/e2e-20261008.md)にまとめています。

同梱の [`rdsh-mobile-ui`](../plugins/rdsh-mobile-ui/README.md) は、Smart-DSH のモバイル表示（MIT ライセンス）をもとに、狭い画面でチャットと入力欄を全幅に広げます。
スマートフォン実機での操作、Tailscale 経由の接続、モデルの応答、Desktop 全体の動作は別途確認が必要です。
