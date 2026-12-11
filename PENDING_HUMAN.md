# Pending Human

- M0 後: OBS のブラウザソースで `overlay/index.html?demo=1` を 1920×1080 表示し、30 秒の見た目を確認する。
- M1 後: 実機で `Ctrl/Cmd+Shift+P` を押し、プレビューと OBS が一時停止 / 再開することを確認する（この環境では macOS のキー操作送信権限がない）。
- M1 後: ウィンドウを閉じてトレイに残り、トレイの表示 / 一時停止 / クリア / 終了が動くことを確認する。
- M2 後: Windows実配信URLで実コメント受信、YouTube表示、OBS描画は確認済み。ライブ終了後のNicoFlow自動`Ended`遷移は未確認。
- M3 後: OBS 30+ を起動して「OBS に追加」を 1 回押し、`NicoFlow` ブラウザソースが 1920×1080・位置 0,0・有効で作成され、ソース一覧の最前面に表示されることを確認する。Windows / OBS 33.0.3 ではソース作成とテストコメント表示まで確認済みで、1920×1080・位置・最前面の目視だけ残る。
- M5 後: Apple Developer 証明書と公証用 secrets を設定して署名 workflow を実行し、クリーンな macOS 実機で Gatekeeper が DMG とアプリを受け入れることを確認する。2026-12-11時点はcodesigning identity 0件、`APPLE_CERTIFICATE` / `APPLE_CERTIFICATE_PASSWORD` / `APPLE_SIGNING_IDENTITY` / `APPLE_ID` / `APPLE_PASSWORD` / `APPLE_TEAM_ID`がすべてunset。秘密情報はチャットへ貼らずKeychainまたはGitHub Actions secretsへ設定する。
- M5 後: Windows コード署名証明書を用意し、`docs/SIGNING.md` の手順で NSIS とアプリ本体を署名・timestamp・`signtool verify` まで確認する（証明書なしのため実署名は未実施）。
- Hidden Studio: Windowsでユーザー起動OBSの終了維持、表示復旧、画像・履歴・再起動復元、限定公開34分43秒、20回差し替え、実コメント、drop 0、所有OBS自動起動・非表示・Child正常終了を確認済み。配信中のtray終了E2Eだけ追加回帰が必要。
- Hidden Studio: Windowsで配信中の実OBS再起動/切断、モーダル手動承認後の再接続・配信再開、旧PID消失競合からの1回復旧を確認済み。
- Hidden Studio: 音声入りWindows配信で音声品質・音声ずれを確認する（今回の音声ビットレートは0 kbps）。
- Hidden Studio: Windows 10 1809、OS表示倍率200%、OBS 29/32、20画像の視聴者側個別フレーム比較を実機確認する。DPI 100/125/150/175%、UNC・日本語・空白パス、OBS 28.1.2 / 30.2.3 / 31.1.2 / 33.0.3はPass。
- Hidden Studio security: 修正前の診断で標準OBS設定JSONを一度参照し、ツール出力へ認証情報が表示された可能性がある。リポジトリ・成果物・保存領域への保存はsentinel 0件で確認済み。OBS WebSocket認証を再度有効化する場合は既存パスワードを更新する。
- Hidden Studio macOS 2026-12-11: `5e49bd8`のunsigned `.app`で、所有OBSの自動起動・非表示・表示復旧、OBS終了からの再接続、所有OBSのみの連動終了、ユーザー起動OBSの維持、Studio無効化・再有効化、720×540、長い日本語名、Unicode絵文字、PNG file picker、fit 3種、履歴復帰、診断導線、Finderからの実D&DをPass。
- Hidden Studio macOS live: 2026-12-11に最新unsigned `.app`で限定公開34:59、30分監視33サンプル、20回差し替え、視聴者側映像、停止、所有OBS連動終了をPass。全監視サンプルでactive、再接続・congestion・skipは0。別の短時間限定公開では実YouTubeチャット4件を受信・OBSクライアントへ送信し、`onScreen=1 / queue=0 / local drop=0`を確認した。
- Hidden Studio release: macOS `.app` / DMGはunsigned・adhoc linker signatureで、strict codesign、spctl、stapler validateはFail。正式署名済み成果物になるまで配布・更新・ロールバックのPassにしない。
- M5 後: Windows実機でNSISをビルド・起動した。クリーン環境へのインストールとSmartScreen表示は未確認。
- リリース前: 更新署名鍵を生成して `NICOFLOW_UPDATER_PUBKEY` / `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` を設定し、`Prepare signed updater release` を実際に実行する（秘密鍵と GitHub 変数が未提供のため未実施）。
- リリース前: 署名済み Release の `latest.json` を HTTPS で取得し、macOS arm64 / x86_64 と Windows x64 で 1 つ前のバージョンから実更新できることを確認する。`Live` 中に再起動しないこと、署名不一致を拒否することも確認する。
