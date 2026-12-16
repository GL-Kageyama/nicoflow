# NicoFlow

YouTube Live のコメントを、OBS のブラウザソース上でニコニコ風に流す
Windows / macOS 向けデスクトップアプリです。NicoFlow から OBS を裏方として起動し、
コメント表示、画像差し替え、配信開始・停止、表示復旧に加え、第3版ではカメラ・画面・
ウィンドウとマイクを使った動画配信の準備まで操作できます。

![NicoFlow の配信スタジオ](docs/images/studio-ready.png)

> **注意:** NicoFlow は YouTube Web クライアントの Innertube エンドポイントから
> 公開チャットを取得します。これは公式に文書化された API ではありません。
> YouTube の利用条件と衝突する可能性や、予告なく利用できなくなる可能性があります。
> 配信前に [利用条件とデータ取扱い](docs/TOS.md) を確認してください。

NicoFlow は YouTube、Google、OBS から承認または提携を受けていません。

初めて配信する場合は、[YouTube Studio + OBS + NicoFlow の配信開始ガイド](docs/LIVE_SETUP.md)
を上から順に進めてください。Windows 11で起動、復旧、終了まで確認する場合は
[Windows 11 運用手順](docs/WINDOWS_11_RUNBOOK.md) を使用してください。

## 特長

- YouTube Live のコメントを、固定コメントやスーパーチャットを含めて描画する
- NicoFlow から OBS を自動起動し、準備後に非表示にする
- NicoFlow から配信を開始・停止し、必要なときは `OBS を表示` で復旧する
- 配信を止めずに管理画像を差し替え、履歴から直前の画像へ戻す
- カメラ、画面、ウィンドウからメイン映像を選び、任意でカメラオーバーレイとマイクを追加して OBS の専用シーンで合成する（第3版）
- 配信前に映像プレビューで合成結果を確認し、配信中はマイクのミュートを切り替える（第3版）
- 動画配信をオフにすると、移設したコメント・画像を元のシーン構成へ戻す（第3版）
- OBS の現在のシーンへブラウザソースを自動作成する
- アプリ内プレビューと OBS 出力で同じ描画コードを使う
- 速さ、文字サイズ、密度、透明度、色、フォントなどを再読み込みなしで変更する
- NG ワード、NG ユーザー、連投抑制、コメントコマンドに対応する
- 保存済みの JSONL チャットをネットワークなしで再生する
- 一時停止、テストコメント、クリア、診断、トレイ操作を用意する
- テレメトリやクラッシュレポートを送信しない

## 必要環境

- Windows 11（実機検証済み）、Windows 10 1809以降（未検証）、または macOS 12 以降
- OBS Studio 28 以降（第3版の動画配信は OBS Studio 31 / 33、macOS 12.5 以降または Windows 11）
- ログインなしで閲覧できる公開中の YouTube Live 配信
- コメント受信中のインターネット接続

ログイン必須の配信、メンバー限定チャット、VOD の自動取得、公式 Data API
モードには対応していません。保存済みチャットはローカルのリプレイ機能で再生できます。

第3版の動画配信は限定公開配信と画面・ウィンドウ経路まで実機確認していますが、
実カメラ・実ゲーム映像・制御した実音声と視聴者側の A/V 同期は未確認です。
検証状況は [macOS 受け入れ記録](docs/MACOS_V3_ACCEPTANCE.md) と
[Windows 11 受け入れ記録](docs/WINDOWS_11_V3_ACCEPTANCE.md) に記録しています。

## はじめかた

1. NicoFlow を起動します。
2. `OBS Hidden Studio` をオンにします。OBS が無ければ NicoFlow が起動します。
3. OBS が `接続済み` になるまで待ちます。初回だけ `OBS を表示` から
   配信先、映像、音声を設定します。
4. 動画配信を使う場合は `配信映像` の `動画配信` をオンにし、`配信方法` と
   `土台にするシーン` を選んで `構成を反映`、`メイン映像` を選びます。必要なら
   カメラオーバーレイとマイクを追加して `映像を準備` を押し、`映像プレビュー` で
   合成結果を確認します。
5. 必要なら `スロットを追加` から画像を登録します。
6. `配信 / リプレイ URL` に公開中の YouTube Live URL を貼り、`開始` を押します。
7. `配信開始` を押します。終了時は `配信終了` を押してから NicoFlow を終了します。

NicoFlow が起動した OBS は、NicoFlow の終了時に一緒に終了します。自分で先に起動した
OBS は NicoFlow の所有物として扱わず、終了時にも残します。詳細は
[配信開始ガイド](docs/LIVE_SETUP.md) と [導入ガイド](docs/GETTING_STARTED.md) にあります。

動作確認だけを行う場合は `デモ` を押します。30 秒間、サンプルコメントが
アプリ内プレビューへ流れます。

## インストール

リポジトリには、すぐに試せる未署名の開発用ビルドを `dist/` に同梱しています。
2026-12-17 に `codex/obs-video-streaming-v3` の最新ソースから再ビルドした、
第3版の動画配信を含むビルドです。

| OS | ビルド成果物 | 補足 |
|---|---|---|
| macOS 12 以降 | [`NicoFlow_0.1.0_aarch64.dmg`](dist/macos/NicoFlow_0.1.0_aarch64.dmg) | Apple Silicon 用。Intel Mac は非対応 |
| Windows 11 x64（Windows 10は未検証） | [`NicoFlow_0.1.0_x64.exe`](dist/windows/NicoFlow_0.1.0_x64.exe) | インストール不要のポータブル実行ファイル |

macOS では DMG を開き、`NicoFlow.app` を `Applications` へ移動します。Windows では
EXE を任意のフォルダへ置いて起動します。Windows 10 / 11 では WebView2 Runtime が
必要です。通常は OS に含まれています。

成果物はコード署名・公証を行っていないため、Gatekeeper または SmartScreen の
警告が表示されることがあります。内容と配布元を確認できない場合は実行しないで
ください。ハッシュ値と検証方法は [`dist/README.md`](dist/README.md) に記載しています。

## 画面と操作

`配信 / リプレイ URL` では、YouTube Live の開始・停止とローカルリプレイを
切り替えます。右側の `流し方` で速さ、大きさ、密度、不透明度を調整できます。
`配信スタジオ` の `配信映像` では、`動画配信` の有効化、配信方法・メイン映像・
カメラオーバーレイ・マイクの選択、映像プレビューと準備を操作します。

![デモコメントを表示したプレビュー](docs/images/comment-overlay.png)

詳細設定、コマンド、リプレイ JSONL、診断、トレイ操作については
[使い方](docs/USAGE.md) を参照してください。

## ドキュメント

| やりたいこと | ドキュメント |
|---|---|
| 同梱ビルドの種類とハッシュ値を確認する | [配布ビルド](dist/README.md) |
| Windows 11で起動、OBS復旧、配信、終了を確認する | [Windows 11 運用手順](docs/WINDOWS_11_RUNBOOK.md) |
| YouTube Studio から OBS、NicoFlow まで配信を始める | [配信開始ガイド](docs/LIVE_SETUP.md) |
| インストールして最初の配信に接続する | [導入ガイド](docs/GETTING_STARTED.md) |
| 日常の操作と設定項目を確認する | [使い方](docs/USAGE.md) |
| OBS の自動起動・表示復旧・手動設定を確認する | [OBS の設定](docs/OBS.md) |
| 第3版の動画配信の要件と対応範囲を確認する | [第3版 OBS 動画配信 要件](docs/OBS_VIDEO_STREAMING.md) |
| 第3版の実機検証状況を確認する | [macOS 受け入れ記録](docs/MACOS_V3_ACCEPTANCE.md) / [Windows 11 受け入れ記録](docs/WINDOWS_11_V3_ACCEPTANCE.md) |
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
node --test overlay/*.test.js scripts/*.test.mjs web/*.test.mjs
for file in overlay/*.js web/*.js scripts/*.mjs; do node --check "$file"; done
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
