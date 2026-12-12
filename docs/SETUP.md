# rdsh で最初の会話を始める

端末でコマンドを実行し、ブラウザでモデルを 1 つ選びます。
Rust、Node.js、DeepSeek Harness（DSH）を先に入れる必要はありません。

AI エージェントに導入を任せる場合は、このページ全体を渡してください。
エージェントは既存の設定を残し、各手順で確認できた結果だけを伝えてください。
エラーが出たら作業を止め、原因と次に試すことを 1 つずつ伝えます。
ログインと API キーの入力は利用者本人が行います。キーやトークンをチャットやログに残さないでください。

## 1. 端末を開く

- Windows ではスタートメニューから PowerShell を開きます。
- macOS では「ターミナル」を開きます。
- Linux または WSL では、使いたい環境の端末を開きます。

コマンドは 1 行ずつコピーして端末に貼り付け、Enter キーで実行します。
すでに `rdsh` が入っていれば、手順 3 に進みます。

## 2. rdsh をインストールする

使っている OS の手順だけを実行します。インストーラは不足している Node.js、pnpm、DSH を
[利用者専用の場所に準備](AUTO-PROVISION.md)し、同梱プラグインの導入を試みます。

### Linux・macOS・WSL

```sh
curl -fsSL https://github.com/jimoto-no-llm/rustdsh/releases/latest/download/install.sh | bash -s -- --from-release
```

`curl` が見つからない場合は、Debian・Ubuntu では `sudo apt install curl`、Fedora では `sudo dnf install curl` で導入できます。

### Windows PowerShell

```powershell
$f = Join-Path $env:TEMP 'rdsh-install.ps1'
Invoke-WebRequest -Uri https://github.com/jimoto-no-llm/rustdsh/releases/latest/download/install.ps1 -OutFile $f -UseBasicParsing
& $f -FromRelease
```

## 3. ブラウザで設定画面を開く

インストーラが設定画面を開いた場合は、その画面で手順 4 に進みます。
開かなかった場合は、新しい端末で次のコマンドを実行してください。

```sh
rdsh setup --web
```

ブラウザが自動で開かなければ、端末に表示された URL を開きます。
トークンを求められたら、端末に表示されたファイルの中身をその設定画面にだけ貼り付けてください。

## 4. モデルを 1 つ選ぶ

「準備」で不足しているものがあれば「必要なものを自動で準備」を押します。
「次へ」を押し、「AIとつなぐ」で次のうち 1 つを選びます。

| 使いたいもの | 操作 |
| --- | --- |
| ログイン済みのアカウント | 「見つかった接続から始める」でモデルを選び、「このモデルを使う」を押します。 |
| ChatGPT | ログイン用のツールがなければ画面から導入します。開いた画面でログインしてモデルを選びます。 |
| API キー | 提供元を選び、設定画面にキーを入力してモデルを選びます。 |
| この PC で動かすモデル | 「このPCで使う・アカウント不要」で大きさを選び、「このモデルを自動で準備」を押します。 |

この PC で動かす場合は、選んだモデルと Ollama をダウンロードします。標準の `qwen3:4b` は約 2.5 GB です。
空き容量は 12 GB 以上が目安です。クラウドを使う場合は、会話に料金がかかることがあります。

「完了」に選んだモデルが表示されたら「セットアップを終える」を押します。
独自の接続先を手動で登録するときは[接続先の設定](PROVIDERS.md)を参照してください。

## 5. プラグインを入れる

端末に戻って実行します。インストールしたばかりで `rdsh` が見つからないときは、新しい端末を開いてください。

```sh
rdsh plugins install --recommended=starter
```

[推奨プラグイン](../plugins/recommended.md)の導入状況は `rdsh plugins status` で確認できます。

## 6. 会話を始める

端末で会話するには、作業するフォルダで次のコマンドを実行してください。

```sh
rdsh tui
```

DSH の `tui` プロファイルがある場合はその設定を使います。
ない場合は、内蔵の端末画面から DSH の `web` プロファイルを使います。
[内蔵の端末画面](DSH-TUI-BACKEND.md)では F2 でモデルを選び、Ctrl+Q で終了できます。

ブラウザで会話する場合は `rdsh --profile web` を実行します。
「こんにちは」と入力して送信し、選んだモデルから返事が来ることを確認してください。

## うまくいかないとき

| 症状 | 確認すること |
| --- | --- |
| `rdsh` が見つからない | 新しい端末を開き、Unix では `~/.local/bin`、Windows では `%LOCALAPPDATA%\rdsh\bin` に本体があるか確認します。 |
| DSH が見つからない | `rdsh doctor` で実行環境を確認し、手順 4 の「準備」に戻ります。 |
| モデルが表示されない | `rdsh provider list` で接続先を確認します。 |
| 401 や 403 が表示される | ログイン状態、キーの有効期限、モデルの利用権限を確認します。 |
| 設定を読み込めない | [設定の復旧手順](USER-FLOW.md#4-設定が読めないとき)を確認します。 |

[問い合わせ](../SUPPORT.md)の際は、OS、`rdsh --version` の結果とエラー内容を添えてください。
[診断結果](DOCTOR.md)を共有する前に、認証情報や個人名を含むパスを伏せてください。
