# M6 Plan（任意）

| タスク | 完了条件 | 検証方法 | 状態 |
|---|---|---|---|
| 6-1 スパチャ表示 | `pin` は色からティア推定した最大 `maxPins` のカード、`scroll` は背景色付きの通常コメントとして流れ、`off` は表示しない。過剰分はキューされ、既存設定キーだけを使う | CSS/DOM の純粋 helper tests、`node --test overlay/`、demo の実描画確認 | ✔ |
| 6-2 削除反映 | `delete` / `deleteAuthor` がスクロール、待ち行列、ピン、固定のすべてから 150ms で除去し、固定帯の不要な予約や ID 残存を残さない | 削除ロジックの純粋 tests、購読経路の tests、`node --test overlay/`、対象 DOM の除去確認 | ✔ |
| 6-3 VOD リプレイ | 凍結された `source.kind = replay` / `source.replayPath` で保存済みチャットを時刻順に再生し、`get_live_chat_replay` 相当の offset 進行を再現する。ネットワークなしで決定的に終了する | Rust unit tests、fixture replay、`cargo test`、`cargo clippy --all-targets -- -D warnings` | ✔ |
| 6-4 公式 Data API モード | API キー設定、認証、クォータ表示のいずれかが凍結契約にないため、設定・型・WS 契約を変えずに提供できるかを判定する。変更不能なら未実装理由を記録する | 設定スキーマ、公開 API、仕様 §8.1 / §18.1 の照合 | ✔ 見送り（契約変更が必要） |

## M6 受け入れ

- [x] 6-1 の `pin` / `scroll` / `off` が既存設定だけで動作する
- [x] 6-2 の 4 箇所すべてが `delete` と `deleteAuthor` に追従する
- [x] 6-3 が固定済みの replay 設定で決定的に動作し、ライブ取得へ影響しない
- [x] 6-4 は設定・公開契約を変えずに提供できないと判定し、理由を `DECISIONS.md` に記録した
- [x] `node --test overlay/ scripts/`、Rust tests、fmt、clippy、JS syntax が緑
- [x] 完了したローカル検証と、人間・CI に残る検証を分離して記録する
