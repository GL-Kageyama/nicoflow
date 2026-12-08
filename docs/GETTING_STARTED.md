# 導入ガイド

NicoFlow を入手し、OBS にコメントを表示するまでの手順です。NicoFlow はデスクトップの
画面収録を行わず、OBS のブラウザソースへコメントを描画します。

YouTube Studio の配信枠作成から OBS の配信設定、NicoFlow の接続までを 1 ページで
確認したい場合は、[配信開始ガイド](LIVE_SETUP.md) を先に読んでください。

## 対応環境

| 項目 | 要件 |
|---|---|
| OS | Windows 10 1809 以降、Windows 11、macOS 12 以降 |
| OBS | OBS Studio 28 以降 |
| 配信 | ログインなしで閲覧できる、公開中の YouTube Live |
| ネットワーク | コメント受信中にインターネット接続が必要 |
| OBS 自動設定 | OBS に標準搭載された obs-websocket |

現在は Linux、ログイン必須の配信、メンバー限定チャット、VOD の自動取得に対応して
いません。保存済みチャットはローカル JSONL のリプレイとして再生できます。

## インストール

### リポジトリ同梱のビルドを使う

リポジトリ直下の `dist/` に、バージョン `0.1.0` の開発用ビルドを同梱しています。
いずれもコード署名・公証を行っていないため、内容と配布元を確認してから使用します。

| OS | ファイル | 種類 |
|---|---|---|
| macOS 12 以降 | `dist/macos/NicoFlow_0.1.0_aarch64.dmg` | Apple Silicon 用 DMG |
| Windows 10 / 11 x64 | `dist/windows/NicoFlow_0.1.0_x64.exe` | ポータブル EXE |

#### macOS

1. DMG を開きます。
2. `NicoFlow.app` を `Applications` フォルダへドラッグします。
3. `Applications` から NicoFlow を起動します。

同梱 DMG は Apple Silicon 用です。Intel Mac では
[ソースからビルド](#ソースからビルド)してください。Gatekeeper の警告が表示された
場合は、配布物の内容とハッシュ値を確認してから macOS の案内に従います。
確認できないソフトウェアの警告を回避しないでください。

#### Windows

1. `NicoFlow_0.1.0_x64.exe` を任意のフォルダへ置きます。
2. WebView2 Runtime が入っていることを確認します。通常は Windows 10 / 11 に
   含まれています。
3. EXE をダブルクリックして起動します。

この EXE は NSIS インストーラではありません。`Program Files` への登録や
アンインストール情報の作成は行いません。SmartScreen の警告が表示された場合は、
配布物の内容とハッシュ値を確認してから Windows の案内に従います。

ハッシュ値と確認コマンドは [`dist/README.md`](../dist/README.md) に記載しています。

### ソースからビルド

公開パッケージを使わず、ローカルでビルドする場合の手順です。

#### 共通の前提条件

- Rust 1.77 以降
- Tauri 2 CLI
- テストを実行する場合は Node.js 20 以降
- OBS Studio 28 以降

Tauri CLI は次のコマンドでインストールします。

```bash
cargo install tauri-cli --version "^2" --locked
```

#### macOS

Apple Command Line Tools をインストールします。

```bash
xcode-select --install
```

#### Windows

Microsoft C++ Build Tools と Windows SDK を含む Rust の MSVC ツールチェーンを
用意してください。Windows 10 / 11 の WebView2 Runtime も必要です。通常は OS に
含まれていますが、削除されている場合は Microsoft の配布元からインストールします。

#### debug ビルド

リポジトリの `src-tauri` ディレクトリで実行します。

```bash
cd src-tauri
cargo tauri build --debug
```

成果物は次の場所へ生成されます。

- macOS: `src-tauri/target/debug/bundle/macos/NicoFlow.app`
- Windows: `src-tauri/target/debug/bundle/nsis/`

macOS では `.app` を起動できます。

```bash
open src-tauri/target/debug/bundle/macos/NicoFlow.app
```

#### release ビルド

```bash
cd src-tauri
cargo tauri build
```

release 成果物は `src-tauri/target/release/bundle/` 以下へ生成されます。
`.github/workflows/ci.yml` は macOS の DMG と Windows の NSIS を各 GitHub
ランナー上でビルドし、artifact として保存します。

信頼できるインストーラを配布するには、コード署名と公証が必要です。
[署名と公証](SIGNING.md) を参照してください。

## 初回起動

1. OBS を起動し、コメントを表示するシーンを選びます。
2. NicoFlow を起動します。
3. `配信 / リプレイ URL` に、公開中の YouTube Live URL を貼ります。
4. `開始` を押します。
5. `OBS 連携` が `ソース: NicoFlow` になったことを確認します。

OBS の現在のシーンに `NicoFlow` ブラウザソースが作成され、キャンバスと同じ大きさ、
位置 `0,0`、最前面に配置されます。既存の `NicoFlow` ソースがある場合は再利用されます。

自動設定に失敗した場合は、`OBS 連携` の `手動設定用 URL` をコピーし、OBS の
ブラウザソースへ貼ってください。[OBS の設定](OBS.md#手動設定) に詳しい手順があります。

## 最初に動作確認する

配信へ接続する前に、NicoFlow の `デモ` を押します。30 秒間、通常コメントと
サンプルのスーパーチャットがプレビューへ流れます。

確認する項目は次のとおりです。

- アプリ内プレビューにコメントが流れる。
- `受信` と `送信` の数値が増える。
- `テスト` から送ったコメントがプレビューへ表示される。
- OBS の `NicoFlow` ソースにも同じコメントが表示される。
- `一時停止` と `再開` がプレビューと OBS の両方へ反映される。

OBS にだけ表示されない場合は、[トラブルシューティング](TROUBLESHOOTING.md) を
確認してください。

## 設定の保存先

設定とログはユーザーごとのアプリケーションディレクトリへ保存されます。

- macOS: `~/Library/Application Support/NicoFlow/config.json`
- Windows: `%APPDATA%\NicoFlow\config\config.json`

`診断` の `ログを開く` から、設定ファイルと同じ階層の `logs` ディレクトリを
開けます。コメント本文は既定でログへ書き込みません。

設定ファイルに壊れた JSON や不正な値が見つかった場合、NicoFlow は元のファイルを
`config.json.bak` として退避し、既定値で起動します。

## アンインストール

1. OBS の各シーンから `NicoFlow` ブラウザソースを削除します。
2. アプリを終了します。ウィンドウを閉じただけではトレイに残るため、トレイメニューから
   `終了` を選びます。
3. macOS では `Applications`、Windows では `アプリと機能` からアプリを削除します。
4. 設定も削除する場合は、上記の `NicoFlow` 設定ディレクトリを削除します。

OBS 側のブラウザソースは NicoFlow を削除しても残ります。必要に応じて手動で
削除してください。
