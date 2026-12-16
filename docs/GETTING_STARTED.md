# 導入ガイド

NicoFlow を入手し、OBS を裏方として起動して配信を始めるまでの手順です。OBS は
別プロセスとして起動し、NicoFlow はデスクトップの画面収録を行いません。

YouTube Studio の配信枠作成から NicoFlow の配信開始までを 1 ページで確認したい場合は、
[配信開始ガイド](LIVE_SETUP.md) を先に読んでください。

Windows 11での起動、OBS復旧、配信、終了を一連で確認する場合は
[Windows 11 運用手順](WINDOWS_11_RUNBOOK.md) を使用してください。Windows 10は
未検証のため、手順書のPass表記をWindows 10の動作保証として扱わないでください。

## 対応環境

| 項目 | 要件 |
|---|---|
| OS | Windows 11（実機検証済み）、Windows 10 1809以降（未検証）、macOS 12 以降（第3版の動画配信は macOS 12.5 以降と Windows 11） |
| OBS | OBS Studio 28 以降（第3版の動画配信は OBS Studio 31 / 33） |
| 配信 | ログインなしで閲覧できる、公開中の YouTube Live |
| ネットワーク | コメント受信中にインターネット接続が必要 |
| OBS 自動設定 | OBS に標準搭載された obs-websocket |

現在は Linux、ログイン必須の配信、メンバー限定チャット、VOD の自動取得に対応して
いません。保存済みチャットはローカル JSONL のリプレイとして再生できます。

## インストール

### リポジトリ同梱のビルドを使う

リポジトリ直下の `dist/` に、バージョン `0.1.0` の開発用ビルドを同梱しています。
2026-12-17 に `codex/obs-video-streaming-v3` の最新ソースから再ビルドした、
第3版の動画配信を含むビルドです。いずれもコード署名・公証を行っていないため、
内容と配布元を確認してから使用します。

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

`dist/windows/NicoFlow_0.1.0_x64.exe` は NSIS インストーラではなく、
`x86_64-pc-windows-msvc` 向けの release 実行ファイルです。macOS からは次のように
生成しています。

```bash
cd src-tauri
cargo xwin build --release --target x86_64-pc-windows-msvc
```

信頼できるインストーラを配布するには、コード署名と公証が必要です。
[署名と公証](SIGNING.md) を参照してください。

## 初回起動

1. NicoFlow を起動します。
2. `配信スタジオ` の `OBS Hidden Studio` をオンにします。
3. OBS がインストール済みで未起動なら、NicoFlow が OBS を自動起動します。
4. `OBS` が `接続済み` になり、OBS のウィンドウが裏へ隠れるまで待ちます。
5. 初回だけ `OBS を表示` を押し、OBS の配信先、シーン、映像、音声を設定します。
6. NicoFlow に戻り、`配信 / リプレイ URL` に今回の配信の YouTube Live URL を
   貼ります。配信ごとに URL は変わるため、前回の URL が残っている場合は現在の
   `https://www.youtube.com/live/VIDEO_ID` へ更新します。
7. `開始` を押し、`配信スタジオ` の `配信開始` を押します。

![OBS の自動起動と接続が完了した配信スタジオ](images/studio-ready.png)

`配信スタジオ` には、OBS、配信、画像の状態と、`配信を準備`、`配信開始`、
`配信終了`、`OBS を表示` が表示されます。OBS の準備に時間がかかる場合や、
更新・権限などのダイアログが出た場合は、必ず `OBS を表示` から内容を確認します。
NicoFlow は OBS のダイアログを自動操作しません。

自分で先に OBS を起動している場合、NicoFlow はその OBS へ接続しますが、所有プロセス
としては扱いません。その OBS は自動で隠さず、NicoFlow を終了しても残ります。

`OBS Hidden Studio` をオフにすると、従来のコメント配信だけを使う安全な状態へ戻せます。
Studio の準備に失敗した場合も、オフのまま既存のプレビューとコメント機能を利用できます。

### 動画配信を使う場合（第3版）

動画配信は OBS Studio 31 / 33、macOS 12.5 以降または Windows 11 が対象です。
OBS の配信先と土台にするシーンを設定した後、`配信スタジオ` の `配信映像` で設定します。

1. `動画配信` をオンにし、初回の `映像・音声の取得条件` を確認して同意します。
2. `配信方法` で `カメラ`、`画面`、`ウィンドウ` を選び、`土台にするシーン` を確認して
   `構成を反映` を押します。
3. `メイン映像` の `候補更新` から対象を選び、`この映像を使う` を押します。
4. 必要なら `カメラオーバーレイ` と `マイク` を追加します。
5. `映像を準備` を押し、`映像プレビュー` に配信したい映像とコメント、画像が表示される
   ことを確認します。

macOS で画面またはウィンドウを使う場合は、OBS 側で対象を選ぶ手順があります。
[OBS の設定](OBS.md#macos-の画面ウィンドウ) を参照してください。

配信中に変更できるのはマイクの `ミュート` だけです。映像対象や土台シーンを変える
場合は、`配信終了` を押してから操作します。`動画配信` をオフにすると、移設した
コメント・画像を元のシーン構成へ戻します。

第3版の実機検証は画面・ウィンドウ経路と限定公開配信までで、実カメラ、実ゲーム映像、
実音声と視聴者側 A/V 同期は未確認です。詳細は
[macOS 受け入れ記録](MACOS_V3_ACCEPTANCE.md) と
[Windows 11 受け入れ記録](WINDOWS_11_V3_ACCEPTANCE.md) を参照してください。

## 最初に動作確認する

配信へ接続する前に、NicoFlow の `デモ` を押します。30 秒間、通常コメントと
サンプルのスーパーチャットがプレビューへ流れます。

確認する項目は次のとおりです。

- アプリ内プレビューにコメントが流れる。
- `受信` と `送信` の数値が増える。
- `テスト` から送ったコメントがプレビューへ表示される。
- OBS の映像に同じコメントが表示される。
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

1. 配信中なら `配信終了` を押します。
2. NicoFlow を終了します。ウィンドウを閉じただけではトレイに残るため、トレイメニュー
   から `終了` を選びます。NicoFlow が起動した OBS も一緒に終了します。
3. 自分で先に起動した OBS を使っていた場合は、その OBS を別途終了します。
4. macOS では `Applications`、Windows では `アプリと機能` からアプリを削除します。
5. 設定も削除する場合は、上記の `NicoFlow` 設定ディレクトリを削除します。

手動設定で作成した `NicoFlow` ブラウザソースは、NicoFlow を削除しても残ります。
必要に応じて OBS 側で削除してください。
