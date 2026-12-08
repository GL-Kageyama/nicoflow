# NicoFlow

YouTube Live のコメントを、OBS のブラウザソース上でニコニコ風に流す
Windows / macOS 向けデスクトップアプリです。配信 URL を貼るだけで、自動設定に
対応した OBS シーンへコメント用ソースを追加できます。

![NicoFlow のメイン画面](docs/images/main-window.png)

> **注意:** NicoFlow は YouTube Web クライアントの Innertube エンドポイントから
> 公開チャットを取得します。これは公式に文書化された API ではありません。
> YouTube の利用条件と衝突する可能性や、予告なく利用できなくなる可能性があります。
> 配信前に [利用条件とデータ取扱い](docs/TOS.md) を確認してください。

NicoFlow は YouTube、Google、OBS から承認または提携を受けていません。

初めて配信する場合は、[YouTube Studio + OBS + NicoFlow の配信開始ガイド](docs/LIVE_SETUP.md)
を上から順に進めてください。

## 特長

- YouTube Live のコメントを、固定コメントやスーパーチャットを含めて描画する
- OBS の現在のシーンへブラウザソースを自動作成する
- アプリ内プレビューと OBS 出力で同じ描画コードを使う
- 速さ、文字サイズ、密度、透明度、色、フォントなどを再読み込みなしで変更する
- NG ワード、NG ユーザー、連投抑制、コメントコマンドに対応する
- 保存済みの JSONL チャットをネットワークなしで再生する
- 一時停止、テストコメント、クリア、診断、トレイ操作を用意する
- テレメトリやクラッシュレポートを送信しない

## 必要環境

- Windows 10 1809 以降、Windows 11、または macOS 12 以降
- OBS Studio 28 以降
- ログインなしで閲覧できる公開中の YouTube Live 配信
- コメント受信中のインターネット接続

ログイン必須の配信、メンバー限定チャット、VOD の自動取得、公式 Data API
モードには対応していません。保存済みチャットはローカルのリプレイ機能で再生できます。

## はじめかた

1. OBS を起動し、コメントを表示するシーンを開きます。
2. NicoFlow を起動し、`配信 / リプレイ URL` に公開中の YouTube Live URL を貼ります。
3. `開始` を押します。
4. OBS に `NicoFlow` ブラウザソースが作成されたことを確認します。

自動設定に失敗した場合は、`手動設定用 URL` を OBS のブラウザソースへ貼ってください。
初回起動から OBS 設定までの詳細は [導入ガイド](docs/GETTING_STARTED.md) にあります。

動作確認だけを行う場合は `デモ` を押します。30 秒間、サンプルコメントが
アプリ内プレビューへ流れます。

## インストール

リポジトリには、すぐに試せる未署名の開発用ビルドを `dist/` に同梱しています。

| OS | ビルド成果物 | 補足 |
|---|---|---|
| macOS 12 以降 | [`NicoFlow_0.1.0_aarch64.dmg`](dist/macos/NicoFlow_0.1.0_aarch64.dmg) | Apple Silicon 用。Intel Mac は非対応 |
| Windows 10 / 11 x64 | [`NicoFlow_0.1.0_x64.exe`](dist/windows/NicoFlow_0.1.0_x64.exe) | インストール不要のポータブル実行ファイル |

macOS では DMG を開き、`NicoFlow.app` を `Applications` へ移動します。Windows では
EXE を任意のフォルダへ置いて起動します。Windows 10 / 11 では WebView2 Runtime が
必要です。通常は OS に含まれています。

成果物はコード署名・公証を行っていないため、Gatekeeper または SmartScreen の
警告が表示されることがあります。内容と配布元を確認できない場合は実行しないで
ください。ハッシュ値と検証方法は [`dist/README.md`](dist/README.md) に記載しています。

## 画面と操作

`配信 / リプレイ URL` では、YouTube Live の開始・停止とローカルリプレイを
切り替えます。右側の `流し方` で速さ、大きさ、密度、不透明度を調整できます。

![デモコメントを表示したプレビュー](docs/images/comment-overlay.png)

詳細設定、コマンド、リプレイ JSONL、診断、トレイ操作については
[使い方](docs/USAGE.md) を参照してください。

## ドキュメント

| やりたいこと | ドキュメント |
|---|---|
| 同梱ビルドの種類とハッシュ値を確認する | [配布ビルド](dist/README.md) |
| YouTube Studio から OBS、NicoFlow まで配信を始める | [配信開始ガイド](docs/LIVE_SETUP.md) |
| インストールして最初の配信に接続する | [導入ガイド](docs/GETTING_STARTED.md) |
| 日常の操作と設定項目を確認する | [使い方](docs/USAGE.md) |
| OBS の自動設定・手動設定を確認する | [OBS の設定](docs/OBS.md) |
| 表示や接続の問題を解決する | [トラブルシューティング](docs/TROUBLESHOOTING.md) |
| YouTube の利用条件とデータ取扱いを確認する | [利用条件とデータ取扱い](docs/TOS.md) |
| 署名済みインストーラを作る | [署名と公証](docs/SIGNING.md) |
| 自動更新を配布する | [自動更新と署名鍵の運用](docs/UPDATER.md) |

## 開発

Rust 1.77 以降と Tauri 2 CLI が必要です。テストには Node.js 20 以降も使用します。

```bash
cargo install tauri-cli --version "^2" --locked
cd src-tauri
cargo tauri dev
```

主要な検証コマンドは次のとおりです。

```bash
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cd ..
node --test overlay/ scripts/
for file in overlay/*.js web/*.js; do node --check "$file"; done
```

プラットフォーム別の前提条件、debug / release ビルド、成果物の場所は
[導入ガイド](docs/GETTING_STARTED.md#ソースからビルド) にまとめています。

## プライバシー

設定とログはユーザーごとのアプリケーションディレクトリへ保存します。コメント本文は
既定でログへ書き込みません。公開チャットは表示のためにだけ処理し、アカウント連携や
分析サービスは提供しません。詳しくは [利用条件とデータ取扱い](docs/TOS.md) を
参照してください。

## ライセンス

MIT License。[LICENSE](LICENSE) を参照してください。
