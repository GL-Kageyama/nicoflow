# Decisions

設計文書にない実装上の選択を記録する。

- `futures-util` を追加した。axum の WebSocket を送受信する `SinkExt` / `StreamExt` を直接利用するため。TLS は追加せず、機能は `sink` のみに限定する。
- `tauri-plugin-global-shortcut` を追加した。仕様が必須とする OS 全体の `Ctrl/Cmd+Shift+P` は Tauri 標準 API だけでは実装できず、承認済みクレート一覧にも同等機能がないため。
- キャンセルは承認済みクレートだけで構成するため `Arc<AtomicBool>` と短周期の非同期待機で実装した。`tokio-util` の追加を避けつつ、resolve / poll / backoff の各待機中に停止できる。
- コマンドの最終描画判断は overlay の既存決定論的パーサに残した。凍結された `ChatComment` / WS 契約には `CommandSpec` フィールドがなく、サーバで本文を書き換えると元のコマンド情報と runs が失われるため。Rust pipeline は同じ構文を検証し、コマンドだけの空本文を除外する。
- GUI のデモ開始は凍結された `connect(url)` IPC を維持し、内部専用 URL `mock://demo` で mock source を選択する。native preview は server mock を WS で受け取るため `demo=1` を外し、ブラウザ fallback のみ従来の local demo を使う。
- doctor のフォント判定は Rust ではなく GUI が `FontFaceSet` を調べて結果を差し替える。WebView のフォント状態は Rust から観測できず、推測で成功扱いにすると診断の意味がなくなるため。
- 再接続のバックオフは乱数を使わず、試行回数から 80〜120% の決定的ジッタを作る。上限は仕様どおり 60 秒に固定する。
- overlay の静的 JS / CSS は `/overlay/{file}` とルート直下 `/{file}` の両方でトークンなしに配信する。`/overlay` の相対 URL 解決ではルート直下を要求し、資産 URL はクエリのトークンを継承しないため。HTML と WS は引き続きトークン必須。
- `obws` は 0.14 に固定する。0.15 は Rust 1.89 を要求する一方、プロジェクトの `rust-version` は 1.77 であり、0.14 は Rust 1.70 以上で必要な obs-websocket v5 API を提供するため。
- OBS のシーンアイテムは `obws` / obs-websocket の仕様に従い、index `0` を最背面、`GetSceneItemList` の要素数 - 1 を最前面として扱う。実 OBS での目視確認は T1 として `PENDING_HUMAN.md` に残す。
- token 変更時は設定保存と config イベント配信を先に完了し、その後で OBS URL 更新を待つ。OBS 未起動・接続失敗は設定保存自体を失敗させず、ログだけ残して手動 URL 経路を維持する。起動時の port 代替は AppState 構築前に確定するため、最初の OBS URL から新ポートを使う。
- `tauri-plugin-updater` は 2.12.0 に固定する。2.14 系は Rust 1.90 を要求するが、このプロジェクトの MSRV は Rust 1.77 であり、2.12.0 が必要な updater API と `requireSignedVersion` を備えるため。
- updater endpoint と公開鍵は build 時の `NICOFLOW_UPDATER_ENDPOINT` / `NICOFLOW_UPDATER_PUBKEY` から取得し、両方が揃う場合だけ plugin を登録する。開発ビルドや未設定 CI に空の endpoint でネットワーク試行をさせないため。
- 更新確認は設定ディレクトリの `update-state.json` で 24 時間に制限する。起動時とインストール直前の両方で `Live` を拒否し、確認中に配信が始まった場合も通知を抑制する。
- 更新通知は event だけに依存せず、バックエンドにも保留通知を置く。起動時チェックが WebView の event 購読より先に完了しても、初期化時に IPC で取得してダイアログを表示できるため。
- `createUpdaterArtifacts` は通常 CI に含めず、署名 secrets を要求する手動リリース workflow だけで有効にする。通常の push / pull request が更新署名鍵なしで失敗したり、未署名配布物を誤って公開対象にしたりしないため。
- 更新 endpoint は GitHub Releases の `latest.json` とし、配布 workflow は Release を作成しない。公開操作と署名資格情報の管理は人間に残し、ローカル実行では外向き操作を行わないため。
- スパチャのティア推定、ピン時間、前景色、スクロール装飾幅は `overlay/superchat.js` の純粋関数へ分離する。DOM テスト環境を追加せずに色の大文字小文字・不正値・最大ピン時間・余白幅を決定的に検証するため。
- ピン枠は固定 top 座標の計算ではなく、0 から `maxPins` 枚を縦に積む専用 flex レイヤーで配置する。カード本文が伸びても重ならず、画面高が小さい場合も順序を保てるため。
- overlay 側にも削除 ID と BAN 作者の LRU tombstone を持つ。サーバの tombstone が正だが、同一 WS 接続内で削除後に重複 chat が届いた場合も表示を復活させず、`known` の残存 ID を 4096 件で抑えるため。
- 固定コメント削除時のレーン帯は、削除直後ではなく 150ms フェード後に残存固定コメントから再構築する。フェード中のカードへスクロールが重ならず、不要な予約も残さないため。固定コメントの期限切れは即時再構築する。
- VOD リプレイは凍結済みの `source.kind = replay` / `source.replayPath` を使い、ローカルの JSONL を `source/replay.rs` で再生する。OBS から VOD の再生位置を取得する契約がなく、`get_live_chat_replay` へ渡す `videoOffsetTimeMsec` を決められないため、保存済み action の `offsetMs` を基準にしたオフライン再生とする。
- リプレイは既存の `connect(url)` IPC を変えず、内部専用 URL `replay:///absolute/path.jsonl` で開始する。設定キーも IPC も増やさず、最後の URL として保存することで自動接続にも同じ経路を使えるため。Windows の絶対パスは `replay://C:/...` として扱う。
- リプレイ JSONL は 1 行につき `{"offsetMs": 0, "action": {...Innertube action...}}` とし、`offsetMs` は単調増加に限定する。既存の `parse_actions` を再利用し、コメント、スーパーチャット、削除、作者削除を同じ pipeline へ流すため。ファイルは 1 行ずつ読み、長時間分でも全行をメモリへ保持しない。
- リプレイ由来のコメント ID と作者 ID は既存の `yt:` 接頭辞を `replay:` に置き換える。ライブ source と tombstone / BAN の ID を衝突させず、凍結型の `CommentId` / `AuthorId` の出所接頭辞規則を守るため。
- 公式 Data API モードは実装しない。API キーの入力・安全な保存、認証方式、クォータ表示のいずれにも凍結済み設定キーがなく、`source.kind` と設定スキーマを変更しない限りユーザーがモードを構成できないため。M6 の任意タスクとして、契約を変えずに提供可能かを照合した結果をここに記録する。
- Windows の OBS プロセス検出は `tasklist` 子プロセスではなく Toolhelp32 を使う。
  `windows_subsystem = "windows"` のアプリから `tasklist` の標準入力を継承すると、
  `studio_prepare` が `Launching` のまま停止する実機不具合があり、子プロセスの
  標準入出力・ローカライズ・セキュリティ製品の影響を避ける必要があるため。
- Windows の OBS 表示・最小化・注意状態検知は PowerShell + `Add-Type` ではなく
  Win32 API を直接呼ぶ。PowerShell子プロセスが終了せず `OBS を表示` が待機した実機
  不具合があり、復旧操作を外部スクリプト実行ポリシーへ依存させないため。
  前面化は対象PIDの `OBS ...` メインウィンドウだけを操作し、GDI、Qt titlebar、
  統計などの補助ウィンドウは対象外にする。
- Studio準備はUI全体のBusyにせずバックグラウンド化し、`OBS を表示` と
  feature flag無効化を常に操作可能にする。切替操作が終わらないとユーザーが
  OBS確認やロールバックへ進めないため。表示IPCには3秒のUIウォッチドッグを置く。
- JPEGサムネイルの一時ファイルは読み書き可能なハンドルで `sync_all()` する。
  Windowsでは読み取り専用ハンドルのFlushFileBuffersが失敗し、通常取込でも
  サムネイルだけが生成されない実機差があったため。
- リプレイURLはmacOSの `replay:///Users/...` とWindowsの `replay://C:/...` を
  両方文書化する。画面の例はOS固有のパスを断定せず `replay://...` と表示する。
- `OBSを表示`はプロセス存在だけで成功扱いにせず、メインウィンドウのactivate成功と
  短時間の生存確認まで行う。Windowsでは起動直後の`WINDOW_UNSUPPORTED`と、終了途中の
  旧PIDが一時的に残る競合を実機確認したため。旧PIDが消えた場合は新規所有OBSを起動する。
- reconnect成功時のsnapshotは、その時点の`ObsProcessManager`所有PIDを再同期する。
  既存ユーザーOBSへの接続では所有PIDを付けず、NicoFlowが起動した`Child`だけを保持する。
- Windowsの`canonicalize`が返す`\\?\C:\...`拡張長パスをOBSへそのまま渡す。UNCの取込元
  パスはファイル読込にだけ使い、OBSには`NicoFlow\data\studio\images`配下の
  canonicalize済み管理パスだけを公開する。
- GitHub Actionsのcheckoutは`actions/checkout@v6.0.3`へ固定する。このリポジトリは
  Git SHA-256 object formatを使うため、`@v5`がSHA-1で初期化して
  `mismatched algorithms: client sha1; server sha256`により全ジョブのcheckoutに
  失敗した。v6.0.3はSHA-256リポジトリのcheckout初期化に対応している。
- CIのNode.jsは24へ固定し、`actions/setup-node@v6`を使う。Node.js 20ではWindows
  Runnerの`node --test`がglob引数をローカルNode.js 24と同じようには解決せず、
  フロントテストが失敗したため。プロジェクトの実行要件はNode.js 20以降のままとする。
- 通常のpush / pull request CIは未署名のWindows NSISとmacOS DMGだけをビルドする。
  標準CIへApple証明書secretsを渡すと、無効な`APPLE_CERTIFICATE`が設定されている場合に
  `security import`で失敗し、コード検証まで到達できないため。署名・公証・更新は
  資格情報を要求する専用のrelease-updater workflowで行う。
- artifact uploadは`actions/upload-artifact@v6`へ固定する。v4はNode.js 20 runtimeを
  指定しており、Node.js 24 runnerでdeprecation警告になるため。

