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

