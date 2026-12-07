# M3 Plan

| タスク | 完了条件 | 検証方法 |
|---|---|---|
| 3-1 obs.rs + mock | `ensure` がソース作成・同一 URL・URL 更新・シーン未配置へ冪等に収束 | インメモリ transport の単体テスト |
| 3-2 資格情報検出 | OBS websocket 設定から enabled / port / password を安全に読み、失敗を手動へ分類 | パス指定の検出テスト、redaction テスト |
| 3-3 GUI フォールバック | 「OBS に追加」で実 ensure を実行し、Ready / Manual / 理由を表示。URL をコピー可能 | JS syntax + Tauri IPC 結合 + ブラウザ fallback 表示 |
| 3-4 index 方向確定 | `GetSceneItemList` の要素数 - 1 を最前面として固定し、実機未確認を明記 | transport 操作ログ + `DECISIONS.md` + `PENDING_HUMAN.md` |
| 3-5 endpoint 更新 | port / token 変更後、既存 OBS ソース URL を再 ensure で更新 | token 変更テスト + state URL テスト |

## M3 受け入れ

- モックで `ensure` の冪等性テストが緑
- 実 OBS では 1 クリックでブラウザソースが作られ、最前面・0,0・有効になる（環境に OBS が無いため人間確認）
- 自動設定に失敗した場合は手動 URL コピー UI と修正理由が出る
- port / token 変更後に OBS ソース URL が更新される
- `cargo fmt --check` / `clippy -D warnings` / `cargo test` / `node --test overlay/` / debug bundle が緑
