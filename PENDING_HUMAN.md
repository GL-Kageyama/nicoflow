# Pending Human

- M0 後: OBS のブラウザソースで `overlay/index.html?demo=1` を 1920×1080 表示し、30 秒の見た目を確認する。
- M1 後: 実機で `Ctrl/Cmd+Shift+P` を押し、プレビューと OBS が一時停止 / 再開することを確認する（この環境では macOS のキー操作送信権限がない）。
- M1 後: ウィンドウを閉じてトレイに残り、トレイの表示 / 一時停止 / クリア / 終了が動くことを確認する。
- M2 後: 実配信 URL でコメントが受信・描画され、配信終了後に `Ended` へ遷移することを確認する（`NICOFLOW_TEST_LIVE_URL` は未提供のため自動実配信確認は未実施）。
- M3 後: OBS 30+ を起動して「OBS に追加」を 1 回押し、`NicoFlow` ブラウザソースが 1920×1080・位置 0,0・有効で作成され、ソース一覧の最前面に表示されることを確認する（この環境には OBS と websocket 設定が無い）。
- M5 後: Apple Developer 証明書と公証用 secrets を設定して署名 workflow を実行し、クリーンな macOS 実機で Gatekeeper が DMG とアプリを受け入れることを確認する（資格情報なしのため実署名・公証は未実施）。
- M5 後: Windows コード署名証明書を用意し、`docs/SIGNING.md` の手順で NSIS とアプリ本体を署名・timestamp・`signtool verify` まで確認する（証明書なしのため実署名は未実施）。
- M5 後: Windows 実機で NSIS をインストールし、起動・OBS 連携・SmartScreen 表示を確認する（この環境は macOS）。
