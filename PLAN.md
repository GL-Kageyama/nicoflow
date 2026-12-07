# M1 Plan

| タスク | 完了条件 | 検証方法 |
|---|---|---|
| 1-1 Tauri 雛形 | Tauri v2 のウィンドウ定義と起動経路 | `cargo metadata` / debug build |
| 1-2 config.rs | 保存・復元・破損時 `.bak` 退避 | Rust 単体テスト |
| 1-3 state.rs / AppState | 設定・状態・broadcast の唯一の正 | Rust 単体テスト |
| 1-4 server/ | `/overlay` `/ws` `/api/config` `/healthz` | axum 統合テスト |
| 1-5 web/ GUI | 骨組みと iframe プレビュー | Chrome / Tauri 起動 |
| 1-6 commands.rs | `get_snapshot` / `set_config` | Rust テスト |
| 1-7 単一起動・トレイ・ホットキー | 二重起動の前面化、トレイ、`Ctrl/Cmd+Shift+P` | Tauri 起動で確認 |

## M1 受け入れ

- アプリが起動し、プレビューで demo 相当が流れる
- 設定変更が再起動後も残る
- 設定ファイル破損時も起動する
- 二重起動で既存ウィンドウが前面化する
