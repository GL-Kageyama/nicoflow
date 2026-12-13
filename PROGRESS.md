# Progress

| 日時 | やったこと / 検証結果 / 次 |
|---|---|
| 2026-12-08 | 仕様書 3 点を精読。M0 の計画を作成。次: 0-1 リポジトリ初期化 |
| 2026-12-08 | 0-1 完了。README / MIT / .gitignore / Git 初期化。次: 0-2 lane.js |
| 2026-12-08 | 0-2/0-3 完了。§9.1 の式と 12 ケース。`node --test overlay/` は 12 pass / 0 fail。次: 0-4 measure.js |
| 2026-12-08 | 0-4 完了。フォント待ち・500 件キャッシュ・絵文字 1em。`node --test overlay/` は 17 pass / 0 fail。次: render / CSS |
| 2026-12-08 | 0-5 完了。textContent の DOM 構築、絵文字ホスト制限、縁取り・透過 CSS。19 pass / 0 fail。次: main.js / fixed.js |
| 2026-12-08 | 0-8 完了。ue / shita / naka の行予約・期限・追い出し・時刻シフト。25 pass / 0 fail。次: メインループ |
| 2026-12-08 | コマンド解釈を追加。`node --test overlay/` は 32 pass / 0 fail。次: mock / main |
| 2026-12-08 | 0-7 mock 完了。30 秒・60 件・スパチャ 3 件。`node --test overlay/` は 36 pass / 0 fail。次: main.js |
| 2026-12-08 | 0-6 完了。rAF 単一ループ・WS 再接続・固定/ピン・`?bench=1`。Chrome 実機相当で 30 秒例外 0、120 件 p95 0.001ms、透明背景を確認。次: M0 受け入れ |
| 2026-12-08 | M0 受け入れ完了。36 tests / 36 pass、demo 例外 0、bench pass、5 分相当 pause pass。tag m0。次: M1 Tauri シェル |
| 2026-12-08 | 1-1 完了。Tauri v2 雛形、960×720 ウィンドウ、仮アイコン。`cargo check` 成功。次: 1-2 config.rs |
| 2026-12-08 | 1-2 完了。完全設定スキーマ、既定値、`.bak` 退避、未知キー警告、範囲検証、RFC 7386 patch。config 8 tests pass。次: 1-3 AppState |
| 2026-12-08 | 1-3 実装。AppState、共通イベント型、接続状態、統計、tombstone LRU、session を追加。次: state テスト |
| 2026-12-08 | 1-3 完了。state 3 tests pass。次: 1-4 server |
| 2026-12-08 | 1-4 完了。`/overlay`、`/ws`、config/status/test/clear、healthz、token/Origin 検証、hello 再送。Rust 18 pass / 0 fail。次: web GUI |
| 2026-12-08 | 1-5/1-6 実装。Tauri IPC、プレビュー URL、設定保存、テスト/クリア/一時停止、iframe postMessage。Rust 21 pass / 0 fail、JS 36 pass / 0 fail。次: GUI 骨組み |
| 2026-12-08 | 1-5 完了。プレビュー、全設定コントロール、NG 編集、統計、OBS 手動 URL を実装。Chrome 960×720 / 720×540 で例外 0、横 overflow 0。Rust 22 pass / 0 fail。次: トレイ・ホットキー |
| 2026-12-08 | 1-7 完了。単一起動・トレイ・`Ctrl/Cmd+Shift+P`・閉じる時トレイ格納を実装。実アプリで二重起動収束、healthz、設定再起動復元を確認。fmt / clippy -D warnings / Rust 22 / JS 36 が緑。次: debug bundle |
| 2026-12-08 | M1 受け入れ完了。`cargo tauri build --debug` で `.app` 41MB / `.dmg` 8.96MB を生成。tag m1。次: M2 parser |
| 2026-12-08 | 2-1 完了。HTML/JSON 抽出、通常/スパチャ/メンバー/絵文字、削除 2 種、継続トークンを実装。fixture 8 pass / 0 fail、clippy clean。次: Innertube |
| 2026-12-08 | 2-2 完了。URL 抽出、live_chat resolve、継続トークン poll、再解決、キャンセル、指数バックオフ、解析失敗 3 回リトライ、任意の実配信 1 poll を実装。innertube 5 pass / 0 fail、clippy clean。次: pipeline |
| 2026-12-08 | 2-3 完了。指定順の tombstone / BAN / システム通知 / 長さ / NG / 連投とコマンド body 検証を実装。pipeline 17 pass / 0 fail、clippy clean。次: server mock source |
| 2026-12-08 | 2-4 完了。30 秒・60 件・スパチャ 3 件の Server Mock、GUI デモボタン、source → pipeline → hub のセッション経路を実装。source 18 pass、overlay 36 pass、JS syntax / clippy clean。次: doctor |
| 2026-12-08 | 2-5 完了。インターネット / ページ / 継続トークン / 1 poll / フォント / OBS / ローカルポートの 7 項目と GUI 診断一覧を実装。doctor 2 pass、ブラウザ描画・コンソールエラーなし、clippy clean。次: 状態遷移 |
| 2026-12-08 | 2-6 完了。WaitingForStart / Live / Reconnecting / Ended、自動接続、入力エラー、80〜120% ジッタ付き 60 秒上限バックオフを実装。ネイティブ overlay の静的資産経路を修正し、実 `.app` でデモコメント表示・WS clients=1・診断 2/7 OK を確認。Rust 64 / overlay 36 / fmt / clippy clean、debug `.app` 50.81 MiB / `.dmg` 11.61 MiB。次: M2 受け入れ |
| 2026-12-08 | 3-1 完了。`output/` の Output / ObsTransport 抽象、実 obws adapter、インメモリ OBS mock を追加。ソース作成、URL のみ更新、シーン未配置、2 回目 no-op の 6 tests / 0 fail、clippy clean。次: 3-2 websocket 設定検出 |
| 2026-12-08 | 3-2 完了。obs-websocket config.json の enabled / port / password を検出し、disabled・認証不足・破損を redacted エラーへ分類。doctor も同じ検出経路を使用。credential tests 5 pass、doctor 2 pass、clippy clean。次: 3-3 GUI フォールバック |
| 2026-12-08 | 3-3 完了。AppState に ObsOutput を統合し、起動時 autoSetup と `obs_setup` IPC、OBS Ready / Manual 表示、失敗理由、再試行、手動 URL コピーを実装。Rust 75 pass、clippy clean、ブラウザ fallback で Manual / 再試行 / toast を確認。次: index 方向確定 |
| 2026-12-08 | 3-4 完了。OBS の index 0 = 最背面という obs-websocket 仕様に合わせ、最前面を scene item 数 - 1 とする純粋テストを固定。実 OBS での最前面目視は人間確認へ。次: endpoint 変更で OBS URL 更新 |
| 2026-12-08 | 3-5 完了。port 候補確定後の URL 構築、token 変更時の OBS URL 更新、OBS 不在でも設定保存を継続する非致命的 refresh を実装。token patch / output URL 更新 tests、Rust 79 pass、overlay 36 pass、fmt / clippy clean。次: debug bundle と M3 受け入れ |
| 2026-12-08 | M3 受け入れ完了。実 OBS の目視だけ PENDING_HUMAN として分離し、Rust 79 tests / overlay 36 tests / fmt / clippy / debug `.app` 54.75 MiB / `.dmg` 12.44 MiB を確認。tag m3。次: M4 GUI 監査 |
| 2026-12-08 | 4-1 完了。SPEC §10 の全コントロールを既存 GUI と照合し、不足していたログフォルダ操作を追加。Rust 80 tests / overlay 36 tests / JS syntax 緑。次: 4-2 即時アクションと 4-5 状態表示 |
| 2026-12-08 | 4-2 完了。ブラウザで一時停止 / 再開の `data-paused` とボタン状態、テストコメントの描画、クリア直後の除去を確認。次: 4-5 キュー・遅延・ローカルドロップ表示 |
| 2026-12-08 | 4-5 完了。OBS クライアントの `onScreen` / `queued` / `droppedLocal` / `displayDelayMs` を status に集約し、GUI にキュー・表示遅延・ローカルドロップを追加。遅延未受信時の巨大値を防止。Rust 81 / overlay 36 / clippy clean、metrics strip を実画面確認。次: 4-6 診断 |
| 2026-12-08 | 4-6 完了。OBS 診断を設定ファイル検出ではなく `ensure` による実接続・シーン・ソース確認へ変更し、失敗時の「OBS に追加」から設定を再実行して再診断する導線を追加。ブラウザで 7 項目とアクションを確認。次: 4-3 NG 編集 |
| 2026-12-08 | 4-3 完了。ブラウザで NG ワード 2 件 + NG ユーザー 2 件を保存し、1 ワード削除後の 3 件表示と保存済み入力値を確認。pipeline の NG / 連投 tests も緑。次: 4-4 ホット適用 |
| 2026-12-08 | 4-4 完了。ブラウザで opacity 0.4 / stroke 0.08em / Hiragino の CSS 変数が 350ms 後にプレビューへ反映され、単色 #ff6600 の新規コメントが `rgb(255, 102, 0)` で描画されることを確認。次: M4 受け入れ |
| 2026-12-08 | M4 受け入れ完了。Rust 82 tests / overlay 36 tests / fmt / clippy clean、debug `.app` 54.77 MiB / `.dmg` 12.44 MiB。全 GUI 操作・即時反映・7 状態指標・診断 7 項目を確認。tag m4。次: M5 配布 |
| 2026-12-08 | 5-1 完了。M4 状態の `cargo fmt --check` / clippy -D warnings / Rust 82 tests / overlay 36 tests / 全 JS syntax が緑。次: Windows / macOS CI |
| 2026-12-08 | 5-2 完了。macOS 品質検査と windows-latest / macos-latest のネイティブ NSIS / DMG ビルド・artifact 保存を `.github/workflows/ci.yml` に定義。次: macOS 署名・公証 |
| 2026-12-08 | 5-3 完了。macOS 証明書・公証 secrets が揃う場合だけ Tauri の署名・公証を実行し、署名検証・Gatekeeper 評価・staple 検証まで行う条件分岐を追加。未設定時は未署名 DMG。次: Windows 署名手順 |
| 2026-12-08 | 5-4 完了。`docs/SIGNING.md` に macOS secrets と、Windows PFX の secret 化・証明書ストア取込・Tauri config overlay・NSIS / app の signtool 検証・SmartScreen の注意を文書化。実署名は人間確認へ。次: README / OBS / TOS |
| 2026-12-08 | 5-5 完了。README を実装済み機能・必要環境・ビルド・操作・配布注意へ刷新し、`docs/OBS.md` の自動 / 手動設定と `docs/TOS.md` の Innertube・データ取扱い・第三者サービス注意を追加。次: 自動更新 |
| 2026-12-08 | 5-6 完了。updater 2.12.0 固定、build 時 endpoint / 公開鍵、24 時間 gate、Live 中拒否、保留通知、更新ダイアログ、署名済みリリース候補 workflow、`latest.json` 生成、鍵運用文書を追加。Rust 89 tests / overlay + helper 37 tests / fmt / clippy / JS / YAML / JSON clean。使い捨て鍵で `.app.tar.gz` 14.26 MiB + `.sig` 生成、960×720 / 720×540 のダイアログ表示、更新 plugin 有効 app の起動を確認。次: 最終 debug bundle |
| 2026-12-08 | 5-7 / M5 受け入れ完了。通常設定の `cargo tauri build --debug` で未署名 `.app` 60.73 MiB / `.dmg` 13.80 MiB を生成し、実アプリ起動と `/healthz` を確認。CI、署名手順、利用文書、自動更新設定、ローカル配布物の必須条件を自己点検。次: 資格情報保有者が署名・Release・実更新を確認（M6 未着手） |
| 2026-12-08 | 6-1 完了。色の正規化・ティア推定・ピン時間・スクロール前景色・装飾幅を純粋 helper 化し、ピンを専用 flex レイヤーへ移動。`node --test overlay/` は 40 pass / 0 fail。ブラウザで scroll 4 件の背景色、pin 2 枠 + 2 キュー、off 4 件ドロップ、例外 0 を確認。次: 削除 4 箇所と固定帯予約 |
| 2026-12-08 | 6-2 完了。削除対象収集を pure helper 化し、scroll / queue / pin / pinQueue / fixed を同一経路で除去。削除 ID と BAN 作者の LRU tombstone、hello 反映、known 清理、固定帯の再構築を追加。`node --test overlay/` は 44 pass / 0 fail。ブラウザで `delete` / `deleteAuthor` 後に対象 5 領域と known が空、再受信なし、例外 0 を確認。次: VOD replay source |
| 2026-12-08 | 6-3 完了。凍結 replay 設定と既存 `connect(url)` を使う JSONL source を追加し、`replay:///...` で時刻順再生、ID 名前空間化、最終 `Ended`、キャンセル、不正行を実装。Rust 95 tests / overlay + helper 45 tests、fmt / clippy / JS syntax 緑。`replay:///...` のブラウザ入力・overflow 0 を確認。debug app 61.00 MiB / DMG 13.87 MiB を再生成。次: 公式 Data API モードの契約照合 |
| 2026-12-08 | 6-4 / M6 受け入れ完了。公式 Data API は API キー入力・安全な保存、認証、クォータ表示に必要な設定キーが凍結スキーマにないため、契約変更なしでは構成不能と判定し `DECISIONS.md` に記録。M6 の任意項目を自己点検し tag m6。 |
| 2026-12-11 | Windows 11 / OBS 33.0.3 実機検証（配信前の記録）。Toolhelp32、Win32ウィンドウ操作、UI復旧ウォッチドッグ、JPEG thumbnailのWindows修正を実装。Windows x64 app / NSISをビルド。Rust 181 / Node 74 Pass、fmt / check / clippy Pass。接続、表示、ブラウザソース、PNG/JPEG、D&D、fit、履歴、元画像削除、App再起動、loopback、絵文字、replay、診断を確認。この時点では所有OBS・実OBS再起動・実配信・OBS 28/30/31・DPI 3段階・署名が未完了だった。 |
| 2026-12-11 | Windows限定公開配信を34分43秒実施。実画像差し替え20回 / 失敗0 / p95 599ms、31分監視62有効サンプルで非Live 0・OBS未Ready 0・drop 0。実YouTubeコメント7件とOBS `onScreen=1`、限定公開視聴者タブの映像再生、停止後`Offline / Stream Finished`を確認。音声は0 kbps設定のためBlocked。この時点では所有OBS・実OBS再起動・OBS 28/30/31・Windows 10・OS DPI・署名が未完了だった。 |
| 2026-12-11 | Windows所有OBSを追加検証。OBS未起動からPID 15804 / 23048を子プロセス起動し、`--minimize-to-tray`、`OBSを表示`、旧PID消失競合からの1回復旧を確認。限定公開中の実OBS再起動では終了確認モーダルを自動操作せず、手動承認後に再接続・配信再開。OS DPI 100/125/150/175%で横overflow 0、UNC・空白・日本語入力からcanonical extended-length管理パスをOBSへ設定。実OBS Child正常終了専用testもPass。Rust 182 Pass / 1 ignored。 |
| 2026-12-11 | Windows版の最終検証。OBS 28.1.2 / 30.2.3 / 31.1.2 / 33.0.3でWebSocket接続、scene/input取得、管理画像source作成・適用・読み戻しをPass。最終コードはRust 184 Pass / 1 ignored、Node 74 Pass、fmt / check / clippy Pass。Windows x64 app / NSISを再確認し、OBS 33.0.3を通常起動へ復帰。OBS 29/32、Windows 10、DPI 200%、音声、配信tray終了E2E、署名・更新はBlocked。 |
| 2026-12-11 | `main`へWindows対応をPush。初回CIはSHA-256リポジトリと`actions/checkout@v5`のSHA-1初期化が衝突し、全4ジョブがcheckoutで失敗。SHA-256対応の`actions/checkout@v6.0.3`へCIとrelease-updaterを更新し、再実行対象とした。 |
| 2026-12-11 | CI再実行でcheckoutは全ジョブPass。macOS ClippyはWindows専用ヘルパーを無条件テストから参照していたため失敗し、Windows frontendはNode.js 20のglob解決差で失敗した。ヘルパーを全OSのテスト対象にし、重複cfg属性を削除。CIをNode.js 24 / `actions/setup-node@v6`へ更新した。 |
| 2026-12-11 | CI run #9で全検証ジョブとWindowsビルドがPass。macOS DMGは通常CIへ入っていた無効な`APPLE_CERTIFICATE`の`security import`失敗で停止した。push CIを未署名ビルド専用にし、署名・公証はrelease-updaterへ分離。artifact actionをv6へ更新した。 |
| 2026-12-12 | デスクトップショートカットが修正前の`dist/windows` EXEを起動し、OBS検出用`tasklist.exe`とWindows Terminalが複数表示される再発を確認。最新mainからWindows x64を再ビルドして`dist/windows`をSHA-256 `414F26F86BFAC80F0EEBC697226ACA6B1E0FF69EF1ABF2621F9EFA1693D90E48`へ更新。起動後18秒の子プロセスはWebView2と所有OBSのみで、Terminal系プロセス0件。 |
| 2026-12-12 | Windows 11でOBSのエンコーダー負荷警告を確認。`1920×1080 / 60fps / QuickSync / 10,000kbps`でエンコード遅延スキップ12.2%、描画遅延2.5%。NicoFlow起因ではなくOBS設定の負荷。Windowsでは`1920×1080 / 30fps`を初期推奨とし、60fpsは安定確認後のみ使用するよう運用手順・OBS・トラブルシューティングへ追記。 |
| 2026-12-13 | Windows 11 build 22631 / OBS 33.0.3 / obs-websocket 5.7.6で第3版を実機監査。必要28 request / JPEG、`monitor_capture`・`window_capture`・`game_capture`・`dshow_input`・`wasapi_input_capture`のkindとcatalog、画面・ウィンドウ非黒preview、WASAPI mute/unmute、画面+マイク+画像+コメントprepare、画像差し替え、OBS再起動後のUUID再照合、動画無効化のv2復帰、Studio無効化時のOBS維持を確認。OBS 33ではbase item削除後のwrapper item作成が`ResourceNotFound`となり、移設後一覧未更新で二重item、再接続時コメント二重配置、journal欠落時の無効化復帰漏れも検出。作成先行・一覧再読込・復元先行rollback・wrapper宛コメント同期・UUID/kind/name fallbackを実装し再試験Pass。物理カメラ・ゲーム実映像・実音声・OBS 31・8 GB・限定公開30分配信・正常終了連動はBlocked。詳細は`docs/WINDOWS_11_V3_ACCEPTANCE.md`。 |
| 2026-12-13 | 第3版Windows限定公開配信を18分33秒実施。画面+WASAPIマイク、OBS PID 32340、独立視聴ページ、音声mute/unmuteと配信音声89.89 kbps、実コメント19件、配信中の画像差し替え20回、drop 0を確認。終了後OBSは`配信開始`、YouTubeは`Offline / Stream Finished`、画像・コメントは元sceneへ復帰。初回1080p/10MbpsはOBS drop 0でもYouTube品質`Poor`、停止状態の反映が4秒を超えUIに失敗通知を出す不具合を検出。停止確認を12秒へ延ばして遅延停止回帰testを追加し、OBS設定を720p/30fps/6Mbpsへ変更。ただし終了済み枠へ再入信できず、release app再ビルド・新規枠での30分再試験は未実施。 |
| 2026-12-13 | 停止待機修正をrelease app / NSISへ再ビルドし、新規限定公開枠で再配信。720p/30fps/6Mbpsで32分00秒、OBS約6.1Mbps・drop 0、YouTube `Excellent`、映像不足0、独立視聴720p・ミュート解除を確認。停止1回で失敗通知なし、5秒以内に`待機中 / 00:00:00 / 元のシーンへ戻しました`、OBS PID 18596維持、YouTube `Offline / Stream Finished`。音声Track 1割当とOBSメーターは動作したが、無音区間の0kbps提案が続き、実発話・視聴者側A/V同期はBlocked。Rust 242 Pass / 1 ignored、Node 86 Pass、fmt/check/clippy/docs/diff Pass。Windows app 21,828,096 bytes / SHA-256 `5E75C0BA2A16EE529591E42135491830EA218AAE7BE9E9951196ECAE95AFDC05`、NSIS 5,009,635 bytes / SHA-256 `5E8A37F7E8B9593C4C02325297ACC36AD4D31768EBC4A55D17FB0D9BF1390AA`。 |
