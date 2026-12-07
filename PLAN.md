# M4 Plan

| タスク | 完了条件 | 検証方法 |
|---|---|---|
| 4-1 全コントロール | SPEC §10 のフロー・見た目・内容・システム項目を GUI から操作できる | HTML/JS の操作監査、ブラウザ実操作 |
| 4-2 即時アクション | 一時停止 / 再開、クリア、テストコメントがプレビューへ 1 秒以内に反映 | IPC / overlay tests、ブラウザ操作 |
| 4-3 NG 編集 | NG ワード / NG ユーザーを追加・削除し、設定へ保存できる | config patch tests、ブラウザ操作 |
| 4-4 ホット適用 | 速度・サイズ・透過・色・縁取り等の変更が再起動なしで反映 | overlay config tests、実ブラウザ確認 |
| 4-5 状態表示 | 接続状態・受信件数・遅延・ドロップ / キュー数を文字で確認できる | status/stats contract tests、画面確認 |
| 4-6 診断 | 7 項目と修正アクションを GUI で確認できる | diagnostics tests、ブラウザ確認 |

## M4 受け入れ

- SPEC §10 の全操作を JSON 編集なしで完了できる
- 設定変更が 1 秒以内にプレビューへ反映される
- 接続状態・件数・遅延・ドロップを文字で確認できる
- 診断 7 項目を画面で実行し、失敗時の次の行動が分かる
- `cargo fmt --check` / `clippy -D warnings` / `cargo test` / `node --test overlay/` / debug bundle が緑
