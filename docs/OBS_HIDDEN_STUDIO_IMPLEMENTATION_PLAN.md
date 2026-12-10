# NicoFlow OBS Hidden Studio 実装計画

| 項目 | 内容 |
|---|---|
| 状態 | macOS / Windows 11・OBS 28/30/31/33 正常経路 Pass / Phase 6 Partial Pass（配信tray終了E2E・音声・Windows 10・OBS 29/32・DPI 200%・署名等Blocked） |
| 親文書 | [OBS Hidden Studio 設計・仕様書](OBS_HIDDEN_STUDIO.md) |
| 詳細設計 | [詳細設計](OBS_HIDDEN_STUDIO_DETAILED_DESIGN.md) |
| テスト計画 | [テスト・受け入れ計画](OBS_HIDDEN_STUDIO_TEST_PLAN.md) |
| 受け入れ記録 | [検証・受け入れ記録](OBS_HIDDEN_STUDIO_ACCEPTANCE.md) |
| 対象ブランチ | `main` |
| 最終更新 | 2026-12-11 |

## 1. 目的と前提

本書は OBS Hidden Studio MVP を、既存の NicoFlow を壊さずに段階導入するための
実装順、依存関係、成果物、終了条件を定義する。要件の正は
[設計・仕様書](OBS_HIDDEN_STUDIO.md)、実装判断の正は
[詳細設計](OBS_HIDDEN_STUDIO_DETAILED_DESIGN.md) とする。

前提:

- 既存のコメント取得、ブラウザソース、NG、リプレイ、診断を維持する。
- OBS は別プロセスであり、`libobs` を埋め込まない。
- ストリームキーは OBS に任せ、NicoFlow は取得・保存・表示しない。
- 実装は `codex/obs-hidden-live-image-swap` 上で行い、親文書とテスト計画を同時に更新する。
- 実装開始前に Phase 0 の実機スパイクを完了する。

## 2. 現状のベースライン

| 領域 | 現状 | 変更方針 |
|---|---|---|
| `src-tauri/src/output/obs.rs` | コメント用ブラウザソース、`EventSubscription::NONE` | Studio 用に拡張せず、接続・イベント層を分離 |
| `src-tauri/src/config.rs` | `CURRENT_VERSION=1`、`obs.auto_setup/sourceName` | v2、`studio` セクション、移行テストを追加 |
| `src-tauri/src/state.rs` | `Arc<ObsOutput>` を保持 | Studio の `Arc<StudioController>` を追加 |
| `src-tauri/src/app.rs` | OBS 自動設定を起動時に実行 | feature flag と初期化順を追加 |
| `src-tauri/src/commands.rs` | 既存 OBS コマンド | `studio_*` を追加し、旧コマンドを残す |
| `web/app.js` | 既存設定と OBS 連携 UI | 配信・画像パネルを追加。既存操作は維持 |
| テスト | Rust 単体テスト中心 | mock transport、fake WebSocket、UI 状態テストを追加 |

## 3. 全体スケジュール

1名の開発者を想定した目安:

| フェーズ | 目安 | 主な成果 |
|---|---:|---|
| Phase 0 | 3〜5 日 | OBS API・ウィンドウ・イベントの実機スパイク |
| Phase 1 | 3〜4 日 | v2 契約、型、設定移行、feature flag |
| Phase 2 | 6〜9 日 | OBS ライフサイクル、接続、配信操作 |
| Phase 3 | 6〜9 日 | 画像検証、ストア、履歴、サムネイル |
| Phase 4 | 8〜11 日 | スロット、transform、配信中の適用・復旧 |
| Phase 5 | 5〜7 日 | NicoFlow の配信・画像 UI |
| Phase 6 | 6〜9 日 | 障害注入、実機結合、受け入れ、パッケージ |
| 合計 | 6〜8 週間 | QA 2〜3 週間を後半に並行 |

見積もりは OBS のウィンドウ制御と WebSocket の実機差を吸収するバッファを含む。
OBS の全機能を再実装しない。Phase 4 と Phase 5 の一部は Phase 1 後に並行可能。

### 2026-12-11 時点の進捗

| Phase | 状態 | 根拠 |
|---|---|---|
| 1 | Pass | v2移行、未知版拒否、契約、reducer、無効時回帰、絶対パス非公開を確認 |
| 2 | Pass（正常経路） | macOS正常経路Pass。Windows 11 / OBS 33.0.3でToolhelp32検出、所有OBS自動起動、非表示、表示復旧、旧PID消失競合復旧、ユーザーOBS維持、実OBS再起動後の所有PID復元を確認 |
| 3 | Pass | 形式・容量・寸法・SHA-256・世代・履歴・JPEG/透過PNG/4Kを一時ストアで確認 |
| 4 | Pass（macOS / Windows正常経路） | 作成/登録、transform、読み戻し、設定保存失敗、rollback失敗、reconcileを自動検証。Windows実配信でも20回差し替え、失敗0、p95 599ms、配信再開始なしを確認 |
| 5 | Partial Pass | macOS正常経路Pass。Windows 11 / 150% DPIで長い日本語名、PNG/JPEG、D&D、履歴、エラー表示を確認。100/125/200% DPIとスクリーンリーダーはPhase 6 |
| 6 | Partial Pass / Blocked項目あり | Windows限定公開34分43秒、20回差し替え、実コメント、実OBS再起動、DPI実変更、UNCパス、OBS 28/30/31/33はPass。音声、DPI 200%、Windows 10、OBS 29/32、配信tray終了E2E、正式配布が未完了 |

## 4. Phase 0: OBS API・ウィンドウ実機スパイク

### 目的

設計が依存する OBS API と OS 固有動作を、実装前に小さな検証コードで確かめる。

### 作業

- [x] OBS 33.0.3 の実機で `image_source` の入力一覧、入力種別、設定取得を確認する。
- [x] `file` 設定の更新、読み戻し、設定変更イベントの挙動を確認する。
- [x] `contain` / `cover` / `stretch` に必要な transform とキャンバス寸法の関係を確認する。
- [x] 配信開始、停止、状態イベントを限定公開の統制環境で確認する。
- [x] OBS 終了イベントを確認する。
- [x] WebSocket 接続時に必要な `obws` の `events` feature とイベント購読を確認する。
- [x] macOS で OBS の起動、PID、起動引数、プロセス終了を確認する。
- [x] Windows でユーザー起動OBSのPID、ウィンドウ、前面化を確認する。
- [x] Windows でNicoFlow所有OBSの終了連動を確認する。
- [ ] 最小化、前面化、OBS 終了検出の公式APIまたは安全な代替を受け入れ試験する。
- [x] `--minimize-to-tray` の起動引数が受理されることを確認する。
- [ ] 更新ダイアログを含むモーダル表示中の `OBS を表示` 復旧を確認する。
- [x] macOS で `file` の絶対パス、相対パス、日本語パスを確認する。
- [x] Windows の空白入り・日本語ファイルパスを実画像で確認する。
- [x] Windows のUNCパスを実機確認する。
- [x] 既存のコメント用ブラウザソースを壊さない接続共有方法を確認する。

### 成果物

- [実機スパイク結果](spikes/OBS_HIDDEN_STUDIO_SPIKE.md)（実測結果、OS・OBSバージョン、未対応事項）
- 成功・失敗・再接続の最小ログ
- Phase 0 の Go/No-Go 判定

### 終了条件

- 画像の `file` 差し替えが配信を再開始しないことを実機で確認できる。
- OBS を隠す操作が、所有PID以外へ影響しない方針で実装可能と判断できる。
- 配信状態イベントと OBS 終了イベントを安定して受信できる。
- 未対応項目は、機能を落とすか警告表示する設計に反映済み。

Phase 0 が失敗した場合、画像差し替えだけを先に提供し、OBS の非表示は独立して延期する。

### Phase 0 実測サマリ

| 項目 | 結果 |
|---|---|
| 画像ソース作成・変更・読み戻し | Pass |
| `InputSettingsChanged` | Pass |
| contain / cover / stretch | Pass |
| OBS 終了 `ExitStarted` | Pass |
| 配信を開始しない画像差し替え | Pass（配信停止状態で 3 回） |
| 適用観測時間 | 11 / 17 / 34 ms |
| macOS の起動引数 | Partial |
| Windows | Not run |
| 更新ダイアログからの復旧 | Not accepted |

判定は **Go with conditions**。画像差し替えは実装可能だが、OBS 非表示を既定有効に
する前に、更新ダイアログを含む表示復旧、Windows所有OBS、OBS 29 / 32、
音声入り実配信を
受け入れ試験で完了する。詳細は
[実機スパイク結果](spikes/OBS_HIDDEN_STUDIO_SPIKE.md) を正とする。

## 5. Phase 1: 契約、型、設定移行

### 作業

- [x] `studio::{types,error}` を追加し、IPC の camelCase 契約を固める。
- [x] `CURRENT_VERSION` を 2 に更新する。
- [x] `StudioConfig`, `ImageSlotConfig`, `ImageAsset`, `StudioSnapshot` を追加する。
- [x] v1 から v2 への移行、未知バージョン拒否、バックアップを実装する。
- [x] overlay token をプロセス内だけに保持し、旧 v2 設定の `server.token` を除去する。
  プレビューは token 非含有 `/preview`、手動 OBS 設定は明示操作時の一時コピーへ分離する。
- [x] `studio.enabled` を feature flag とし、初期無効で既存起動を維持する。
- [x] `state.rs` に `Arc<StudioController>` を追加するが、無効時は no-op にする。
- [x] Tauri command のシグネチャとエラー envelope を固定する。
- [x] フロントに `studioState` の初期値とイベント reducer を追加する。
- [x] IPC 応答から管理画像の絶対パスを除外し、パス外参照を拒否する。
- [x] 実行中に `studio.enabled=false` へ変更した場合、WebSocket を閉じ、所有 OBS だけを
  前面へ戻し、配信を停止しないロールバック経路を追加する。
- [x] 無効化中の OBS イベントを無視し、再有効化後に接続できることを自動テストする。

### 成果物

- 設定 v2 の型と移行コード
- IPC 契約のドキュメント
- 既存設定を使った v1→v2→読み直しのテスト

### 終了条件

- 既存ユーザーの設定がデータ欠落なく v2 へ移行する。
- `studio.enabled=false` で既存の起動順序とコメント・OBS 自動設定経路が動く。
  ただし WebSocket パスワードを取得しない必須条件のため、認証あり OBS の自動接続は
  明示的に `NeedsAttention` へ変更し、認証無効または手動設定へ誘導する。
- IPC の未知フィールドを無視し、将来拡張で壊れない。

## 6. Phase 2: OBS ライフサイクル、接続、配信操作

### 作業

- [x] `ObsProcessManager` と標準インストール先の検出を実装する。
- [x] NicoFlow 起動 OBS を `Child` ハンドルで所有し、終了監視とPID再利用の誤認防止を実装する。
- [x] `studio.enabled=true` への変更時に `studio_prepare` を自動実行する。
- [x] Windowsは `--minimize-to-tray`、macOSは通常起動後に接続確認後非表示にし、
  両OSの `OBS を表示` で復旧できる共通契約を追加する。macOS / OBS 33.0.3 では
  手動ダイアログなしの再起動から自動非表示、表示復旧、表示維持まで Pass。
- [x] `studio.enabled=true` では Studio が初回準備、再接続、再有効化で `Ready` に
  遷移するたび、自動設定有効時に既存コメント用ブラウザソースURLを1回再同期する。
  連続する同一 `Ready` の重複、自動設定無効、Studio無効を Unit test で確認済み。
  無効時は従来の独立起動を維持する。
- [x] NicoFlow 更新の起動時確認とインストールを、Studio 配信 phase が `Starting`、
  `Live`、`Stopping`、`Unknown` の間は抑止する。4 phase の拒否と `Idle` / `Error`
  の許可を Unit test で確認した。
- [x] Studio 有効起動では OBS 準備と配信状態同期の完了後に NicoFlow 更新確認を開始し、
  初期 `Idle` による更新確認の先行を防ぐ。
- [x] Windows は Toolhelp32 で `obs64.exe` を直接列挙し、GUIアプリ内の
  `tasklist` 子プロセス待機を避ける。実機のOBS検出は Pass。
- [x] `window_control` の OS 別実装と fake 実装を追加する。
- [x] 接続失敗が長期化した場合、再接続を止めずに `NeedsAttention` へ移して
  `OBS を表示` を要求するフォールバックを追加する。通信失敗の継続から
  `NeedsAttention`、接続回復から `Ready` への統合テストは Pass。
- [x] OBS 更新・権限モーダルの疑いを読み取り専用で検知し、`NeedsAttention` と
  `OBS を表示` 導線へ反映する。fake 契約 test と macOS CoreGraphics probe の
  読み取り確認は Pass。重複 snapshot でも probe を多重実行しない契約 test を追加。
  キャンセル後も次回 probe が再開できる契約 test を追加。実ダイアログ中の表示復旧は
  Phase 6 として残す。起動中・接続中のモーダルも `NeedsAttention` へ遷移し、
  解消後に直前の起動 phase へ戻る契約 test を追加した。
- [x] `ObsImageTransport` の本番実装と `obws` 接続を追加する。
- [x] Studio と既存コメント用 OBS transport は OBS 設定ファイルを読まず、認証無効の
  `127.0.0.1:4455` だけへ接続する。認証要求時は `NeedsAttention` と `OBS を表示` へ
  落とし、WebSocket パスワードを取得・保存・表示しない契約 test を通す。
- [x] `connect`、イベント購読、単一タスクの再接続バックオフを実装する。
- [x] 接続試行ごとに `connection_epoch` を進め、transport の全イベントへ付与する。
  再接続前の旧接続イベントは Controller で破棄し、状態を巻き戻さない。
- [x] WebSocket 接続・状態読み込みより先にイベント購読を確立し、購読失敗も
  バックオフ再試行の対象にする。
- [x] 初回接続失敗でも再接続し、認証失敗の `NeedsAttention` を維持したまま
  回復後にイベント購読と `Ready` へ戻す。手動再試行は再接続世代で古いタスクを無効化する。
- [x] `stream_status/start/stop` と配信イベント reducer を実装する。
- [x] 配信開始・停止を Controller 全体で直列化し、並行要求は `BUSY` とする。
- [x] `studio_prepare`, `studio_show_obs`, `studio_start_stream`, `studio_stop_stream` を追加する。
- [x] OBS 側で開始・停止された場合の同期を実装する。
- [x] macOS / OBS 33.0.3 の限定公開配信で、NicoFlow から開始・停止し、UI と OBS
  テレメトリの状態一致、配信時間・drop 更新を確認する。
- [x] 無効化と再接続の競合を接続 Mutex で直列化し、古い切断が再有効化後の接続を
  閉じないようにする。

### 終了条件

- 所有OBSだけが準備完了後に最小化され、`OBS を表示` で戻せる。
- 非所有OBSは設定なしでは最小化されない。
- 配信開始・停止を NicoFlow から行え、OBS 側の変更も反映される。
- OBS 終了で NicoFlow がクラッシュせず、未接続状態へ遷移する。
- 既存コメント用 OBS 連携のテストがすべて通る。

## 7. Phase 3: 画像検証、ストア、履歴

### 作業

- [x] WebView の file input から bytes を受け、`tauri-plugin-dialog` を追加せず安全に取り込む。
- [x] `image` を PNG/JPEG 限定で追加し、デコード上限を設定する。
- [x] SHA-256、ファイルコピー、同一ディレクトリ rename を実装する。
- [x] `ImageStore::import` と `history`、保持件数 pruning を実装する。
- [x] サムネイル生成と失敗時の非致命化を実装する。
- [x] 履歴保存失敗時に新規画像とサムネイルを後始末し、サムネイル保存途中の
  一時ファイルも削除する回帰テストを追加する。
- [x] UIへフルパスを返さず、元ファイル名も安全化して保持する。
- [x] `studio_import_image` と `Importing` 状態を追加する。
- [x] 日本語名、透過PNG、JPEG、4K、破損画像を自動テストで生成して確認する。

### 終了条件

- 画像形式・容量・寸法をファイル内容から検証できる。
- 同じ内容の再取り込みで新規世代を作らない。
- 同じパスの内容変更では新しい世代を作る。
- 5世代保持、現在画像保護、削除失敗時の非致命動作をテストできる。

## 8. Phase 4: 管理画像ソースと配信中の差し替え

### 作業

- [x] 新規 `image_source` 作成と既存ソース明示登録を実装する。
- [x] ソース種別、シーンアイテム、transform の取得・設定を実装する。
- [x] 本番 transform 要求で既存の alignment、bounds type、bounds width/height を
  保持し、`OBS_BOUNDS_NONE` では bounds の幅・高さを送らない。
- [x] fit の contain/cover/stretch 計算と中央配置を実装する。
- [x] `apply-intent.json` と履歴・設定の原子的更新を実装し、from/to transform も復旧対象にする。
- [x] 適用前に現在 file と transform を読み取り、取得できない場合は OBS を変更せず
  中止する。新規ソース作成途中の失敗では入力とシーンアイテムを後始末する。
- [x] `manageTransform=false` のソースは transform を変更せず、fit 変更要求も拒否する。
- [x] `apply_image`, `restore_image`, `set_fit`, `bind_image_source` を追加する。
- [x] 適用読み戻し、保存失敗時のロールバック、`Uncertain` を実装する。
- [x] OBS 変更後のジャーナル保存失敗をロールバックし、最終 phase だけの保存失敗では適用済み状態を維持する。
- [x] 再接続時の reconciliation を実装する。
- [x] スロット Mutex、画像操作全体の直列化、`BUSY`/冪等性を実装する。
- [x] 通常設定と Studio 設定の保存を共有 Mutex で保護し、並行更新の消失を防ぐ。
- [x] 同じ OBS 入力名を複数スロットへ登録できないよう、設定検証と明示登録を拒否する。
- [x] 画像適用中でも配信停止が待たされない独立性を mock transport で確認する。

### 終了条件

- 配信中の画像差し替えで OBS の配信時間が継続する。
- 失敗時に旧画像が残り、UI が成功と誤表示しない。
- 設定保存失敗を注入すると OBS が旧パスへ戻る。
- ロールバック失敗と再起動後復旧が `Uncertain` を含めてテスト済み。
- 管理対象外ソースを変更しない契約テストが通る。

## 9. Phase 5: NicoFlow UI

### 作業

- [x] 既存メイン画面へ配信状態、OBS接続状態、画像スロットを追加する。
- [x] `StudioSnapshot` の reducer と revision の古いイベント破棄を実装する。
- [x] 配信開始・停止、OBS表示、画像選択、ドロップ、履歴復帰を接続する。
- [x] 取り込み中・適用中・適用済み・失敗・不確実・ローカル処理中（Busy）を表示する。
- [x] 失敗時は前画像サムネイルと再試行を残す。
- [x] キーボード操作とフォーカス可能なドロップ領域を確認する。スクリーンリーダー実機確認はPhase 6。
- [x] 既存のコメント、NG、スーパーチャット、診断の導線を維持する。
- [x] 画像なし、OBS未接続、配信未開始でも設定変更できる状態を確認する。

### 終了条件

- 初回利用者が OBS を直接操作せずに準備、開始、画像変更、終了まで進める。
- 状態取得失敗時も既存機能の操作が可能。
- モバイル幅ではなくデスクトップの最小ウィンドウ幅で、ボタンや状態が重ならない。
- UI の文言から機能追加の説明を読み取れる。

## 10. Phase 6: 耐障害性、実機結合、受け入れ

### 作業

- [x] mock transport で認証失敗、二重切断、再接続、ソース削除、設定保存失敗、ディスク書込み失敗、ロールバック失敗を注入する。
- [x] Controller 破棄時に `stop_stream` を呼ばず、active stream を維持する回帰テストを追加する。
- [x] 実行中無効化で接続だけを閉じ、所有 OBS の表示復旧と非所有 OBS 非操作を確認する。
- [x] 配信中の画像差し替え20回で `start_stream` / `stop_stream` を呼ばず、active stream が
  維持される mock contract test を追加する。実配信の L-ACCEPT-02 は代替しない。
- [x] fake WebSocket で OBS 28 handshake、OBS 27 拒否、突然の切断、Hello 無応答、認証失敗を注入する。
- [x] 実 OBS 再起動と実際の接続断から、単一の再接続処理と reconcile が動くことを受け入れる。
  限定公開中に終了確認モーダルを検出し、手動承認後に`reconnecting → ready`、
  `OBSを表示`、配信再開まで確認した。
- [x] `apply-intent` と OBS 実状態の reconciliation を自動テストする。
- [x] 自動準備、サムネイル、履歴削除の失敗ログに OS エラー文字列や管理パスを出さない。
- [x] 30分以上の限定公開 YouTube Live で20回以上の画像差し替えを行う。
  macOSは30分27秒、Windowsは34分43秒。Windowsは20回 / 失敗0、p95 599ms、
  31分監視62有効サンプル、非Live 0、drop 0、実コメント7件、OBS `onScreen=1`、
  視聴者タブの映像再生を確認した。音声は0 kbpsのためBlocked。
- [x] OBS 28.1.2 / 30.2.3 / 31.1.2 / 33.0.3 で接続、scene/input取得、管理画像の
  作成・適用・読み戻しをWindows実機で確認する。
- [ ] OBS 29 / 32 とWindows 10を含む残りのマトリクスを埋める。
- [x] ストリームキー、WebSocket パスワード、トークンのsentinel検査を
  macOS / WindowsのNicoFlow保存領域で行う。
- [ ] パッケージ、署名、更新、ロールバック手順を確認する。
- [x] 既存のRust、コメント、NG、リプレイ、診断の回帰自動テストを行う。
- [x] Studio 配信 phase 中の更新確認・インストール抑止と transform 復元を回帰へ
  追加し、feature flag 別の起動分岐をコードレビューした。Windows最終検証は
  Rust 184 tests（1 ignored）、check、clippy、Node 74 tests。
- [x] Tauri debug アプリのリンクを含む `cargo build` を通す。署名付きバンドルは未実施。
- [x] 署名なし macOS `.app` bundle を生成し、実行ファイルと Info.plist の内容を確認する。
  生成直後のリンカー署名は Info.plist を束縛せず `codesign --verify` が Fail。
- [x] 生成物へローカル ad-hoc 再署名を行い、Info.plist と `CodeResources` を束縛する。
  `codesign --verify --deep --strict` は Pass。最新 arm64 binary SHA-256 は
  `9602d47fff1373e480644b0696f9de80a7d5b79668fac905ef68ed892d6ddc81`、
  CDHash は `93c02d9feda11364640abd93a534c085b21102a8`。
  `spctl` は Fail のため Gatekeeper 配布可の証明にはならない。
  正式な Developer ID 署名・公証は未実施で Blocked のままとする。
- [x] token 修正前の Tauri標準DMGと ad-hoc 再署名済み App を含むローカルDMGを
  一度生成し、`hdiutil verify` と読み取り専用マウント後の strict codesign を確認する。
- [x] 最終ライブ検証後の現行 App から DMG を再生成し、`hdiutil verify` と
  読み取り専用マウント後の strict codesign を確認する。DMG は 7.2 MiB、SHA-256 は
  `9d9b4ef996c4342f87b3774e8ba15baf39827115e0b84e46e71050cdc1fa018e`。
- [x] GitHub Actions に Windows の Rust test / Clippy とフロント全テストを追加する。CI実行結果は未取得。
- [x] Markdown相対リンクと秘密情報sentinelを検査する `scripts/verify-docs.mjs` を追加し、CIへ組み込む。
- [x] overlay token の設定・バックアップ・プレビュー URL・DOM・アクセシビリティ露出を
  静的契約テストと Rust 設定移行テストで確認する。実機ログ sentinel は引き続き未実施。
- [x] Windows 11 x64向けTauri app / NSISをビルドし、実アプリを起動する。
- [x] Windows実機でOBS WebSocket、表示復旧、ブラウザソース、管理画像、
  PNG/JPEG、D&D、3 fit、履歴、元画像削除、App再起動復元、診断、
  IPv4/IPv6 loopback、Unicode絵文字を確認する。
- [x] Windowsの所有OBS自動起動・自動最小化・表示復旧・Child正常終了を確認する。
  配信中のtray終了E2Eは追加回帰として残す。
- [x] Windows限定公開実配信、20回差し替え、実コメント、視聴者タブ映像再生を確認する。
- [x] Windows実OBS再起動・接続断を確認する。
- [x] OS表示倍率100 / 125 / 150 / 175%を実変更し、横overflow 0を確認する。
- [ ] 音声入り配信、DPI 200%、OBS 29/32を確認する。
- [x] Windows実ウィンドウ720×540で横overflow 0、主要要素の重なりなしを確認する。

### 終了条件

- [テスト・受け入れ計画](OBS_HIDDEN_STUDIO_TEST_PLAN.md) の Must ケースが全件 Pass。
- 30分以上の配信で配信停止、映像切れ、継続的なドロップ増加がない。
- 失敗注入後に旧画像維持または `Uncertain` 表示となり、無言の不整合がない。
- リリース判定者が署名できる。

## 11. 変更ファイル計画

| 対象 | 追加・変更 |
|---|---|
| `src-tauri/Cargo.toml` | `tauri-plugin-dialog`, `image`, `sha2` 等。Phase 0 で最小化 |
| `src-tauri/src/config.rs` | v2 移行、Studio 設定、検証、設定保存 API |
| `src-tauri/src/state.rs` | `StudioController` と image store の共有 |
| `src-tauri/src/app.rs` | feature flag、起動時の reconcile、終了処理 |
| `src-tauri/src/commands.rs` | `studio_*` コマンド登録と入力検証 |
| `src-tauri/src/studio/*` | 詳細設計のモジュール一式 |
| `src-tauri/src/output/obs.rs` | 既存挙動を変えず、接続情報の共有口だけ追加 |
| `web/app.js` | Studio snapshot、command、イベント reducer、UI操作 |
| `web/*.css` | 配信・画像パネルの状態表示 |
| `src-tauri/tests/*` | config、store、transport、reconcile の統合テスト |
| `docs/*` | スパイク結果、仕様変更、受け入れ記録 |

## 12. 追加依存候補

| 依存 | 用途 | 導入条件 |
|---|---|---|
| `tauri-plugin-dialog` | OS 標準の画像選択 | Tauri 2 系との互換性確認後 |
| `image` | PNG/JPEG 検証、寸法、サムネイル | PNG/JPEG features を明示し、デコード上限を設定 |
| `sha2` | 内容ハッシュ | FIPS不要の通常用途。既存の暗号用途と分離 |
| `tempfile` | テスト・原子的書き込み補助 | 本番依存を増やさず開発時のみ検討 |
| OS 固有 window crate | macOS/Windows の最小化 | Phase 0 で標準APIまたは既存Tauri機能を優先 |

モーダル検知は OS 固有 crate を追加せず、macOS の CoreGraphics と Windows の
user32 API を読み取り専用で呼ぶ。ボタン操作やダイアログ入力は行わない。

依存追加時はライセンス、更新頻度、Rust最低バージョン、Windows/macOS ビルドを確認する。
ファイル名や画像内容を外部送信する依存を追加しない。

## 13. リスクと対策

| リスク | 影響 | 対策 |
|---|---|---|
| OBS の API 差異 | 画像適用不能 | Phase 0 で実機確認、transport で吸収、対応外は明示 |
| ウィンドウ制御が不安定 | OBS が隠れない | 最小化失敗を許容し、常に表示操作を提供 |
| 配信中の設定変更失敗 | 画像が古いまま | 読み戻し、旧画像復帰、`Uncertain` 表示 |
| デコード爆弾 | メモリ枯渇 | サイズ・寸法・デコードバッファ上限 |
| 設定保存と OBS の不整合 | 再起動後に誤表示 | intent journal と起動時 reconcile |
| 既存ブラウザソース破壊 | コメント消失 | 別 transport、管理対象限定、回帰テスト |
| stream key の漏えい | セキュリティ事故 | 取得・保存・表示の禁止、ログ sentinel テスト |
| YouTube 側の仕様変更 | 配信開始不可 | 既存設定を変更せず、OBS 状態を表示 |
| Windows のパス差異 | 適用失敗 | canonical path と OS 比較関数を共通化 |

## 14. リリースとロールバック

1. 内部ビルドで `studio.enabled=false` を既定にし、設定移行だけを検証する。
2. ベータ利用者に opt-in を提供し、画像操作の診断ログを収集する。
3. MVP 受け入れ後、`studio.enabled` の既定値をリリース判断で有効化する。
4. 問題時は設定を変更せず feature flag を無効化し、既存コメント機能を維持する。
5. v1 バイナリへ戻す場合の設定互換性をリリースノートに明記する。
6. 画像ストアと設定は削除しない。ロールバック後も次回再有効化時に再利用できる。

## 15. 完了チェック

- [x] 機能フラグ無効時の既存回帰テスト
- [x] 設定 v2 移行・バックアップ・未知バージョン拒否
- [x] OBS 実機起動/終了、配信開始/停止（macOS / OBS 33.0.3）
- [x] 実 OBS 再起動と実接続断からの再接続（正常経路）
- [x] 自動回帰で、NicoFlow の明示終了処理が所有 `Child` だけへ正常終了を要求し、
  非所有プロセスを維持し、`stop_stream` を呼ばないことを確認する
- [x] Windows実OBSの所有Child正常終了と、ユーザー起動OBS維持を確認する。
  配信中のtray終了E2Eは追加回帰として残す。
- [ ] 実ディスク枯渇と書込み途中の一時ファイル後始末を受け入れる
- [x] 画像の形式・容量・寸法・パス安全性
- [x] 同一内容の再利用と同一パス更新
- [x] transform の3モード
- [x] 適用成功、失敗、冪等、BUSY、ロールバック、Uncertain
- [x] OBS 再起動後の reconcile（mock）
- [x] fake WebSocket の OBS 28 handshake、切断、無応答、認証失敗
- [x] WindowsでOBS 28.1.2 / 30.2.3 / 31.1.2 / 33.0.3の実API互換性
- [x] 20回以上の実配信差し替え
- [x] 30分以上の限定公開配信（テレメトリ）
- [ ] 視聴者側の30分連続映像・音声目視
- [ ] 秘密情報のsentinel実機ログ検査
- [x] macOS / Windows の実機記録
- [ ] GitHub Actions の Windows verify job 実行
- [x] 設計書、実装計画、テスト計画、スパイク記録のリンク確認
