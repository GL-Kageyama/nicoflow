# Decisions

設計文書にない実装上の選択を記録する。

- `futures-util` を追加した。axum の WebSocket を送受信する `SinkExt` / `StreamExt` を直接利用するため。TLS は追加せず、機能は `sink` のみに限定する。
- `tauri-plugin-global-shortcut` を追加した。仕様が必須とする OS 全体の `Ctrl/Cmd+Shift+P` は Tauri 標準 API だけでは実装できず、承認済みクレート一覧にも同等機能がないため。
- キャンセルは承認済みクレートだけで構成するため `Arc<AtomicBool>` と短周期の非同期待機で実装した。`tokio-util` の追加を避けつつ、resolve / poll / backoff の各待機中に停止できる。

