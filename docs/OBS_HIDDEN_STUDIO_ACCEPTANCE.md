# NicoFlow OBS Hidden Studio 検証・受け入れ記録

| 項目 | 内容 |
|---|---|
| 状態 | Phase 1〜5 Pass（macOS / Windows 正常経路）、Phase 6 Partial Pass（macOS 30分配信・20回差し替え・実コメント・実D&D Pass、署名等は未完了） |
| 記録日 | 2026-12-11 |
| 対象ブランチ | `main` |
| リビジョン | `5e49bd863e9f460a91ead9e8baf9c2a8eacdf6b03e9f5c5db8beb81f93c5574f`（検証HEAD。文書更新は未コミット） |
| 機能フラグ | `studio.enabled=false` を既定値として維持 |
| CI | GitHub Actions Build #10 / run 48683780383: Success |
| 署名状態 | Developer ID証明書0件、公証資格情報未設定。署名・公証・GatekeeperはBlocked |
| 実装計画 | [実装計画](OBS_HIDDEN_STUDIO_IMPLEMENTATION_PLAN.md) |
| テスト計画 | [テスト・受け入れ計画](OBS_HIDDEN_STUDIO_TEST_PLAN.md) |
| 詳細設計 | [詳細設計](OBS_HIDDEN_STUDIO_DETAILED_DESIGN.md) |
| Windows 11運用手順 | [Windows 11 運用手順](WINDOWS_11_RUNBOOK.md) |

## 1. 判定

Phase 1〜5 の実装、macOS 実機での正常経路、Windows 11 / OBS 33.0.3 での
正常経路を確認した。Windows でも限定公開配信を34分43秒継続し、配信中の
画像差し替え20回、31分間の状態監視、実YouTubeコメントの受信とOBS表示、
視聴者タブでの限定公開ライブ再生を確認した。同期間の最大ドロップは0だった。

Phase 6は実配信の正常経路に加え、Windows所有OBSの自動起動・非表示・表示復旧・
Child正常終了、実OBS再起動、OBS 28.1.2 / 30.2.3 / 31.1.2 / 33.0.3互換性、
OS表示倍率100/125/150/175%、UNCパスまで確認した。配信中のtray終了E2E、音声、
DPI 200%、Windows 10、OBS 29/32、署名・更新、クリーンVMが未完了のため、
Phase 6全体と正式リリースは **Passにしない**。

macOS / Windows と対応OBS系の正常経路は受け入れ済みだが、次の理由から
正式リリース可能とは判定しない。

- Windows 10の互換性が未検証。
- OBS 29 / 32系の実機互換性が未検証。
- 配信中のtray終了から所有OBSと配信だけが終了する完全E2Eが未実施。
- OS表示倍率200%の実変更が未実施。
- 配信に音声入力がなく、YouTube Studioは音声ビットレート0 kbpsの警告を表示した。
  音声切れ・音声ずれは判定不能であり、Passにしない。
- OBS 更新ダイアログ表示中の復旧、実ディスク枯渇、ロールバック失敗の実機注入が未実施。
- Developer ID 署名、公証、更新、ロールバックが未完了。

`studio.enabled=false` の安全なロールバック経路は維持されている。実行中の無効化は
Studio WebSocket を閉じ、所有 OBS だけを前面へ戻し、配信停止や OBS プロセス終了を
行わない。限定公開配信中の一時無効化でも配信継続、所有 OBS の表示復旧、再有効化後の
再接続を確認した。更新モーダル表示中の無効化・復旧は未検証とする。

## 2. 検証環境

| 項目 | 値 |
|---|---|
| macOS | 27.0.1 |
| Xcode | Command Line Tools 26.5.0.0.1777544298、Swift 6.3.2。フルXcodeなし |
| Rust / Cargo | 1.100.1 |
| Node.js | 26.12.1 |
| Tauri CLI | 2.13.0 |
| System WebView | macOS 27.0.1のSafari / WebKit |
| OBS Studio | 33.0.3 |
| obs-websocket | 5.7.6 |
| obs-websocket RPC | 1 |
| 観測中の OBS プロセス | NicoFlow の子プロセスとして起動。最新ビルドでも親子 PID 関係と終了連動を確認 |
| Windows 実機 | Windows 11 23H2 build 22631.2861 (64-bit)、DPI 150% |
| OBS Studio（Windows） | 33.0.3、obs-websocket 5.7.6 / RPC 1 |
| WebView2（Windows） | 158.0.4370.61 |
| YouTube 限定公開配信 | macOS: 2026-12-09、30分27秒、画像差し替え20回。Windows: 2026-12-11、34分43秒、画像差し替え20回 |

## 3. 自動検証結果

| 検証 | コマンド | 結果 |
|---|---|---|
| Rust unit / integration | `cargo test`（Windows x64） | Pass: 184 passed, 0 failed, 1 ignored |
| Rust compile | `cargo check --all-targets`（Windows x64） | Pass |
| Rust lint | `cargo clippy --all-targets -- -D warnings`（Windows x64） | Pass |
| Rust format | `cargo fmt --all --check`（Windows x64） | Pass |
| Node tests | `node --test overlay/*.test.js scripts/*.test.mjs web/*.test.mjs`（Windows） | Pass: 74 passed |
| Windows x64 application | `cargo tauri build --bundles nsis` | Pass: app / NSIS generated and launched |
| macOS ad-hoc app bundle（2026-12-09の履歴） | `cargo tauri build --bundles app` + ローカル `codesign --force --deep --sign -` | Partial Pass: 22.43 MiB、arm64、`codesign --verify --deep --strict` Pass。正式署名ではなく、今回の最終成果物とは異なる |
| macOS ad-hoc DMG（2026-12-09の履歴） | 旧 App から `hdiutil create` | Partial Pass: 7.2 MiB、`hdiutil verify` Pass。正式署名済み配布物ではない |
| macOS Rust検証（2026-12-11） | `cargo fmt --all --check` / `cargo check --all-targets` / `cargo test` / `cargo clippy --all-targets -- -D warnings` | Pass: 194 passed / 0 failed。fmt、check、clippy警告0 |
| macOS Node検証（2026-12-11） | `node --test overlay/*.test.js scripts/*.test.mjs web/*.test.mjs` | Pass: 74 passed / 0 failed |
| GitHub Actions Build #10 | run 48683780383、HEAD `5e49bd8` | Pass: Verify、Verify Windows、Build Windows、Build macOS、unsigned installer artifactがすべてSuccess |
| macOS unsigned app（2026-12-11） | `cargo tauri build --bundles app` | Partial / Blocked: 23,550,739 bytes、22.46 MiB、arm64、実起動Pass。bundle content SHA-256 `d397c8fc22b4882cacb42a5303d90cf2d2ea58378a78ca94d7fa9aeccc5868fc`、binary SHA-256 `6ead84b984c4f5c25f24d4e29307c78cc4e22cbc5c8f674d0978248a4dc1a461`。`Signature=adhoc, linker-signed`、`Info.plist=not bound`、`codesign --verify --deep --strict`と`spctl`はFail |
| macOS unsigned DMG（2026-12-11） | `cargo tauri build --bundles dmg` | Partial / Blocked: 6,896,041 bytes、SHA-256 `09b654c149b43bccdf7eebc951cf01525b59a504ba6e0d654dcf7d0f608eb8b4`。`hdiutil verify` VALID、読み取り専用マウントPass。`stapler validate`はticketなしでFail |
| Code signing identity | `security find-identity -v -p codesigning` | Blocked: 0 valid identities。`APPLE_CERTIFICATE`等の署名・公証環境変数はすべてunset |
| JavaScript syntax | `node --check`（overlay / web の JS） | Pass |
| Markdown relative links | `node scripts/verify-docs.mjs` | Pass: 22ファイル（macOS最終回帰。Windows履歴は21ファイル） |
| Diff whitespace | `git diff --check` | Pass |
| Secret sentinel scan | `node scripts/verify-docs.mjs` | Pass: 0件 |
| Windows実機設定 sentinel | `node scripts/verify-docs.mjs "%APPDATA%\NicoFlow"` | Pass: 0件 |
| WebSocket 認証情報の非取得 | 実装検索と fake WebSocket | Pass: `server_password` / `detect_credentials` の実装参照 0件。認証要求はパスワードなしで `ObsAuthFailed` となり、`NeedsAttention` へ安全に分類 |
| overlay token の非保存・非表示 | 設定移行 test、preview route test、静的 DOM test | Pass: 起動ごとのメモリ内生成、旧設定 token の除去、sanitize 済み backup、token 非含有 preview、手動 URL の一時コピーを確認 |
| Windows UI | 長い日本語スロット名、PNG/JPEG、ファイル選択、D&D、履歴、DPI 100/125/150/175% | Pass。200% DPIは選択肢がなくBlocked |
| token 非露出 UI | 623 px 相当、DOM、アクセシビリティツリー | Pass。旧入力欄なし、`OBS 用 URL をコピー` のみ、preview iframe は token 非含有、`scrollWidth === clientWidth` |

UI static fallback に加え、最新 Tauri WebView と実 OBS の正常経路を結合確認した。
スクリーンリーダー実機と Windows DPI は未検証。

追加した障害回帰:

- `dropping_controller_does_not_stop_active_obs_stream` は、Controller の単純破棄時に
  `stop_stream` を呼ばず、mock 上の配信状態も `Live` のままであることを確認した。
- `explicit_shutdown_terminates_owned_obs_without_calling_stop_stream` は、明示終了時に
  所有 `Child` だけを停止し、`stop_stream` を呼ばないことを確認した。ProcessManager 側でも
  二重終了の冪等性と非所有プロセスの維持を確認した。Tauri `RunEvent::Exit` からの実 OBS
  連動終了は macOS / OBS 33.0.3 で Pass し、正常終了後の再起動も確認した。
  配信中の終了（`S-LIVE-03` / `L-ACCEPT-04`）は未検証とする。
- `disk_full_style_failure_leaves_no_partial_image_or_history` は、一時画像へ
  書き込んだ後にディスク不足相当の失敗を注入し、最終画像、一時ファイル、履歴が
  残らないことを確認した。実際のディスク枯渇、OS レベルで部分書込みになった
  一時ファイルの後始末、別ファイルシステム間の rename は未検証である。
- 履歴保存だけが失敗する注入では、新規画像とサムネイルを削除し、履歴に載らない
  孤立ファイルを残さないことを確認した。サムネイル保存途中の失敗でも一時ファイルを
  削除し、画像本体の利用可否へ影響させないことを確認した。
- OBS の `file` 変更後にジャーナル保存が失敗する注入では、旧画像へ戻し、
  設定上の current asset とジャーナルを旧状態に保つことを確認した。
- 適用は完了したが最終ジャーナル phase の保存だけが失敗する注入では、適用済み
  画像と current asset を維持し、警告ログへ記録してジャーナルを後始末することを
  確認した。
- フロントの空状態を revision `-1` の内部番兵とし、Tauri から最初に返る revision 0 の
  snapshot を受理できることを確認した。古い revision のイベント破棄は維持している。
- NicoFlow が起動した OBS は `Child` ハンドルで生存確認するよう変更し、PID 再利用時に
  無関係なプロセスを所有 OBS と誤認しないことを確認した。子プロセス終了後の所有解除、
  明示終了時の所有子プロセスのみの停止、二重終了、非所有プロセスの維持を Unix 上で
  確認した。Controller / ProcessManager の単純破棄ではなく Tauri の正常終了フックが
  明示終了を担当する。実 OBS の終了連動とウィンドウ操作は macOS で Pass した。
- 実機では所有OBSへ`Child::kill`相当の強制終了を行うと、次回起動時にOBSが
  「正常にシャットダウンされませんでした」と判定することを確認した。所有`Child`へ
  macOSは`NSRunningApplication.terminate`、Windowsは`/F`なしの`taskkill`で
  正常終了を要求し、応答しない場合だけ強制終了する実装へ変更した。
  最終バイナリでは正常終了要求から1秒後に NicoFlow と所有 OBS が終了し、次回起動時に
  OBS のセーフモード確認は表示されなかった。
- macOS 実機で NicoFlow が PID 12304 のままバックグラウンドに残り、二重起動要求が
  single-instance として終了する状態を確認した。既存プロセスはアクセシビリティの
  `Raise` で前面表示できた。更新版には Dock / `open` からの `RunEvent::Reopen` で
  メインウィンドウを show / unminimize / focus する処理を追加し、ビルドと署名は Pass した。
  更新版プロセスでの再表示受入は、旧プロセス終了後の再起動が必要なため Blocked とする。
- macOS 実機で NicoFlow から OBS を起動し、OBS が NicoFlow の子プロセスとして
  動作することを確認した。`OBS を表示` は AppKit の `unhide` /
  `activateWithOptions` で対象 PID を前面化できた。NicoFlow 正常終了時は所有 OBS も
  5 秒以内に終了し、配信停止 API は呼ばない実装である。最終バイナリでも正常終了要求の
  1 秒後に NicoFlow と所有 OBS の双方が終了した。
- macOS の自動起動は通常起動後に WebSocket 接続が `Ready` となってから
  `NSRunningApplication.hide` を適用し、初期化中に再表示されても約 12 秒間は
  所有 OBS だけを再非表示にする。`OBS を表示` は非表示維持を世代番号で解除してから
  前面化する。再接続成功時も同じ非表示処理を通す回帰テストを追加した。
- 前回の異常終了試験後、OBS が
  「セーフモードで実行しますか？」の確認ダイアログを表示した。これは仕様どおり
  自動操作していない。CoreGraphics の読み取りだけではダイアログを確定できない環境が
  あるため、恒久エラーと認証失敗を除く接続失敗が規定回数続いた場合に
  `NeedsAttention` へ移し、再接続は継続するフォールバックを追加した。
  統合テストでは `NeedsAttention` から接続回復後に `Ready` へ戻ることを確認した。
  実ダイアログを手動で閉じた後、再接続、`Ready`、自動非表示まで Pass した。
- 最終バイナリを正常終了後に再起動し、手動ダイアログなしで次の順序を確認した。
  NicoFlow 起動、所有 OBS の自動起動、`127.0.0.1:4455` 接続、UI
  `OBS 接続済み / 待機中`、AppKit `hidden=true`、`active=false`。起動から約 15 秒後も
  OBS は非表示を維持し、配信は開始していない。
- `OBS を表示` を最終 UI から実行すると AppKit `hidden=false`、`active=true` となり、
  15 秒後も前面表示を維持した。自動非表示の維持処理が明示的な表示操作を上書きしない。
- 異なる画像スロットの同時操作を `BUSY` で直列化し、共有ジャーナルの上書きを防ぐこと、
  通常設定と Studio 設定の並行保存で両方の変更が残ることを確認した。
- 実行中に `studio.enabled=false` へ変更すると Studio の WebSocket を1回切断し、
  NicoFlow 所有 OBS だけを前面へ戻し、`stop_stream` を呼ばないことを確認した。
  所有 OBS がない場合は別プロセスを前面化せず、無効化中の OBS イベントは状態・
  revision を変更せず、再有効化後は接続できる。
- mock transport を `Live` にしたまま異なる画像を20回取り込み・適用し、各回で
  active stream と `Live` を維持し、`start_stream` / `stop_stream` が0回であることを
  確認した。
- macOS / OBS 33.0.3 の限定公開配信で 30 分 27 秒到達時も `streamActive=true`、
  `totalFrames=54827`、`skippedFrames=0`、`congestion=0`、管理画像ファイル一致を
  確認した。配信中の異なる画像の実差し替え 20 回でも配信は再開始されず、UI は
  `配信中 / drop 0` を維持した。停止後は UI が `待機中`、診断が
  `streamActive=false` へ遷移した。視聴者側の映像・音声は独立確認していない。
  配信中のコメント取得欄には解析エラーが表示され、既存コメント経路の実回帰は
  Pass にしていない。
- 新規管理スロットが初回画像適用前に OBS 入力を持たない状態を正常扱いにし、
  誤った「管理対象ソースが見つかりません」警告を出さない回帰テストを追加した。
  配信時間更新だけで履歴DOMを再生成せず、履歴ボタンのキーボードフォーカスを
  維持するフロント回帰テストも追加した。
- OBS 切断で配信状態が `Unknown` になった後も停止要求を Controller が受理し、
  再接続同期で `reconnecting=true` を `Unknown` として保持する契約テストを追加した。
- 500 msの画像適用遅延中でも配信停止が200 ms以内に完了し、その後画像適用も
  正常終了することを確認した。
- 同じ OBS 入力名を別スロットへ明示登録すると `INVALID_INPUT` となり、2つ目の
  スロットを追加しないことを確認した。
- 接続試行ごとに単調増加する `connection_epoch` をイベントへ付与し、旧接続の
  `CurrentScene` が再接続後の状態を巻き戻さないことを確認した。実 OBS の
  再起動・切断からの受け入れは引き続き Blocked とする。
- イベント購読を WebSocket 接続・状態読み込みより先に確立する順序へ変更し、
  初回購読失敗からバックオフ再接続で購読と `Ready` を確立する契約テストを追加した。
- `studio.enabled=true` では Studio が初回準備、再接続、再有効化で `Ready` に
  遷移するたび、自動設定有効時に既存コメント用ブラウザソースURLを1回再同期する。
  連続する同一 `Ready` の重複、自動設定無効、Studio無効を Unit test 3件で確認した。
  `studio.enabled=false` の従来の独立起動は維持する。実配信中の視聴者側で
  診断による再同期でOBSクライアント数が1から2へ増え、新規コメント受信時に
  `onScreen: 1`、OBSプレビュー描画、限定公開ライブへの反映を確認した。
  ただしこの修正コードはまだ実行中のリリースバイナリへ再ビルドしていないため、
  `Ready`遷移時の自動再同期そのものは Unit test までを Pass とし、実バイナリでの
  最終確認は配信終了後の再ビルド時に実施する。
- Studio と既存コメント用 OBS transport から OBS 設定ファイルの読み取りと
  `server_password` の取得経路を削除した。両 transport は認証無効の
  `127.0.0.1:4455` だけへ接続し、認証要求時はパスワードなしで失敗して
  `NeedsAttention` / `OBS を表示` へ誘導する。認証ありの従来自動設定は使えなくなるが、
  明示された秘匿要件を優先した。既存 OBS の手動設定と認証無効環境は従来どおり動作する。
- overlay token は設定 v2 から削除し、NicoFlow 起動ごとの UUID としてメモリだけに
  保持するようにした。旧 v2 設定の `server.token` は読み込み時に除去し、バックアップも
  token を含まない JSON へ置き換えた。プレビューは token を含まない `/preview` と
  同一オリジン限定 WebSocket を使う。手動 OBS 設定は画面に入力欄を置かず、
  `OBS 用 URL をコピー` の明示操作時だけクリップボードへ渡す。
- Studio を UI で有効化した直後に `studio_prepare` を自動実行するようにした。
  アプリ起動時だけでなく設定変更時も OBS の起動、接続、最小化まで自動で進む。
  実機ではmacOSの`--minimize-to-tray`が通常ウィンドウを生成せず復旧不能になり、
  System Eventsによる最小化解除もAutomation許可待ちで停止した。Windowsは
  `--minimize-to-tray`、macOSは通常起動後に`NSRunningApplication.hide`で隠す方式へ
  変更した。最新バイナリで自動起動・接続、`OBS を表示`、再起動後の復元を確認した。
- 本番 transform 要求が既存の alignment、bounds type、bounds width/height を保持し、
  `OBS_BOUNDS_NONE` では bounds の幅・高さを送らないことを追加テストで確認した。
- NicoFlow 更新の起動時確認とインストールを、Studio 配信 phase が `Starting`、
  `Live`、`Stopping`、`Unknown` の間は抑止するようにした。4 phase の拒否と
  `Idle` / `Error` の許可を Unit test で確認した。
- Studio 有効起動では、OBS 準備と配信状態同期が終わるまで NicoFlow 更新確認を
  開始しないよう順序を修正した。OBS 側が既に配信中でも、初期 `Idle` を見て更新確認が
  先行する競合を避ける。起動分岐はコードレビューし、全テスト、check、clippyを通した。
- 画像適用前の読み取りで現在 file または transform を取得できない場合は、OBS を
  変更せず中止するようにした。新規管理ソースを途中で作成した場合は入力とシーン
  アイテムを後始末する。読み取り失敗、初回ジャーナル保存失敗の回帰テストを追加した。
- `manageTransform=false` の既存画像ソースでは transform を変更せず、fit 変更要求も
  `INVALID_INPUT` として拒否する。既存配置を保持する回帰テストを追加した。
- 配信開始・停止を Controller 全体の Mutex で直列化し、二重クリックなどで並行実行
  された場合は後続を `BUSY` とする。開始処理中の2回目の開始が OBS を二重に
  要求せず、1回目だけが `Live` へ遷移する回帰テストを追加した。
- OBS の更新・権限モーダルを疑う読み取り専用ウィンドウ状態を Controller に接続した。
  fake 注入では配信中でも `NeedsAttention` と `Live` を併存し、start / stop を
  呼ばず、疑い解消後の WebSocket 状態取得成功で `Ready` へ戻ることを確認した。
  OS probe を100 ms遅延させて snapshot を重ねても probe が1回だけ実行され、
  定期更新の重複で探索が積み上がらないことを確認した。
  探索中に snapshot task をキャンセルしても Drop guard で状態を解除し、次回の
  probe が再開できることを確認した。
  起動中のモーダル疑いも `NeedsAttention` へ遷移し、解消後に直前の起動 phase へ
  戻ることを確認した。
  macOS CoreGraphics probe は画面収録権限の制約により、実際の OBS ダイアログを
  返さず `Unknown` となる場合があることを確認した。この場合は誤って
  `NeedsAttention` を確定せず、長期再接続のフォールバックでユーザー確認へ導く。

## 4. Phase 状況

| Phase | 状態 | 根拠 |
|---|---|---|
| 1 | Pass | v2 移行、バックアップ、未知版拒否、検証、IPC、revision reducer、無効時回帰 |
| 2 | Pass（正常経路） | macOS正常経路Pass。Windows 11 / OBS 33.0.3でToolhelp32検出、所有OBS自動起動、表示復旧、旧PID消失競合、ユーザーOBS維持、実OBS再起動後の所有PID復元を確認 |
| 3 | Pass | PNG/JPEG、容量、寸法、破損、SHA-256、不変世代、履歴、パス封じ込めを自動検証 |
| 4 | Pass（macOS / Windows正常経路） | 作成・明示登録、transform、ジャーナル、読み戻し、ロールバック、Uncertain、reconcileを自動検証。Windows実配信でも20回差し替え、失敗0、p95 599ms、配信再開始なしを確認 |
| 5 | Partial Pass | macOS 正常経路とFinderからの実D&DがPass。Windows 11 / DPI 100/125/150/175% で既存画面統合、長い日本語名、ファイル選択、D&D、履歴、エラー表示を確認。200% DPIとスクリーンリーダーは未検証 |
| 6 | Partial Pass / Blocked項目あり | Windows限定公開34分43秒、macOS限定公開34:59、各20回差し替え、実コメント、視聴者タブ再生、所有OBS、実OBS再起動、OBS 28/30/31/33互換性はPass。Windows 10、OBS 29/32、音声、DPI 200%、配信tray終了E2E、署名・更新が未完了 |

## 5. 実機・互換性

| 項目 | 結果 | 備考 |
|---|---|---|
| OBS `image_source` 作成・file 変更・読み戻し | Pass | Phase 0 スパイク、配信停止状態で 3 回 |
| OBS 終了イベント | Pass | `ExitStarted` |
| contain / cover / stretch | Pass | OBS 33.0.3 |
| NicoFlow からの OBS 起動 | Pass | macOSに加え、Windows 11でOBS未起動から自動起動。PID 15804/23048、親PID NicoFlow、`--minimize-to-tray`を確認 |
| 所有 PID のみの最小化 | Pass | macOS AppKitとWindows `ShowWindow(SW_MINIMIZE)`。非所有プロセス非操作はfake test Pass |
| `OBS を表示` による復旧 | Pass | macOS AppKit、Windows Win32。Windows はユーザー起動 OBS を 82ms で前面化 |
| 配信開始・停止 | Pass（macOS / Windows） | WindowsでもNicoFlowから限定公開配信を開始し34分43秒継続。停止要求後NicoFlow/OBSは`idle / ready`、YouTubeは終了猶予後に`Stream Finished`へ遷移 |
| OBS 再起動後の reconcile | Pass（実機） | 限定公開配信中にOBS終了確認モーダルを表示し、自動操作せず`NeedsAttention`。手動承認後、再接続・表示・配信再開を確認 |
| NicoFlow 正常終了時の OBS 終了 | Partial Pass | macOS所有OBSはPass。Windowsはユーザー起動OBS維持と実OBS `Child`の所有終了Pass。trayメニューからの最終版実機終了は今後も回帰対象 |
| macOS | Pass（正常経路） / Blocked（異常系） | OBS 33.0.3 で自動起動・非表示・表示・終了・再接続・配信開始/停止・画像差し替え・実D&D・実YouTubeコメントを確認。実再起動、更新モーダル、ディスク枯渇は未完了 |
| Windows 11 23H2 x64 | Pass（正常経路） / Blocked（残項目） | OBS 28.1.2 / 30.2.3 / 31.1.2 / 33.0.3で接続、scene/input取得、管理画像source作成・適用・読み戻しを確認。所有OBS、表示復旧、実再起動、限定公開配信、実コメントもPass。Windows 10、DPI 200%、OBS 29/32は未完了 |
| OBS 28 / 30 / 31 / 33 | Pass | Windowsで28.1.2、30.2.3、31.1.2、33.0.3を確認。各版でWebSocket接続、現在シーン、入力一覧、scene item取得、管理画像sourceの作成・適用・読み戻しがPass |
| OBS 29 / 32 | Blocked | 該当版の実機バイナリを用意していない。OBS 27拒否はfake protocolでPass |
| 30 分配信 | Pass（テレメトリ / 視聴者再生） | Windows 34分43秒。31分監視で62有効サンプル、非Live 0、OBS未Ready 0、最大drop 0。別タブで限定公開ライブ再生を確認。音声は0 kbps設定のため判定不能 |
| 20 回差し替え | Pass（Windows実配信） | 20回 / 失敗0、p95 599ms、非Liveサンプル0。視聴者タブでライブ再生を継続確認。20画像を個別フレーム比較する目視は未実施 |
| 署名・更新・ロールバック | Blocked | リリース手順未実行 |

## 6. Must 受け入れ

| 条件 | 状態 |
|---|---|
| Unit / Contract の回帰 | Pass |
| fake WebSocket の切断・認証失敗・無応答 | Pass（実プロトコル相当、OBS 28 handshake と OBS 27 拒否を含む） |
| 初回接続失敗からのバックオフ復旧 | Pass（mock。認証失敗の `NeedsAttention` 維持、イベント購読開始、通信失敗継続時の注意喚起、`Ready` 復帰） |
| macOS 自動起動・自動非表示 | Pass（OBS 33.0.3。正常終了後の再起動でも手動操作なし） |
| macOS `OBS を表示` | Pass（非表示解除・前面化、15秒後も表示維持） |
| 実 OBS 再起動・実接続断からの復旧 | Pass（正常経路） | 終了モーダルは自動操作せず、手動承認後に`reconnecting → ready`、`OBSを表示`、配信再開を確認 |
| macOS / Windows 必須マトリクス | Partial Pass（WindowsはOBS 28/30/31/33 Pass。OBS 29/32、Windows 10、macOS版別マトリクスはBlocked） |
| L-ACCEPT-01 / 02 | Partial Pass | Windows 34分43秒 / macOS 34:59、各20回差し替え、p95 599ms、drop 0、macOS/Windows実コメント、OBS client `onScreen=1`、視聴者タブのライブ再生はPass。音声は0 kbpsで判定不能、20画像の個別視聴確認は未実施 |
| L-ACCEPT-03 / 04 | Partial Pass | ソース削除・保存失敗等の自動注入はPass。Windowsでユーザー起動OBS維持と、実OBS `Child`の正常終了を確認。配信中のtray終了と所有OBS連動は追加回帰対象 |
| NicoFlow 終了フックの自動回帰 | Pass（所有 `Child` のみ終了、二重終了安全、非所有プロセス維持、`stop_stream` 0回） |
| 実 OBS での終了連動 | Partial Pass（macOS所有OBS終了Pass。Windowsユーザー起動OBS維持Pass。Windows所有OBSと配信中の終了は未実施） |
| p95 1.5 秒の実配信測定 | Pass（Windows実配信20回、p95 599ms） |
| 実機ログの秘密情報 sentinel 検査 | Pass（Application Support 配下 0件） |
| overlay token の保存・表示・プレビュー URL 露出 | Pass（自動契約。実機ログ検査は別項目で Blocked） |
| OBS モーダル検知の fake / contract | Pass（`NeedsAttention`、配信継続、start / stop 0回、解消後 `Ready`） |
| OBS 更新ダイアログからの表示復旧 | Blocked |
| 既存コメント・NG・スーパーチャット・リプレイ・診断の自動回帰 | Pass。Windows実ライブでは実コメント7件を受信し、YouTubeとOBSで表示を確認。スパチャ・メンバー通知の実ライブ発生は未実施 |
| `studio.enabled=false` のロールバック | Pass（自動回帰。接続切断、所有 OBS のみ表示復旧、配信非停止、イベント無視、再有効化再接続） |

mock transport では、二重切断イベントで再接続タスクが重複しないこと、
初回接続と既存接続の認証失敗が `NeedsAttention` を維持したままバックオフ再試行で
復旧すること、配信中の切断を `Unknown` として保持することを追加確認した。
実プロトコル相当の fake WebSocket では、突然の
切断、Hello 無応答のタイムアウト、認証失敗、OBS 28 handshake、OBS 27 拒否を
確認した。実OBS再起動と実接続断もWindowsの限定公開配信で正常復旧を確認した。

Windows の OBS プロセス検出は、最終的に `tasklist` 子プロセスを使わず Toolhelp32 で
直接プロセスを列挙する実装へ変更した。GUIアプリ内で `tasklist` の標準入力を継承すると
`studio_prepare` が `Launching` のまま停止したため、Windows固有の修正を行った。
自動準備、画像履歴、サムネイル処理の失敗ログは OS エラー文字列を出さず、
安全なコードまたは error kind だけを記録する。

## 7. 承認が必要な未実施操作

次の操作は利用者への影響があるため、目的を説明して個別承認を得てから実行する。

1. 更新ダイアログ、実ディスク枯渇、ロールバック失敗を統制環境で再現する。
2. Windowsで配信中にtrayからNicoFlowを終了し、所有OBSと配信だけが終了するE2Eを確認する。

## 8. リリース判定

**現時点では macOS / Windows 正常経路の MVP 実装完了・正式リリース未承認。**

macOS / Windowsの限定公開配信、実画像差し替え、実コメント、表示復旧、
画像操作、実OBS再起動、所有OBS、OBS 28/30/31/33、最新ad-hoc bundleは
確認済みだが、Windows 10、OBS 29/32、音声、DPI 200%、配信tray終了E2E、
署名・更新、ロールバックがBlockedのため、正式リリース不可とする。

## 9. 次の作業

1. 音声入り限定公開配信で映像・音声、音声ずれ、20画像の反映を視聴者側で確認する。
2. 配信中の OBS 再起動・接続断、ディスク枯渇、ロールバック失敗を承認付き統制環境で
   注入し、復旧結果を記録する。
3. Windows所有OBSで配信中にNicoFlowを正常終了し、所有OBSだけが終了することを確認する。
4. Windows 10 1809、OS表示倍率200%、スクリーンリーダーを確認する。
5. OBS 29 / 32系を追加検証する。
6. Windowsコード署名、macOS Developer ID署名・公証、更新、ロールバックを実施する。

## 10. 2026-12-11 Windows 実機結果

### 10.1 環境と成果物

| 項目 | 実測値 |
|---|---|
| OS | Windows 11 23H2、build 22631.2861、x64 |
| OBS | 33.0.3、obs-websocket 5.7.6 / RPC 1 |
| WebView2 | 158.0.4370.61 |
| DPI | 150%（2 displays、144 dpi） |
| Rust | 1.100.1、`x86_64-pc-windows-msvc` |
| App | `src-tauri/target/release/nicoflow.exe`（20,212,224 bytes） |
| Installer | `src-tauri/target/release/bundle/nsis/NicoFlow_0.1.0_x64-setup.exe`（4,677,812 bytes） |
| Signature | 両方 `NotSigned`。署名証明書がないため Blocked |
| App SHA-256 | `414F26F86BFAC80F0EEBC697226ACA6B1E0FF69EF1ABF2621F9EFA1693D90E48` |
| NSIS SHA-256 | `343AF8A12BD5D3119319C0392FB7EDC48E297DA5CF218BA3D347640F691222A8` |

### 10.2 Windowsで修正した不具合

1. `cargo check --all-targets` でUnix専用プロセステストと未使用helperがWindowsにも
   コンパイルされていた。Unix限定の `cfg` を追加した。
2. Studio準備が長時間終わると、`OBS Hidden Studio` と `OBS を表示` が無効化され、
   ユーザーが復旧・無効化できなかった。長時間準備と復旧操作を分離し、表示操作に
   3秒のUIウォッチドッグを追加した。
3. `studio_show_obs` が表示後の重い状態取得を待っていた。同期済みsnapshotのイベントを
   即時送信し、表示処理を待たせないようにした。
4. WindowsのPowerShell `Add-Type` によるウィンドウ制御が終了せず、表示操作が停止した。
   OBSウィンドウの表示・最小化・注意状態検知をWin32 APIへ置き換えた。
5. OBSの `GDI+ Window`、`_q_titlebar`、統計、ドッキング補助ウィンドウを操作・
   モーダル誤検知していた。OBS本体タイトルと実際のダイアログだけを対象にした。
6. GUIアプリ内の `tasklist` 子プロセス待機でOBS検出が `Launching` のまま停止した。
   Toolhelp32による直接プロセス列挙へ変更した。
7. WindowsでJPEGサムネイルの一時ファイルを読み取り専用で開いて `sync_all()` し、
   サムネイル生成が失敗していた。読み書き可能なハンドルへ変更し、通常取込で
   サムネイル実ファイルが生成される回帰テストを追加した。
8. WindowsのリプレイURL例が画面・文書間で不一致だった。画面の例を中立化し、
   Windowsでは `replay://C:/...` を使う手順を明確化した。
9. OBS再起動後のreconnect成功時に `owned_pid` がsnapshotへ復元されず、
   NicoFlowが起動したOBSでも所有PIDが消えていた。Ready遷移時に所有PIDを再同期する。
10. OBS起動直後はプロセスが存在してもメインウィンドウ未生成の期間があり、
    `OBS を表示` の初回activateが `WINDOW_UNSUPPORTED` となっていた。ウィンドウが
    生成されるまで最大10秒、操作を再試行する。
11. 終了途中の旧OBS PIDが数百ミリ秒だけ残る間に表示要求が成功扱いとなり、その後
    OBSが消えて復旧しない競合を実配信で確認した。表示要求は生きたウィンドウを再確認し、
    旧プロセス消失後は新規所有OBSを起動するまで再試行する。
12. 2026-12-12に、デスクトップショートカットが修正前の`dist/windows`ビルド
    （SHA-256 `C96F6078...71A0E7`）を起動し、旧コードの`tasklist.exe`により
    Windows Terminalが複数表示される再発を確認した。最新mainからWindows x64を
    再ビルドし、`dist/windows`をSHA-256
    `414F26F86BFAC80F0EEBC697226ACA6B1E0FF69EF1ABF2621F9EFA1693D90E48`
    へ更新した。更新版の起動18秒後、子プロセスはWebView2と所有OBSだけで、
    `tasklist.exe`、PowerShell、CMD、Windows Terminalは0件だった。

### 10.3 Windows実機で確認できた項目

| 検証 | 結果 | 実測・備考 |
|---|---|---|
| Tauri実起動 | Pass | x64 appが起動、ウィンドウ応答あり |
| 最小ウィンドウ | Pass | 実ウィンドウ720×540、`scrollWidth=clientWidth=691`、横overflow 0 |
| DPI相当 | Partial Pass | WebView2 deviceScaleFactor 1.0 / 1.25 / 1.5 / 2.0で横overflow 0。OS表示倍率の実変更はBlocked |
| WebSocket接続 | Pass | `127.0.0.1:4455`、認証無効で `Ready`、scene `シーン` |
| IPv4 / IPv6 loopback | Pass | `127.0.0.1:4455`、`[::1]:4455` とも到達 |
| Firewall | Pass（影響なし） | Domain / Private / Public 有効でもloopback接続可 |
| 所有OBS自動起動 | Pass | OBS未起動から自動起動。PID 15804 / 23048、親PID NicoFlow、`--minimize-to-tray` |
| OBSブラウザソース | Pass | `NicoFlow` sourceを診断で確認 |
| `OBS を表示` | Pass | CUAユーザー操作後、OBS PID 18756がforegroundへ復帰 |
| OBS終了・再接続 | Pass | 終了検知は約0.3〜2.5秒で`reconnecting`。手動ウィンドウ表示後、`ready`と所有PIDを再同期 |
| 旧PID消失競合からの復旧 | Pass | PID 5372終了直後に表示を1回要求し、PID 23048の新OBSを起動。4.782秒で完了 |
| Studio無効化・再有効化 | Pass | `ready → stopped → ready` |
| 管理画像ソース | Pass | 長い日本語名で画像source作成、OBS file一致 |
| 管理ソース削除・復旧 | Pass | OBSから削除後は別sourceへ切り替えず警告、current asset再適用でsourceを再作成 |
| PNG / JPEG | Pass | file pickerから双方を適用 |
| HTML5 D&D | Pass | 3 PNGをdrop、連続適用 |
| contain / cover / stretch | Pass | OBS transform、中央 `960,540`、`boundsType=None` |
| 同一内容再利用 | Pass | 同一SHA-256で同assetを再利用 |
| 同一パス内容変更 | Pass | SHA-256とassetIdが更新、履歴2件 |
| canonical absolute path | Pass（自動） | transportへ渡すmanaged pathがabsoluteかつcanonical |
| UNC・空白・日本語パス | Pass | `\\\\localhost\\C$\\...\\写真 テスト.jpg`を取込み。OBS fileは`\\\\?\\C:\\...\\NicoFlow\\data\\studio\\images\\...jpg`、`..\\`なし |
| 履歴復帰 | Pass | `main-window.png`へ復帰 |
| 5世代保持 | Pass | 6件目投入後も5件、最新のD&D画像がcurrent |
| 元画像削除 | Pass | 元PNG削除後もmanaged assetをdata URLで読出し |
| App再起動復元 | Pass | slot、5履歴、current asset、OBS Ready、scene一致 |
| サムネイル | Pass（修正後） | 新規取込で13,789-byte JPEGを生成 |
| Unicode絵文字 | Pass | `😀👨‍👩‍👧‍👦🇯🇵` をネイティブ絵文字としてpreview表示 |
| コメントOBS表示 | Pass（test comment） | OBS browser client `onScreen=1`、送信1、drop 0 |
| ローカルリプレイ | Pass | `replay://C:/.../replay_chat.jsonl`、ended、送信6 |
| 診断 | Pass | 7項目、OBSとportがOK |
| ユーザーOBS維持 | Pass | NicoFlow終了後もユーザーOBS PID 18756が存続 |
| 秘密情報sentinel | Pass | `%APPDATA%\NicoFlow` 0件。token/password/stream key/full pathなし |
| Windows x64 build | Pass | app + NSIS、SHA-256取得済み |
| OS表示倍率実変更 | Pass（100 / 125 / 150 / 175%） | DPR 1.0 / 1.25 / 1.5 / 1.75、各倍率で`scrollWidth === clientWidth`。175%は追加確認 |
| `studio.enabled=false` 実機 | Pass | 無効化後`stopped`、OBS PID 23048は残存。再有効化・準備で`ready / シーン`へ復帰 |
| 限定公開配信 | Pass | 2026-12-10 18:59:52 UTC開始、最終停止時34分43秒。YouTube Studioは`Offline / Stream Finished` |
| 実YouTubeコメント | Pass | テストコメント7件。YouTube表示とNicoFlow受信、OBS browser client `onScreen=1`を確認 |
| 31分配信監視 | Pass | 生ログ63行 / 有効62サンプル。非Live 0、OBS未Ready 0、drop最大0、bps 10,026〜10,098 |
| ライブ画像差し替え | Pass | 20回 / 失敗0、p95 599ms。配信再開始なし |
| 視聴者タブ | Pass（映像再生） | 限定公開URLで`LIVE / Unlisted`と継続再生を確認。音声は0 kbps設定のため判定不能 |

### 10.4 Windowsで未完了・Blocked

| 項目 | 状態 | 理由・再開条件 |
|---|---|---|
| 所有OBSの配信中のtray終了連動 | Partial / Blocked | 所有Childの実終了はPass。配信中のウィンドウ終了からtray終了までの完全なE2Eは追加回帰が必要 |
| 音声入り配信・音声ずれ | Blocked | 今回のOBS音声ビットレートは0 kbps。YouTube Studioも128 kbps推奨警告を表示。音声入力を設定した別配信が必要 |
| 20画像の視聴者側個別フレーム確認 | Blocked | ライブ再生とdrop 0は確認したが、20回それぞれの画像を視聴者視点でフレーム比較していない |
| Windows 10 1809 | Blocked | 実機なし |
| DPI 200%実変更 | Blocked | 1920×1080の表示設定では100 / 125 / 150 / 175%のみ選択可能。OS DPR 2.0相当のWebView2検証はPass |
| キーボード全導線・スクリーンリーダー | Partial / Blocked | 一部キー操作は確認。全導線とスクリーンリーダー実機は未実施 |
| OBS 29 / 32 実機 | Blocked | 該当版を用意していない。OBS 28.1.2 / 30.2.3 / 31.1.2 / 33.0.3はPass |
| 認証ありOBS、実認証失敗 | Blocked | パスワード非取得方針のため認証無効環境のみ実機確認 |
| 修正前診断の認証情報露出履歴 | 注意 / 人間対応 | 修正前の診断で標準OBS設定JSONを一度参照した。リポジトリ・成果物・NicoFlow保存領域のsentinelは0件。OBS WebSocket認証を再度有効化する場合はパスワード更新を推奨 |
| 実ディスク枯渇、ロールバック失敗 | Blocked | 注入環境なし。自動注入テストはPass |
| 署名・更新・ロールバック | Blocked | Windowsコード署名証明書、更新鍵、署名済みReleaseなし |
| クリーン環境インストール | Blocked | NSIS起動確認用の別VM/クリーンWindowsなし |

### 10.5 2026-12-11 限定公開配信の詳細

- 対象: `https://www.youtube.com/live/66xDBlasKH8`。公開状態はUnlistedへ変更した。
- NicoFlowの通知源: `https://www.youtube.com/live/66xDBlasKH8`。
- 配信開始: `2026-12-10T18:59:52.442Z`。最終停止時のYouTube表示は34分43秒。
- 画像差し替え: 20回、失敗0、p95適用時間599ms。配信再開始と非Live遷移は0回。
- 監視: `work/live-monitor.csv`。生行63、
  有効サンプル62、`2026-12-11T04:02:00.431+09:00`〜
  `04:32:43.246+09:00`、最終elapsed 1,968.683秒。全有効サンプルで
  `live / ready`、最大drop 0、bps 10,026〜10,098。
  初回の1行は監視スクリプト自身のJSON解析エラーで、製品エラーではない。
- コメント: NicoFlow受信数3から7へ増加。YouTubeチャットに
  `NicoFlow Windows live test 2026-12-11 ✅`等を表示し、NicoFlow側の受信と
  OBSブラウザクライアント`onScreen=1`を確認した。Studio最終表示の総チャットは7。
- 視聴者確認: 別タブで`LIVE`、`Unlisted`、映像再生を確認した。
- 停止: NicoFlowから停止後、NicoFlow/OBSは`stream.idle / ready`へ遷移した。
  YouTubeは約1分間「will end shortly」の終了猶予を表示したため、承認済みの
  End Stream操作を実行した。その後`Offline / Stream Finished`、総チャット7、
  ピーク同時接続2を確認した。
- 音声: OBSの音声ビットレートが0 kbpsで、YouTube Studioに128 kbps推奨の警告。
  NicoFlowの回帰とはせず、音声品質・音声ずれはBlockedのままとする。
- アプリ終了: ウィンドウの閉じる操作は仕様どおりtrayへ格納するためプロセスを維持する。
  trayの「終了」による正常終了後も、ユーザー起動OBS PID 18756が存続することを確認した。
- 秘匿情報: sentinel検査で、WebSocketパスワード、ストリームキー、overlay tokenの
  取得・保存・表示がないことを確認した。

### 10.6 所有OBS・実再起動・DPI・UNCの追加結果

- OBS未起動で配布EXEを起動すると、PID 15804 / 23048のOBSがNicoFlowの子として
  `--minimize-to-tray`付きで起動し、`ready / シーン`へ遷移した。
- OBS PID 5372を終了後、0.3〜2.5秒以内に`ready → reconnecting`、所有PID解除、
  `streamPhase=idle/Unknown`へ遷移した。終了途中のPID 5372が残った状態で
  `OBSを表示`を1回だけ要求し、新PID 23048を起動して4.782秒で復旧した。
- 限定公開中のOBS再起動では、OBSが「OBSは現在アクティブです」の終了確認を表示した。
  NicoFlowはモーダルを自動操作せず`NeedsAttention`を表示した。利用者承認相当の
  OK操作後、`reconnecting`、`OBSを表示`、`ready`、`studio_start_stream`を実行し、
  YouTube Studioで`LIVE / Excellent`への復帰を確認した。
- 実OBS `Child`をNicoFlowと同じProcessManagerで起動・終了するWindows専用テストは
  Pass。起動したPIDだけが正常終了し、二重終了も安全だった。
- OS表示倍率を実際に100 / 125 / 150 / 175%へ変更した。各DPRは1.0 / 1.25 / 1.5 /
  1.75、WebViewの`scrollWidth`と`clientWidth`はそれぞれ940、944、945、947で一致し、
  横overflowは0だった。作業後に150%・1920×1080へ戻した。
- 200%はこのディスプレイ設定の選択肢に表示されなかったため実変更Passにしない。
  WebView2 `deviceScaleFactor=2.0`相当の既存結果は補助証跡としてのみ扱う。
- UNC、空白、日本語を含む`\\\\localhost\\C$\\...\\写真 テスト.jpg`を取込み・適用できた。
  OBS `GetInputSettings.file`は
  `\\\\?\\C:\\Users\\...\\AppData\\Roaming\\NicoFlow\\data\\studio\\images\\...jpg`で、
  絶対・canonical extended-length・管理ルート配下、`..\\`なしを確認した。
- `studio.enabled=false`でOBS PID 23048を終了せずStudioだけが`stopped`となり、
  再有効化・準備で同じPIDへ再接続して`ready`へ戻った。
- OBS 28.1.2、30.2.3、31.1.2、33.0.3をそれぞれ起動し、最終EXEから
  WebSocket接続、現在シーン取得、入力一覧、scene item取得、管理画像sourceの
  作成・適用・読み戻しを確認した。すべてPassした。
- OBS 31.1.2試験中にインストール済みOBS 33.0.3が先に`4455`を使用したため一度混線した。
  OBS 33を終了してポートを空け、OBS 31で再試験してPassした。OBS 29 / 32は未導入のため
  Blockedとする。
- 修正前の診断で標準OBS設定JSONを一度読み、ツール出力へ認証情報が表示された可能性がある。
  現在のコードは設定JSONを読まず、最終sentinel検査はリポジトリ・成果物・保存領域で0件。
  認証を再度有効化する場合は既存WebSocketパスワードの更新を推奨する。
- 2026-12-12に`1920×1080 / 60fps / QuickSync H.264 / 10,000kbps`で
  OBSの「エンコーダーが高負荷です」警告を確認した。配信終了時のログは
  `Total frames output: 17329`、描画遅延`437 / 17,381`（2.5%）、
  エンコード遅延によるスキップ`2,119 / 17,338`（12.2%）だった。
  NicoFlowはエンコーダー設定を変更しないため、Windowsの初期推奨を
  `1920×1080 / 30fps`とし、60fpsは30fpsで安定確認後だけ使用する。

## 11. 2026-12-11 macOS 最終実機回帰

### 11.1 実機結果

| 検証 | 状態 | 実測 |
|---|---|---|
| 最新unsigned `.app`起動 | Pass | `open -n`で起動し、ウィンドウ応答とOBS自動準備を確認 |
| OBS未起動からの自動起動 | Pass | NicoFlow PID 3028の子としてOBS PID 3036が起動。OBSの親PIDは3028 |
| 所有OBSの非表示 | Pass | 接続・準備後、AppKitで`hidden=true, active=false` |
| `OBS を表示` | Pass | `hidden=false, active=true`。16秒後も前面表示を維持 |
| 最小ウィンドウ | Pass | 実測720×540。横スクロールなし、長い日本語ファイル名は省略表示 |
| キーボード操作 | Pass（一部） | Tabで履歴の`戻す`ボタンへフォーカス移動。全導線とスクリーンリーダーは未実施 |
| Unicode絵文字 | Pass | `😀👨‍👩‍👧‍👦🇯🇵`を含むテストコメントを入力・送信し、プレビューのアクセシビリティツリーでネイティブ文字列として確認 |
| Studio無効化 | Pass | 同一OBS PIDを残し、Studioだけ停止。所有OBSを前面表示し、配信開始・停止APIは呼ばれない |
| Studio再有効化 | Pass | 同じOBS PIDへ再接続し、`接続済み / 待機中`へ復帰。OBSは再び`hidden=true` |
| PNGファイル選択 | Pass | 既存`comment-overlay.png`をfile pickerから取込み・適用し、旧画像へ履歴復帰 |
| contain / cover / stretch | Pass | 3モードをUIで切替。終了時は元のContainへ復帰 |
| 履歴復帰 | Pass | `comment-overlay.png`へ切替後、元の長い日本語PNG名へ復帰 |
| OBS終了・再接続 | Pass | 所有OBS PID 3036終了後、UIは`再接続中`。`OBS を表示`で新PID 3786を同じNicoFlowの子として起動し、`接続済み`へ復帰 |
| 所有OBSの連動終了 | Pass | NicoFlow正常終了後、NicoFlow PID 3028と所有OBS PID 3786が終了し、残留なし |
| ユーザー起動OBSの維持 | Pass | OBS PID 3959は親PID 1、`hidden=false`のまま。NicoFlow起動中も非表示化せず、NicoFlow終了後もPID 3959が存続 |
| 診断導線 | Pass（既存機能） | 7項目を実行。終了済みURLのため継続トークンは要確認、OBS接続・`NicoFlow`ソース・port 8787はOK |
| DMG | Partial | `hdiutil verify` VALID、読み取り専用マウントで`NicoFlow.app`とApplicationsリンクを確認 |
| 限定公開ライブ | Pass | `https://www.youtube.com/live/KTg3R6CTZMo`を限定公開で34:59配信。YouTube Studioは`ストリーム完了`、視聴回数1、平均再生時間34:03、最大同時接続1 |
| 30分連続監視 | Pass | 33サンプル、`2026-12-11T02:13:16Z`〜`02:45:17Z`、OBS duration 104.033〜2,024.766秒。全件`streamActive=true / reconnecting=false / congestion=0 / skippedFrames=0` |
| 配信中20回差し替え | Pass | 20/20で`適用済み / 配信中 / drop 0`。`comment-overlay.png`、orca、`studio-ready.png`、`main-window.png`を巡回し、配信再開始なし |
| 視聴者側映像 | Pass | ライブ開始、画像切替後の`comment-overlay.png`、最終画像を別タブで再生し、限定公開表示と継続再生を確認 |
| 配信停止 | Pass | NicoFlowは`配信中 → 待機中 / 00:00:00`、OBSは`streamActive=false / duration 0 / totalFrames 63024`、YouTube Studioは`ストリーム完了` |
| ライブ後の所有OBS連動終了 | Pass | 終了前はNicoFlow PID 5363の子OBS PID 5370。NicoFlow正常終了後、両PIDとも終了し残留なし |
| YouTube実コメント | Pass | `https://www.youtube.com/live/NeV9Z9T8bP8`の短時間限定公開で実チャット4件を投稿。NicoFlowは`受信4 / 送信4 / フィルタ0 / ローカルドロップ0`、OBSクライアントは`onScreen=1 / queue=0 / local drop=0`。視聴者側チャットにも4件を確認 |
| Finderからの実D&D | Pass | FinderとNicoFlowを左右配置し、`comment-overlay.png`を実画面座標でdrag。NicoFlowへ取込み、`578 × 338 / 20 KiB`、プレビュー、画像スロット、履歴、`画像を適用しました。`を確認 |

試験後の設定は`studio.enabled=true`、スロット1件、fitは`contain`へ戻した。
配信停止後、NicoFlow正常終了に伴い所有OBSも終了し、NicoFlow / OBSとも停止した状態へ戻した。

### 11.2 署名・公証・Gatekeeper

| 検証 | 結果 | 理由 |
|---|---|---|
| `codesign --verify --deep --strict` | Fail / Blocked | `code has no resources but signature indicates they must be present` |
| `spctl --assess --type execute` | Fail / Blocked | 同上。Developer ID署名ではない |
| `xcrun stapler validate` | Fail / Blocked | 公証ticketが無い |
| `hdiutil verify` | Pass | DMGのCRCはVALID |
| Developer ID署名 | Blocked | Keychainに有効なcodesigning identityが0件 |
| 公証 | Blocked | Apple ID / Team ID / app-specific password等が未設定 |
| Gatekeeper受け入れ | Blocked | 正式署名・公証済み成果物が無い |

`Signature=adhoc, linker-signed`はTauriビルドのローカル実行用であり、
Developer ID署名、公証、Gatekeeper Passとして扱わない。

### 11.3 今回未実施・Blocked

| 項目 | 状態 | 再開条件 |
|---|---|---|
| macOS最新アプリでの30分以上の限定公開配信 | Pass | 34:59配信、33サンプル、YouTube視聴者側再生、自動`ストリーム完了`まで確認 |
| macOS最新アプリでの実画像20回差し替え | Pass | 20/20適用、全件drop 0、配信再開始なし。視聴者側は複数種類の切替フレームを確認 |
| macOS実ドラッグ＆ドロップ | Pass | Finderから`comment-overlay.png`を実D&Dし、取込み、プレビュー、履歴、OBS管理画像への適用まで確認 |
| macOS最新アプリでの実YouTubeコメント受信 | Pass | 短時間限定公開で外部チャット4件を投稿し、NicoFlowで受信4・送信4、OBSクライアントで`onScreen=1 / queue=0 / drop=0`を確認。YouTube視聴者側にも4件を表示 |
| OBS更新・権限モーダル表示中の復旧 | Blocked | 統制環境でモーダルを再現し、自動操作せず`OBS を表示`で復旧する |
| 実ディスク枯渇、ロールバック失敗 | Blocked | 統制環境で注入する。自動注入テストはPass |
| OBS認証あり・認証失敗 | Blocked | パスワード非取得方針を維持したまま、認証無効以外の試験環境を用意する |
| Developer ID署名・公証・Gatekeeper | Blocked | KeychainまたはCI secretsへ証明書と公証資格情報を設定する |
| 更新・ロールバック | Blocked | 署名済みRelease、更新署名鍵、1つ前のバージョンを用意する |
