# NicoFlow OBS Hidden Studio 検証・受け入れ記録

| 項目 | 内容 |
|---|---|
| 状態 | Phase 1〜5 Pass（macOS 実機）、Phase 6 Blocked（Windows・障害注入・配布未完了） |
| 記録日 | 2026-12-09 |
| 対象ブランチ | `codex/obs-hidden-live-image-swap` |
| リビジョン | 未コミット作業ツリー |
| 機能フラグ | `studio.enabled=false` を既定値として維持 |
| 実装計画 | [実装計画](OBS_HIDDEN_STUDIO_IMPLEMENTATION_PLAN.md) |
| テスト計画 | [テスト・受け入れ計画](OBS_HIDDEN_STUDIO_TEST_PLAN.md) |
| 詳細設計 | [詳細設計](OBS_HIDDEN_STUDIO_DETAILED_DESIGN.md) |

## 1. 判定

Phase 1〜5 の実装、macOS 実機での正常経路、限定公開配信 30 分 27 秒、
配信中の画像差し替え 20 回を完了した。Phase 6 は異常系の実機受入と
Windows / 配布経路が残っているため **Blocked** とする。

MVP は macOS / OBS 33.0.3 の正常経路を受け入れ済みだが、次の理由から
正式リリース可能とは判定しない。

- Windows 実機と OBS 28 / 29 の互換性が未検証。
- 実 OBS 再起動・実接続断、実ディスク枯渇、ロールバック失敗の実機注入が未実施。
- 視聴者側の30分連続映像・音声を独立に目視確認していない。
- 配信中のコメント取得欄に解析エラーが表示され、ライブコメントの実回帰を確認できていない。
- OBS 更新ダイアログ表示中の復旧と、ユーザー起動 OBS を残した終了連動が未検証。
- Developer ID 署名、公証、更新、ロールバックが未完了。

`studio.enabled=false` の安全なロールバック経路は維持されている。実行中の無効化は
Studio WebSocket を閉じ、所有 OBS だけを前面へ戻し、配信停止や OBS プロセス終了を
行わない。限定公開配信中の一時無効化でも配信継続、所有 OBS の表示復旧、再有効化後の
再接続を確認した。更新モーダル表示中の無効化・復旧は未検証とする。

## 2. 検証環境

| 項目 | 値 |
|---|---|
| macOS | 27.0.1 |
| OBS Studio | 33.0.3 |
| obs-websocket | 5.7.6 |
| obs-websocket RPC | 1 |
| 観測中の OBS プロセス | NicoFlow の子プロセスとして起動。最新ビルドでも親子 PID 関係と終了連動を確認 |
| Windows 実機 | なし |
| YouTube 限定公開配信 | 2026-12-09 に実施。30 分 27 秒、画像差し替え 20 回 |

## 3. 自動検証結果

| 検証 | コマンド | 結果 |
|---|---|---|
| Rust unit / integration | `cargo test --all-targets` | Pass: 191 passed, 0 failed |
| Rust compile | `cargo check --all-targets` | Pass |
| Rust linked build | `cargo build` | Pass（debug） |
| macOS app bundle | `cargo tauri build --bundles app` + ローカル `codesign --force --deep --sign -` | Partial Pass: 最新コードの ad-hoc 再署名は 22.43 MiB、arm64、`codesign --verify --deep --strict` Pass。binary SHA-256 `9602d47fff1373e480644b0696f9de80a7d5b79668fac905ef68ed892d6ddc81`、CDHash `93c02d9feda11364640abd93a534c085b21102a8`。`Signature=adhoc`、`TeamIdentifier=not set`。正式署名・公証は未実施 |
| macOS ad-hoc DMG | 最新 App から `hdiutil create` | Partial Pass: `NicoFlow_0.1.0_aarch64-adhoc-live-validated.dmg` は 7.2 MiB、`hdiutil verify` Pass、読み取り専用マウント後の strict codesign も Pass。DMG SHA-256 `9d9b4ef996c4342f87b3774e8ba15baf39827115e0b84e46e71050cdc1fa018e`。正式署名済み配布物ではない |
| Rust lint | `cargo clippy --all-targets -- -D warnings` | Pass |
| Rust format | `cargo fmt --all --check` | Pass |
| Node tests | `node --test overlay/ scripts/ web/` | Pass: 66 passed |
| JavaScript syntax | `node --check`（overlay / web の JS） | Pass |
| Markdown relative links | `node scripts/verify-docs.mjs` | Pass: 21ファイル |
| Diff whitespace | `git diff --check` | Pass |
| Secret sentinel scan | `node scripts/verify-docs.mjs` | Pass: 0件 |
| 実機ログ・設定 sentinel | `node scripts/verify-docs.mjs "$HOME/Library/Application Support/NicoFlow"` | Pass: 0件 |
| WebSocket 認証情報の非取得 | 実装検索と fake WebSocket | Pass: `server_password` / `detect_credentials` の実装参照 0件。認証要求はパスワードなしで `ObsAuthFailed` となり、`NeedsAttention` へ安全に分類 |
| overlay token の非保存・非表示 | 設定移行 test、preview route test、静的 DOM test | Pass: 起動ごとのメモリ内生成、旧設定 token の除去、sanitize 済み backup、token 非含有 preview、手動 URL の一時コピーを確認 |
| UI static fallback | 701〜720 px、長い日本語名、150% DPI、キーボード、PNG 取込・適用・履歴 | Pass。Busy表示追加後も in-app browser 623 px で長い日本語名の横スクロール・重なりなし |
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
| 2 | Pass（macOS 正常経路） | プロセス所有権、自動起動、自動非表示、`OBS を表示`、正常終了連動、再接続、fake WebSocket、限定公開配信の開始・停止・状態同期を確認。実 OBS 再起動の受入は Phase 6 |
| 3 | Pass | PNG/JPEG、容量、寸法、破損、SHA-256、不変世代、履歴、パス封じ込めを自動検証 |
| 4 | Pass（macOS 正常経路） | 作成・明示登録、transform、ジャーナル、読み戻し、ロールバック、Uncertain、reconcile を自動検証し、実配信中に20回差し替えて配信再開始なしを確認 |
| 5 | Pass（macOS 正常経路） | 既存画面統合、各状態表示、D&D、履歴、キーボード、最小幅、長い日本語名、実 Tauri/OBS 結合を確認。スクリーンリーダーと Windows DPI は Phase 6 |
| 6 | Blocked | 限定公開30分・20回差し替え・macOS正常経路・最新bundleはPass。Windows、OBS 28/29、実障害注入、視聴者側確認、正式配布が未完了 |

## 5. 実機・互換性

| 項目 | 結果 | 備考 |
|---|---|---|
| OBS `image_source` 作成・file 変更・読み戻し | Pass | Phase 0 スパイク、配信停止状態で 3 回 |
| OBS 終了イベント | Pass | `ExitStarted` |
| contain / cover / stretch | Pass | OBS 33.0.3 |
| NicoFlow からの OBS 起動 | Pass（macOS） | OBS 33.0.3 を子プロセスとして起動 |
| 所有 PID のみの最小化 | Pass（macOS） | 最終バイナリで `hidden=true`、15秒後も維持。非所有プロセス非操作は fake test Pass |
| `OBS を表示` による復旧 | Pass（macOS・通常ダイアログ） | AppKit で非表示解除と前面化を確認。更新モーダル中の最終確認は未実施 |
| 配信開始・停止 | Pass（macOS） | NicoFlow から限定公開配信を開始し、30分27秒後に停止。OBS/UI双方で状態一致 |
| OBS 再起動後の reconcile | Blocked（実機） | mock は Pass |
| NicoFlow 正常終了時の所有 OBS 終了 | Pass（macOS） | 最終バイナリで親子プロセスが 1 秒後に終了。最終終了後は正常再起動できた |
| macOS | Pass（正常経路） / Blocked（異常系） | OBS 33.0.3 で自動起動・非表示・表示・終了・再接続・配信開始/停止・画像差し替えを確認。実再起動、更新モーダル、ディスク枯渇は未完了 |
| Windows 10 1809+ | Blocked | Windows 実機なし。`tasklist` CSV解析は3テスト Pass、Windows CI jobは未実行。ローカル cross-check は `ring` の MSVC C ヘッダー不足で停止 |
| OBS 28 / 29 | Blocked | 実機なし。OBS 28 は fake WebSocket の handshake のみ Pass |
| OBS 30+ | Partial | OBS 33.0.3 のみ |
| 30 分配信 | Partial Pass | 30分27秒、drop/congestion/skipped 0。視聴者側の独立目視は未実施 |
| 20 回差し替え | Pass（テレメトリ） | 実配信で20回差し替え、配信再開始なし。視聴者側画像と p95 は未記録 |
| 署名・更新・ロールバック | Blocked | リリース手順未実行 |

## 6. Must 受け入れ

| 条件 | 状態 |
|---|---|
| Unit / Contract の回帰 | Pass |
| fake WebSocket の切断・認証失敗・無応答 | Pass（実プロトコル相当、OBS 28 handshake と OBS 27 拒否を含む） |
| 初回接続失敗からのバックオフ復旧 | Pass（mock。認証失敗の `NeedsAttention` 維持、イベント購読開始、通信失敗継続時の注意喚起、`Ready` 復帰） |
| macOS 自動起動・自動非表示 | Pass（OBS 33.0.3。正常終了後の再起動でも手動操作なし） |
| macOS `OBS を表示` | Pass（非表示解除・前面化、15秒後も表示維持） |
| 実 OBS 再起動・実接続断からの復旧 | Blocked |
| macOS / Windows 必須マトリクス | Blocked |
| L-ACCEPT-01 / 02 | Partial Pass | 30分27秒と実差し替え20回、OBSテレメトリはPass。視聴者側映像・音声、p95は未確認 |
| L-ACCEPT-03 / 04 | Blocked | 実障害注入、配信中のNicoFlow終了、ユーザー起動OBS維持が未実施 |
| NicoFlow 終了フックの自動回帰 | Pass（所有 `Child` のみ終了、二重終了安全、非所有プロセス維持、`stop_stream` 0回） |
| 実 OBS での終了連動 | Partial Pass（配信停止後の NicoFlow 正常終了で所有 OBS 終了。配信中の終了とユーザー起動 OBS の維持は未実施） |
| p95 1.5 秒の実配信測定 | Blocked（Phase 0 の 3 標本は 11 / 34 / 17 ms） |
| 実機ログの秘密情報 sentinel 検査 | Pass（Application Support 配下 0件） |
| overlay token の保存・表示・プレビュー URL 露出 | Pass（自動契約。実機ログ検査は別項目で Blocked） |
| OBS モーダル検知の fake / contract | Pass（`NeedsAttention`、配信継続、start / stop 0回、解消後 `Ready`） |
| OBS 更新ダイアログからの表示復旧 | Blocked |
| 既存コメント・NG・スーパーチャット・リプレイ・診断の自動回帰 | Pass（実ライブコメントは解析エラーで Blocked） |
| `studio.enabled=false` のロールバック | Pass（自動回帰。接続切断、所有 OBS のみ表示復旧、配信非停止、イベント無視、再有効化再接続） |

mock transport では、二重切断イベントで再接続タスクが重複しないこと、
初回接続と既存接続の認証失敗が `NeedsAttention` を維持したままバックオフ再試行で
復旧すること、配信中の切断を `Unknown` として保持することを追加確認した。
実プロトコル相当の fake WebSocket では、突然の
切断、Hello 無応答のタイムアウト、認証失敗、OBS 28 handshake、OBS 27 拒否を
確認した。実 OBS 再起動と実接続断の受け入れは未実施。

Windows の OBS プロセス検出は `tasklist` の英語表示文字列に依存せず、CSV の PID を
解析する実装へ変更した。引用符付きCSV、大文字小文字、無関係プロセス、
ローカライズされた「タスクなし」メッセージの3テストは Pass した。GitHub Actions に
Windows の Rust test と Clippy job、フロント全テスト、Markdownリンクと秘密情報の
検査を CI に追加したが、未Pushのため CI 実行結果はない。
ローカルの `x86_64-pc-windows-msvc` 向け `cargo check --all-targets` も試行したが、
macOS 上に MSVC C ヘッダー環境がないため `ring` の `assert.h` 不足で停止した。
Windows 実機では未検証である。自動準備、画像履歴、サムネイル処理の失敗ログは
OS エラー文字列を出さず、安全なコードまたは error kind だけを記録するよう変更した。

## 7. 承認が必要な未実施操作

次の操作は利用者への影響があるため、目的を説明して個別承認を得てから実行する。

1. 配信中の OBS 再起動と再接続を確認する。
2. 配信中に NicoFlow を正常終了し、所有 OBS と配信が終了すること、ユーザー起動 OBS は
   終了しないことを確認する。
3. 更新ダイアログ、実ディスク枯渇、ロールバック失敗を統制環境で再現する。
4. Windows 実機で PID、ウィンドウ、DPI、パス、終了連動を確認する。

## 8. リリース判定

**現時点では macOS 正常経路の MVP 実装完了・正式リリース未承認。**

限定公開配信、実画像差し替え、macOS の自動起動・表示復旧・終了連動、
最新 ad-hoc bundle は確認済みだが、Windows、実障害復旧、視聴者側確認、
Developer ID 署名・公証・更新・ロールバックが Blocked のため、正式リリース不可とする。

## 9. 次の作業

1. 視聴者側で30分連続の映像・音声、画像反映、音声ずれ、映像切れを独立確認する。
2. 配信中の OBS 再起動・接続断、ソース削除、保存失敗、ディスク枯渇、ロールバック失敗を
   承認付き統制環境で注入し、復旧結果を記録する。
3. 配信中の NicoFlow 終了と、ユーザー起動 OBS を残す終了連動を確認する。
4. Windows CI と Windows 実機で PID、ウィンドウ、日本語パス、DPI、終了連動を確認する。
5. OBS 28 / 29 を追加検証する。
6. Developer ID 署名、公証、更新、ロールバック手順を実施し、結果を本書へ追記する。
