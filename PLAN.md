# M0 Plan

| タスク | 完了条件 | 検証方法 |
|---|---|---|
| 0-1 リポジトリ初期化 | README / LICENSE / .gitignore / Git 初期化 | `git status` |
| 0-2 lane.js | 純粋関数・時計注入のレーン割当 | レビュー |
| 0-3 lane.test.js | §9.1 の表を全通過 | `node --test overlay/` |
| 0-4 measure.js | フォント待ち・キャッシュ・絵文字 1em | JS テスト・ブラウザ確認 |
| 0-5 render.js / style.css | 縁取り・サイズ・透過・安全な DOM | ブラウザ確認 |
| 0-6 main.js | 単一ループ・一時停止・スリープ復帰 | ブラウザ確認 |
| 0-7 mock.js / ?demo=1 | 30 秒・60 件・決定的 | 30 秒ブラウザ確認 |
| 0-8 fixed.js | ue / shita / naka の行管理 | JS テスト |
| 0-9 受け入れ確認 | demo / bench / 120 件 / 透明背景 | Chrome headless・テスト |

## M0 受け入れ

- `node --test overlay/` が緑
- `?demo=1` が 30 秒例外ゼロ
- `?bench=1` の 1 フレーム計算が 4ms 未満
- 背景が透明
- 一時停止 5 分後の再開で破綻しない
- OBS 目視確認は `PENDING_HUMAN.md` に記録
