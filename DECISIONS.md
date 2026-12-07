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

