# NicoFlow

YouTube Live のコメントを、OBS のブラウザソース上でニコニコ風に流す Windows /
macOS 向けデスクトップアプリです。OBS を起動して NicoFlow に配信 URL を貼ると、
アプリ内プレビューと OBS 出力が同じ描画コードでコメントを表示します。

> **重要:** 現在の NicoFlow は、YouTube Web クライアントの Innertube
> エンドポイントから公開チャットを取得します。これは公式に文書化された API
> ではなく、YouTube の利用条件と衝突する可能性や、予告なく利用できなくなる
> 可能性があります。利用時点の条件を確認し、判断と責任は配信者が負ってください。
> 配信前には [docs/TOS.md](docs/TOS.md) もお読みください。

NicoFlow は YouTube、Google、OBS から承認または提携を受けていません。YouTube
や OBS のロゴを使用せず、Google ログインや YouTube API キーも要求しません。

## できること

- 現在の OBS シーンに `NicoFlow` ブラウザソースを作成または更新する。
- 流れるコメント、固定コメント、色指定、スーパーチャットをニコニコ風に描画する。
- 保存済みの JSONL チャットを、記録した時刻に合わせてネットワークなしで再生する。
- 最後に使用した配信 URL を保存し、次回起動時に自動接続する。
- OBS を再読み込みせず、速さ、大きさ、密度、透明度、色、フォント、フィルタ、
  コメント設定を即時反映する。
- 一時停止ホットキー、トレイ操作、テストコメント、クリア、7 項目の診断を提供する。
- 受信、送信、フィルタ、ドロップ、OBS 表示、キュー、表示遅延を表示する。
- ローカルサーバを `127.0.0.1` だけで待ち受ける。
- 署名済みリリースでは、起動時に 1 日 1 回だけ更新を確認する。
- テレメトリやクラッシュレポートを送信しない。

## 必要環境

- Windows 10 1809 以降、Windows 11、または macOS 12 以降
- OBS Studio 28 以降。OBS に含まれるブラウザソースと obs-websocket を使用する。
- Google ログインなしで閲覧できる、公開中の YouTube Live 配信
- コメント受信中のインターネット接続

ログイン必須の配信、メンバー限定チャット、公式 Data API モードは現在のリリース
では未対応です。YouTube の VOD を自動取得する機能もありません。保存済みチャットは
ローカルのリプレイファイルとして再生できます。

## すぐに使う

1. OBS を起動し、コメントを出したいシーンを開く。
2. NicoFlow を起動する。
3. YouTube Live の URL を貼り、`開始` を押す。
4. 自動設定に成功したら、OBS に `NicoFlow` ブラウザソースができていることを
   確認する。現在のキャンバスサイズで作成され、位置 `0,0` に置かれる。
5. 自動設定に失敗したら [docs/OBS.md](docs/OBS.md) を開き、
   `手動設定用 URL` をコピーして OBS のブラウザソースへ貼る。

ソースは現在のシーンへ追加されます。別のシーンへ切り替えたときにコメントを
出すには、そのシーンにもソースを追加するか、ソースを含むシーンをネストします。

## 日常の操作

メイン画面では次の操作ができます。

- `開始` / `停止` / `デモ`。`デモ` は 30 秒の決定的なサンプルを流す。
- `一時停止` / `テスト` / `クリア`
- 速さ、大きさ、密度、不透明度のスライダー
- フォント、作者名、縁取り、レーン、色、単色指定
- スーパーチャット、メンバー通知、コマンド、連投抑制、NG ワード / ユーザー
- `診断`。インターネット、ページ、継続トークン、1 回のポーリング、フォント、
  OBS、ローカルポートを確認する。
- OBS の自動設定、または手動設定用 URL

`Ctrl+Shift+P` または `Cmd+Shift+P` で一時停止 / 再開します。メインウィンドウを
閉じても NicoFlow はトレイに残ります。トレイメニューから表示、一時停止、
クリア、終了を選べます。

### 保存済みチャットのリプレイ

URL 欄へ `replay:///絶対パス/chat.jsonl` を入力して `開始` を押すと、ローカルの
JSONL を先頭から再生し、最後の行の後に `配信終了` へ移ります。ファイルを開く以外の
ネットワークアクセスは行いません。Windows では
`replay://C:/Users/name/chat.jsonl` のように指定できます。

各行は `offsetMs` と Innertube の action を持つ JSON オブジェクトです。途中の空行は
無視され、`offsetMs` は増加している必要があります。

```json
{"offsetMs":0,"action":{"addChatItemAction":{"item":{"liveChatTextMessageRenderer":{"id":"message-1","authorExternalChannelId":"viewer-1","authorName":{"simpleText":"みかん"},"message":{"runs":[{"text":"こんにちは"}]}}}}}}
{"offsetMs":1200,"action":{"markChatItemAsDeletedAction":{"targetItemId":"message-1"}}}
```

`testdata/replay_chat.jsonl` に、通常コメント、スーパーチャット、削除、終了を含む
短い例があります。リプレイ由来のコメント ID と作者 ID には `replay:` が付きます。

### コメントコマンド

コマンド解釈は既定でオフです。有効にすると、コメント先頭で次のトークンを
使用できます。

```text
/big /small
/ue /shita /naka
/red /blue /green /yellow /purple /cyan /white /black
/color #RRGGBB
/@8
```

`/big /red 草` のように組み合わせられます。解釈できないトークンは本文として
そのまま表示されます。

## ソースからビルド

Rust 1.77 以降と Tauri 2 CLI を用意します。

```bash
cargo install tauri-cli --version "^2" --locked
```

デスクトップアプリをビルドします。

```bash
cd src-tauri
cargo tauri build --debug
```

debug 成果物は `src-tauri/target/debug/bundle/` 以下へ生成されます。配布用の
release ビルドは次のとおりです。

```bash
cd src-tauri
cargo tauri build
```

`.github/workflows/ci.yml` は、それぞれの GitHub ランナー上で macOS DMG と
Windows NSIS をネイティブビルドします。署名情報はローカルビルドでは不要ですが、
信頼できるインストーラを公開する前に必要です。
[docs/SIGNING.md](docs/SIGNING.md) を参照してください。

署名済みの更新配布では `.github/workflows/release-updater.yml` を使い、
`latest.json` と updater artifact を生成します。鍵、GitHub 変数、Release の公開順序は
[docs/UPDATER.md](docs/UPDATER.md) にあります。

## テスト

リポジトリのルートから次を実行します。

```bash
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cd ..
node --test overlay/
for file in overlay/*.js web/*.js; do node --check "$file"; done
```

デスクトップシェルなしでも描画を確認できます。

```bash
python3 -m http.server 8000
```

- デモ: <http://127.0.0.1:8000/overlay/?demo=1>
- 描画ベンチマーク: <http://127.0.0.1:8000/overlay/?bench=1>

## インストーラの注意

公開するリリースは署名と公証を行う必要があります。ローカルビルドなど未署名の
インストーラでは、OS が警告を出す場合があります。

- Windows SmartScreen が不明な発行元の警告を出す場合は、入手元を確認してから
  `詳細情報`、`実行` を選ぶ。
- macOS が未署名アプリを止める場合は、信頼できるローカルビルドに限って
  アプリを右クリックして `開く` を選ぶか、次を実行して quarantine 属性を外す。
  `xattr -d com.apple.quarantine /Applications/NicoFlow.app`
- 信頼できない入手元の Gatekeeper を回避しない。

未署名成果物を公式リリースとして公開しないでください。署名と公証の手順は
[docs/SIGNING.md](docs/SIGNING.md) にあります。

## 設定とプライバシー

NicoFlow は設定とログをユーザーごとのアプリケーションディレクトリへ保存します。

- macOS: `~/Library/Application Support/NicoFlow/config.json`
- Windows: `%APPDATA%\NicoFlow\config\config.json`

`ログを開く` は設定ファイルと同じ階層の `logs` ディレクトリを開きます。コメント
本文は既定でログへ書き込みません。公開チャットは表示のためにだけ処理し、アカウント
連携や分析サービスは提供しません。設定 JSON が壊れている場合は退避ファイルを作り、
既定値で起動します。

## 文書

- [OBS の設定とトラブルシューティング](docs/OBS.md)
- [YouTube の利用条件とデータ取扱い](docs/TOS.md)
- [署名と公証](docs/SIGNING.md)
- [自動更新と署名鍵の運用](docs/UPDATER.md)
- [人間による確認待ち](PENDING_HUMAN.md)

## ライセンス

MIT。[LICENSE](LICENSE) を参照してください。
