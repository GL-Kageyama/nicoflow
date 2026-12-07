# M2 Plan

| タスク | 完了条件 | 検証方法 |
|---|---|---|
| 2-1 parse.rs + fixtures | HTML / JSON からコメント・削除・継続トークンを安全に抽出 | `cargo test source::parse` |
| 2-2 innertube.rs | resolve / poll / 再解決 / バックオフを実装 | 単体テスト + 可能なら実配信 1 回 |
| 2-3 pipeline/ | tombstone・NG・連投・長さ・システム通知を指定順で選別 | Rust 単体テスト |
| 2-4 mock source | サーバ経由の決定的デモを GUI から開始 | `cargo test` + 実アプリ |
| 2-5 doctor.rs | 7 項目を判定し、修正操作を返す | 単体テスト + GUI 診断 |
| 2-6 状態遷移 | Waiting / Live / Reconnecting / Ended がイベントへ反映 | 状態機械テスト |

## M2 受け入れ

- `cargo test` が緑
- フィクスチャのイベント列が仕様どおり
- 実配信 URL は `NICOFLOW_TEST_LIVE_URL` がある場合のみ 1 ポーリング
- ネットワーク断で再接続状態になる
- 診断が 7 項目を成功 / 失敗で判定する
