# NicoFlow OBS Hidden Studio テスト・受け入れ計画

| 項目 | 内容 |
|---|---|
| 状態 | macOS / Windows 11・OBS 28/30/31/33 正常経路 Pass / Windows所有OBS・実再起動・限定公開配信・DPI実変更 Pass / macOS最新unsigned回帰・30分配信・20回差し替え・実コメント・D&D Pass / Windows 10・OBS 29/32・署名等Blocked |
| 親文書 | [OBS Hidden Studio 設計・仕様書](OBS_HIDDEN_STUDIO.md) |
| 詳細設計 | [詳細設計](OBS_HIDDEN_STUDIO_DETAILED_DESIGN.md) |
| 実装計画 | [実装計画](OBS_HIDDEN_STUDIO_IMPLEMENTATION_PLAN.md) |
| 受け入れ記録 | [検証・受け入れ記録](OBS_HIDDEN_STUDIO_ACCEPTANCE.md) |
| 対象ブランチ | `main` |
| 最終更新 | 2026-12-11 |

## 1. 目的

本書は OBS Hidden Studio MVP の自動テスト、結合テスト、実配信受け入れを定義する。
要件 ID ごとに確認方法を持ち、成功しただけの経路ではなく、失敗時に配信と旧画像を
守れることを完了条件に含める。

「Must」は MVP リリースに必須、「Should」はリリース判断で延期可能、
「Manual」は実機または人手が必要な確認とする。

## 2. 品質目標

| 目標 | 判定 |
|---|---|
| 配信継続 | 画像差し替えで配信時間、音声、映像が途切れない |
| 旧画像保護 | OBS 更新・設定保存・復旧の失敗時に直前画像を維持する |
| 状態の正直さ | 成功、失敗、不確実を区別し、成功を捏造しない |
| 管理対象限定 | 明示登録した `image_source` 以外を変更しない |
| 秘匿 | ストリームキー、WebSocket パスワード、トークン、フルパスを漏えいしない |
| 復旧 | OBS 再起動、接続断、アプリ再起動後に整合性を再構築できる |
| 性能 | 取り込み完了後の OBS 適用要求 p95 ≤ 1.5 秒 |

## 3. テスト階層

| 階層 | 目的 | 実行 |
|---|---|---|
| Unit | 純粋関数、変換、状態遷移 | CI、毎PR |
| Contract | `ObsImageTransport` の期待動作 | CI、mock |
| Integration | ファイル、設定、fake WebSocket、復旧 | CI / 夜間 |
| UI | 状態表示、失敗時の操作、reducer | CI + 手動確認 |
| System | 実 OBS、macOS / Windows | リリース前 |
| Live acceptance | 限定公開 YouTube Live | リリース判定 |

既存のテストコマンドに加え、Rust は `cargo test --workspace`、フロントは
プロジェクトの既存テストコマンドを使う。新しいテストランナーを導入する場合は
既存 CI の実行時間と再現性を確認する。

## 4. 要件トレーサビリティ

### 4.1 OBS 検出・接続

| 要件 | テスト |
|---|---|
| OBS-001 | U-OBS-01, I-OBS-01 |
| OBS-002 | U-OBS-02, S-OBS-01 |
| OBS-003 | C-OBS-01, S-OBS-01 |
| OBS-004 | C-OBS-02, M-OBS-01 |
| OBS-005 | U-OBS-03, C-OBS-03 |
| OBS-006 | C-OBS-04, I-OBS-02 |
| OBS-007 | U-STATE-01, UI-STATE-01 |

### 4.2 OBS 非表示・ウィンドウ

| 要件 | テスト |
|---|---|
| HIDE-001 | U-WIN-01, S-HIDE-01 |
| HIDE-002 | U-WIN-02, S-HIDE-02 |
| HIDE-003 | UI-HIDE-01, S-HIDE-03 |
| HIDE-004 | U-WIN-03, S-HIDE-04 |
| HIDE-005 | U-WIN-04, I-WIN-01 |
| HIDE-006 | C-OBS-05, I-WIN-02 |

### 4.3 配信操作

| 要件 | テスト |
|---|---|
| LIVE-001 | C-LIVE-01, S-LIVE-01 |
| LIVE-002 | C-LIVE-02, S-LIVE-02 |
| LIVE-003 | U-STATE-02, UI-STATE-02 |
| LIVE-004 | U-LIVE-01, UI-LIVE-01 |
| LIVE-005 | SEC-LIVE-01, SEC-SCAN-01 |
| LIVE-006 | C-LIVE-03, I-LIVE-01 |
| LIVE-007 | U-APP-01, U-APP-02, S-LIVE-03 |

### 4.4 画像スロット

| 要件 | テスト |
|---|---|
| IMG-001 | U-SLOT-01, C-SLOT-01 |
| IMG-002 | U-SLOT-02, C-SLOT-02 |
| IMG-003 | U-SLOT-03, I-CONFIG-01 |
| IMG-004 | U-SLOT-04, C-SLOT-03 |
| IMG-005 | U-SLOT-05, UI-SLOT-01 |
| IMG-006 | U-SLOT-06, UI-SLOT-02 |

### 4.5 画像取り込み

| 要件 | テスト |
|---|---|
| FILE-001 | U-IMG-01, I-IMG-01 |
| FILE-002 | U-IMG-02, SEC-IMG-01 |
| FILE-003 | U-IMG-03, I-IMG-02 |
| FILE-004 | U-IMG-04, I-IMG-03 |
| FILE-005 | U-IMG-05, I-IMG-04 |
| FILE-006 | U-IMG-06, I-IMG-05 |
| FILE-007 | U-IMG-07, I-IMG-06 |
| FILE-008 | U-IMG-08, I-IMG-07 |
| FILE-009 | SEC-PATH-01, SEC-SCAN-01 |

### 4.6 配信中の画像適用

| 要件 | テスト |
|---|---|
| SWAP-001 | C-SWAP-01, L-ACCEPT-02 |
| SWAP-002 | U-STORE-01, I-STORE-01 |
| SWAP-003 | U-IMG-09, I-SWAP-01 |
| SWAP-004 | C-SWAP-02, I-STORE-02 |
| SWAP-005 | C-SWAP-03, I-SWAP-02 |
| SWAP-006 | C-SWAP-04, S-SWAP-01 |
| SWAP-007 | U-STORE-02, I-STORE-03 |
| SWAP-008 | U-SWAP-01, I-SWAP-03 |
| SWAP-009 | U-RECON-01, I-SWAP-04 |

## 5. 単体テスト

### 5.1 設定と状態

| ID | 内容 | 期待結果 |
|---|---|---|
| U-CONFIG-01 | v1 設定を v2 へ移行 | 既存値保持、studio 既定値追加、version=2 |
| U-CONFIG-02 | 未知 version | 上書きせずエラー、バックアップ |
| U-CONFIG-03 | `retainImageVersions` 境界 | 1..20 以下だけ受理 |
| U-CONFIG-04 | スロットID重複 | 読み込み拒否または修復を明示 |
| U-OBS-01 | 標準インストール先と実行中PIDの検出 | 見つかった候補と所有状態を区別する |
| U-OBS-02 | OBS未起動から起動要求 | 起動は1回だけで、失敗を返せる |
| U-OBS-03 | OBSバージョン比較 | 28以上だけ `Compatible` |
| U-OBS-04 | Windows Toolhelp32 | `obs64.exe` のPIDだけを直接列挙し、別プロセスと表示言語に依存しない |
| U-OBS-05 | 所有プロセスの終了監視 | spawnした `Child` で生存確認し、PID再利用を所有OBSと誤認しない |
| U-STATE-01 | OBS切断と配信停止の同時変更 | 2状態が独立して保持される |
| U-STATE-02 | 古い revision のイベント | UI 状態を巻き戻さない |
| U-LIVE-01 | 配信時間・bps・drop のパース | 表示値が整数・時刻として正しい |
| U-APP-01 | 所有プロセスの明示終了 | 保持している `Child` だけへ正常終了を要求して待機し、必要時だけ強制終了する。二重終了を安全に処理し、非所有プロセスを終了しない |
| U-APP-02 | Controller の終了連動 | 所有 OBS を終了し、`stop_stream` を呼ばない |
| U-APP-03 | Studio が `Ready` へ遷移 | 自動設定が有効ならコメント用ブラウザソースURLを1回再同期する。連続する同一 `Ready` では重複実行せず、再接続後の `Ready` では再実行する |
| U-DISABLE-01 | 実行中に `studio.enabled=false` | WebSocket を1回切断し、所有 OBS だけを前面化し、`stop_stream` を呼ばない |
| U-DISABLE-02 | 無効化中に OBS イベントを発行 | 状態と revision を変更せず、再接続も開始しない |
| U-DISABLE-03 | 無効化後に再有効化して接続 | 新しい接続を確立し、`Ready` へ戻れる |
| U-UPDATE-01 | Studio 配信 phase 中の更新 gate | `Starting` / `Live` / `Stopping` / `Unknown` は拒否し、`Idle` / `Error` は許可する |

### 5.2 パスと画像

| ID | 内容 | 期待結果 |
|---|---|---|
| U-IMG-01 | PNG/JPEG の正常入力 | 受理、形式と寸法を確定 |
| U-IMG-02 | 拡張子だけ PNG の JPEG | 内容判定で JPEG と認識 |
| U-IMG-03 | 20 MiB ちょうど/超過 | 境界内受理、超過拒否 |
| U-IMG-04 | 16px / 8192px / 範囲外 | 仕様どおり受理・拒否 |
| U-IMG-05 | 取り込み先の一時ファイル | 完了前に OBS へ渡せるパスが存在しない |
| U-IMG-06 | 元ファイルの移動・削除 | 取り込み成功後の履歴とサムネイルに影響なし |
| U-IMG-07 | 同一内容の再取り込み | 同一 AssetId を再利用 |
| U-IMG-08 | サムネイル生成失敗 | 画像適用は成功、警告を返す |
| U-IMG-09 | 同じ元パスで内容変更 | 新 SHA-256、新しい AssetId |
| U-STORE-01 | 一時ファイル + rename | 最終ファイルだけが完全な内容になる |
| U-STORE-02 | 6件目追加 | 現在・適用中・ジャーナル参照以外の最古を削除 |

### 5.3 fit と適用状態

| ID | 内容 | 期待結果 |
|---|---|---|
| U-FIT-01 | 横長画像 contain | 左右に余白、縦横比維持 |
| U-FIT-02 | 横長画像 cover | 上下がクロップ可能なスケール |
| U-FIT-03 | stretch | x/y 独立スケール |
| U-SWAP-01 | 同一スロットの同時 apply | 1件だけ実行、他は BUSY |
| U-SWAP-03 | 異なるスロットの画像操作 | 共有ジャーナル保護のため全体で直列化し、他は BUSY |
| U-SWAP-02 | 同じアセットの再適用 | OBS 変更なし、AlreadyApplied |
| U-SWAP-04 | 現在 file / transform の読み取り失敗 | OBS を変更せず中止し、新規作成途中の管理ソースは後始末する |
| U-RECON-01 | ジャーナルと OBS の組み合わせ | 復旧表どおりの状態 |

### 5.4 ウィンドウとソース

| ID | 内容 | 期待結果 |
|---|---|---|
| U-WIN-01 | 所有PIDの OBS | 最小化対象 |
| U-WIN-02 | 非所有PIDの OBS | 自動最小化しない |
| U-WIN-03 | 権限・接続確認が必要 | `NeedsAttention` と `OBS を表示` を提示し、自動操作しない |
| U-WIN-04 | minimize 失敗 | 配信操作は継続、警告表示 |
| U-WIN-05 | OBS モーダルを疑う可視ウィンドウ | `NeedsAttention`、配信は継続、`OBS を表示` は利用可能 |
| U-WIN-06 | モーダル疑いが解消 | WebSocket 状態取得成功後に `Ready` へ戻る |
| U-WIN-07 | 起動中・接続中にモーダルを疑う | `NeedsAttention` とし、解消後に直前の起動 phase へ戻る |
| U-SLOT-01 | 新規管理ソース作成 | `image_source` の管理対象を作る |
| U-SLOT-02 | 既存 image_source 登録 | 明示同意後のみ登録 |
| U-SLOT-03 | fit 変更 | 設定・transform へ保存 |
| U-SLOT-04 | 対象ソース消失 | 類似名へ切り替えない |
| U-SLOT-05 | スロット未設定 | 配信開始を妨げない |
| U-SLOT-06 | 再作成確認 | 未確認では OBS を変更しない |
| U-SLOT-07 | `boundsType=none` の transform 生成 | bounds の幅・高さを送らず `RequestFieldOutOfRange` を起こさない |
| U-SLOT-08 | 同じ OBS 入力名を別スロットへ登録 | `INVALID_INPUT` とし、2つ目のスロットを追加しない |
| U-SLOT-09 | 既存 transform を持つソースへ適用 | alignment、bounds type、bounds width/height を保持して更新する |
| U-SLOT-10 | `manageTransform=false` の既存ソース | 画像だけを変更し、transform と fit 変更要求を変更しない |

## 6. Contract テスト

`ObsImageTransport` の mock で、Controller が OBS に要求する操作と読み戻しを検証する。

| ID | シナリオ | 期待結果 |
|---|---|---|
| C-OBS-01 | 接続、バージョン、scene 取得 | 成功時 `Ready` |
| C-OBS-02 | WebSocket 認証失敗 | `NeedsAttention`、秘密値を含まない |
| C-OBS-03 | OBS 28 未満 | `Incompatible` |
| C-OBS-04 | 切断→再接続 | epoch 更新、古いイベント破棄 |
| C-OBS-05 | OBS 終了 | 接続・配信を別々に停止表示 |
| C-OBS-06 | 初回接続の認証失敗 | `NeedsAttention` を維持したまま再試行し、回復後にイベント購読と `Ready` へ戻る |
| C-OBS-07 | 初回接続のバージョン非対応 | `Incompatible` とし、自動再試行しない |
| C-OBS-08 | 初回イベント購読の失敗 | 接続・状態読み込みを続行せず、バックオフ後に購読・接続・`Ready` を確立する |
| C-OBS-09 | 配信中に OBS モーダルを疑う状態を注入 | `NeedsAttention` と `Live` を併存し、start / stop を呼ばず、解消後に `Ready` へ戻る |
| C-OBS-10 | モーダルを検知できない環境で接続失敗が継続 | 規定回数で `NeedsAttention` へ移り、再接続は継続して解消後に `Ready` へ戻る |
| C-DISABLE-01 | 有効化中の設定を無効へ変更 | 接続を閉じ、所有 PID のみ表示復旧、配信 API は呼ばない |
| C-LIVE-01 | Idle→Live | `start_stream` 1回、Live イベントで確定 |
| C-LIVE-02 | Live→Idle | `stop_stream` 1回、Idle イベントで確定 |
| C-LIVE-03 | OBS 側で開始・停止 | NicoFlow がイベントへ追従 |
| C-LIVE-04 | 配信開始・停止の並行要求 | 先着だけを実行し、後続は `BUSY` で OBS API を重複呼び出ししない |
| C-SLOT-01 | 新規 image source 作成 | 入力作成とシーンアイテム追加 |
| C-SLOT-02 | 非 image source 登録 | `SOURCE_KIND_MISMATCH` |
| C-SLOT-03 | source 改名・削除 | 別 source を選ばない |
| C-SWAP-01 | target file 設定 | `file` 更新だけ、stream API を呼ばない |
| C-SWAP-02 | file 読み戻し一致 | 成功時だけ current 更新 |
| C-SWAP-03 | file 設定失敗 | 旧 file を維持、失敗イベント |
| C-SWAP-04 | 履歴 asset 適用 | 同じ不変ファイルを再設定 |
| C-SWAP-05 | 相対パスを渡す呼び出し | canonicalize 済み絶対パスだけを transport へ渡す |

Contract テストは OBS の実 API バージョン差を吸収するため、成功だけでなく
timeout、応答欠落、型不一致、空文字列、Windows 大文字小文字を入力する。

## 7. Integration テスト

### 7.1 fake WebSocket

既存の `axum` の WebSocket 機能を利用し、obs-websocket の必要メッセージだけを
話す制御可能な fake server を用意する。Hello/Identify、Request/Response、
Event の順序をテストから指定できるようにする。

| ID | シナリオ | 期待結果 |
|---|---|---|
| I-OBS-01 | 標準ポート、認証無効 | 接続できる |
| I-OBS-06 | 標準ポート、認証あり | パスワードを読まず接続失敗し、`NeedsAttention` と `OBS を表示` を返す |
| I-OBS-02 | 接続後に socket を閉じる | バックオフ再接続、制限時間内 |
| I-CONFIG-01 | 設定保存→再起動 | スロットと currentAsset が一致 |
| I-IMG-01 | 全 fixture の取り込み | 形式・寸法・ハッシュが仕様どおり |
| I-IMG-02 | 20 MiB 超 | コピーせず拒否 |
| I-IMG-03 | 8193px / 15px | コピーせず拒否 |
| I-IMG-04 | disk write failure 注入 | `IMAGE_STORE_WRITE_FAILED` |
| I-IMG-05 | 元画像削除 | 管理アセットと履歴は残る |
| I-IMG-06 | 同一画像2回 | 1アセット、reused=true |
| I-IMG-07 | thumbnail 保存失敗 | 適用可能、warning のみ |
| I-STORE-01 | rename 前にプロセス強制終了を模擬 | 半端な最終ファイルがない |
| I-STORE-02 | 設定保存失敗 | current は旧アセット、OBS は旧 file |
| I-STORE-03 | 履歴削除失敗 | current と適用中を消さない |
| I-SWAP-01 | 同一パス内容変更→適用 | 新 asset が OBS に表示 |
| I-SWAP-02 | OBS set file 失敗 | 旧画像維持、UI は Failed |
| I-SWAP-03 | 20 回連続適用 | 重複順序・競合なし、最後の要求だけ成功 |
| I-SWAP-04 | 再起動時に intent 残存 | 復旧表どおり reconcile |
| I-LIVE-01 | OBS 側の開始・停止イベント | 状態と時間が同期 |
| I-WIN-01 | 最小化 API 失敗 | `HIDE-005` の警告経路 |
| I-WIN-02 | OBS 終了と再接続 | 二重イベントでも冪等 |
| I-WIN-03 | macOS / Windows のバックグラウンド起動 | Windowsは `--minimize-to-tray`、macOSは通常起動後に接続後`NSRunningApplication.hide`し、両OSで `OBS を表示` から復旧できる |
| I-WIN-04 | Studio 有効化 | 設定保存後に `studio_prepare` が自動実行され、起動と接続が始まる |

2026-12-08 時点の fake WebSocket 実装結果:

| ID | 結果 | 確認内容 |
|---|---|---|
| I-PROTO-01 | Pass | OBS 28.0.0 の Hello/Identify/GetVersion handshake を受諾 |
| I-PROTO-02 | Pass | OBS 27.2.4 を handshake 後に `ObsVersionUnsupported` として拒否 |
| I-PROTO-03 | Pass | 認証要求をパスワードなしで安全な `ObsAuthFailed` に分類し、認証情報を扱わない |
| I-PROTO-04 | Pass | Hello 無応答を制限時間内に `Disconnected` として扱う |
| I-PROTO-05 | Pass | socket の突然の close で `ObsEvent::Disconnected` を発火 |

これらは `obws` の実 WebSocket client と制御可能な fake server による
プロトコル結合テストである。実 OBS プロセスの再起動、実ネットワーク断、
OBS 28.1.2 / 30.2.3 / 31.1.2 / 33.0.3 の実機互換性はWindowsでPassした。
OBS 29 / 32は未導入のためSystemテストで追加確認する。

`I-SWAP-03` の mock contract 版では、stream を `Live` にしたまま異なる画像を20回
取り込み・適用し、各回で active stream と `Live` 表示が維持され、
`start_stream` / `stop_stream` が0回であることを確認した。これは配信 API の独立性を
検証するが、YouTube の視聴者側映像、ドロップ、30分継続の実配信受け入れではない。

`P-UI-01` の mock contract 版では、`file` 差し替えに500 msの遅延を注入している間でも
配信停止が200 ms以内に完了し、画像適用もその後正常終了することを確認した。

### 7.2 障害注入一覧

- OBS 再起動
- WebSocket の突然の切断、無応答、認証失敗
- 対象 source の削除、改名、別種別への変更
- `file` 設定成功後の応答喪失
- 設定保存失敗、履歴保存失敗、ディスク容量不足
- ロールバック失敗
- OBS プロセスの強制終了
- NicoFlow の強制終了と再起動
- 実行中の `studio.enabled=false` と直後の再有効化
- 日本語パス、空白入りパス、シンボリックリンク
- 一時ディレクトリと管理ディレクトリの異なるファイルシステム

## 8. UI / reducer テスト

| ID | シナリオ | 期待結果 |
|---|---|---|
| UI-STATE-01 | OBS切断中に配信状態更新 | 2行が独立して表示 |
| UI-STATE-02 | Live/Starting/Stopping | ボタンの無効条件が一致 |
| UI-LIVE-01 | 時間・bps・drop 更新 | レイアウトが跳ねない |
| UI-HIDE-01 | OBS 非表示後 | `OBS を表示` が常に残る |
| UI-SLOT-01 | スロット未設定 | コメント操作を妨げない |
| UI-SLOT-02 | 再作成確認 | キャンセルで変更なし |
| UI-IMG-01 | Importing→Applying→Applied | 状態が順に進む |
| UI-IMG-02 | Failed | 旧サムネイル、再試行、OBS表示が残る |
| UI-IMG-03 | drag 2ファイル | 1件だけ処理し、追加分を無視 |
| UI-IMG-04 | revision 逆順到着 | 最新 revision を維持 |

UI は最小ウィンドウ幅、150% スケーリング、長い日本語名、エラー2行表示で確認する。
画像・OBS・配信の表示が重ならないことをスクリーンショットで記録する。

## 9. セキュリティテスト

| ID | 内容 | 判定 |
|---|---|---|
| SEC-LIVE-01 | ダミー stream key を OBS が保持 | NicoFlow の UI/設定/ログに出ない |
| SEC-AUTH-01 | OBS 設定に password を置く | NicoFlow が設定ファイルを読まず、取得・保存・表示・ログ出力しない |
| SEC-PATH-01 | 元ファイル名と絶対パス | 通常ログに出ない |
| SEC-TOKEN-01 | overlay token | 設定、バックアップ、ログ、診断、IPC snapshot に出ない |
| SEC-TOKEN-02 | プレビュー iframe と WebSocket | URL、DOM、アクセシビリティツリーに token を出さず、同一オリジンの `/preview` だけを許可する |
| SEC-TOKEN-03 | 旧 v2 設定の `server.token` | 読み込み時に除去し、sanitize 済みバックアップだけを残す |
| SEC-SCAN-01 | 一連の操作後、ログ・設定・診断を sentinel 検索 | 1件も検出しない |
| SEC-IMG-01 | 偽装 PNG/JPEG、破損、巨大寸法 | デコード前に拒否、panicしない |
| SEC-PATH-02 | `../`, `\`, NUL、日本語、Unicode正規化 | 管理外へ書かない |

秘匿値テストには一意な sentinel を使い、成功時だけでなく失敗・タイムアウト・
再接続・診断出力でも検索する。

## 10. 性能・信頼性テスト

| ID | 条件 | 期待結果 |
|---|---|---|
| P-APPLY-01 | 5 MiB PNG、取り込み後 apply | p95 ≤ 1.5 秒。UI は操作可能 |
| P-SWAP-01 | 20 回連続差し替え | 全操作が順序どおり、配信再開なし |
| P-DROP-01 | 30分配信中の差し替え | 継続的なドロップ増加なし |
| P-RECONNECT-01 | socket 切断 | 5秒以内に接続試行 |
| P-MEMORY-01 | 8192×8192 相当、連続取込 | メモリ上限を超えず、失敗時も継続 |
| P-UI-01 | 適用中に配信停止 | 画像処理が他操作を固めない |
| P-IDLE-01 | 30分待機 | 無制限の再帰イベントやCPU上昇なし |

性能値は同一マシン、同一 OBS 設定、同一 YouTube ingest で比較する。
ネットワーク要因と OBS エンコード負荷を分けて記録する。

## 11. 実機・互換性マトリクス

### 11.1 System テスト定義

| ID | 内容 | 期待結果 |
|---|---|---|
| S-OBS-01 | 実OBSをNicoFlowから起動して接続 | バージョン、現在シーン、キャンバス寸法を取得 |
| S-HIDE-01 | NicoFlow起動OBSが準備完了 | 所有PIDのOBSだけ最小化される |
| S-HIDE-02 | ユーザー起動OBSへ接続 | 明示許可なしでは最小化されない |
| S-HIDE-03 | 最小化後に `OBS を表示` | OBSが前面へ戻る |
| S-HIDE-04 | OBS権限ダイアログが必要 | `NeedsAttention` を表示し、`OBS を表示` で前面へ戻せる |
| S-HIDE-05 | OBS更新ダイアログがトレイ状態で表示 | `NeedsAttention` を表示し、`OBS を表示` で復旧できる |
| S-HIDE-06 | WindowsでNicoFlow起動OBSを非表示 | 所有PIDだけが最小化され、常に前面化できる |
| S-APP-01 | NicoFlowをtrayへ隠した後にDockまたは `open` から再表示 | 既存ウィンドウが前面へ戻り、二重プロセスを作らない |
| S-LIVE-01 | 実OBSで配信開始 | OBSとNicoFlowがLiveへ遷移 |
| S-LIVE-02 | 実OBSで配信停止 | 配信時間が停止し、Idleへ遷移 |
| S-LIVE-03 | 配信中にNicoFlowを正常終了 | NicoFlow 所有 OBS と配信が終了し、ユーザー起動 OBS は維持される |
| S-SWAP-01 | 履歴から直前画像へ復帰 | 配信を止めずに旧世代を再適用 |
| M-OBS-01 | WebSocket無効の実OBS | 自動接続せず、設定手順と `OBS を表示` を提示 |
| S-DIST-01 | デスクトップショートカットから同梱Windows EXEを起動 | `tasklist.exe`、PowerShell、CMD、Windows Terminalを子プロセスとして起動せず、WebView2と所有OBSだけが起動する |

System テストは実 OBS と実 OS を使う。結果には OS、OBS、NicoFlow のバージョン、
実行時刻、スクリーンショット、ログ検査結果を添付する。

各セルで OBS 起動、接続、開始、停止、画像1回、画像履歴復帰、OBS表示を確認する。

| OS | OBS 28 | OBS 29 | OBS 30+ | 状態 |
|---|---|---|---|---|
| macOS 12+ | Must | Must | Must | OBS 33.0.3で正常経路Pass（macOS 27.0.1）。WindowsではOBS 28.1.2 / 30.2.3 / 31.1.2 / 33.0.3もPass。macOSの版別マトリクスは未実施 |
| Windows 10 1809+ | Must | Must | Must | Windows 11 23H2 / OBS 28.1.2・30.2.3・31.1.2・33.0.3、限定公開配信、所有OBS、実再起動、DPI 100/125/150/175%はPass。Windows 10、OBS 29/32、DPI 200%はBlocked |

Windows 実機では Toolhelp32 の直接プロセス列挙へ変更し、GUIアプリ内の `tasklist`
待機を排除した。`cargo check --all-targets`、Clippy `-D warnings`、Rust 184 tests、
Node 74 tests は Windows 11 x64 で Pass した。GitHub Actions Build #10
（run 48683780383、HEAD `5e49bd8`）もmacOS/Windows検証とunsigned installer buildを含めてPassした。

追加確認:

- 透過 PNG、JPEG、4K、日本語ファイル名
- OBS 標準起動と NicoFlow 起動
- `--minimize-to-tray`、更新確認ダイアログ、表示復旧
- 既存のコメント用 `NicoFlow` ブラウザソース
- 配信中の OBS 最小化、表示、終了、再起動
- 複数モニタ、DPI 150%、Windows の日本語ユーザー名

## 12. 実配信受け入れ

### L-ACCEPT-01: 30分配信

1. 限定公開の YouTube Live を OBS で開始する。
2. NicoFlow から配信状態、時間、bps、drop が取得できることを確認する。
3. コメント、NG、スーパーチャット、リプレイが従来どおり動くことを確認する。
4. 30分間、OBS を直接前面に出さずに視聴者側の安定性を確認する。
5. 配信終了後、OBS と NicoFlow の状態が一致することを確認する。

合格:

- 配信が途中で再開始されない。
- 音声ずれ、映像切れ、継続的ドロップ増加がない。
- NicoFlow 終了連動は `L-ACCEPT-04` で別途確認し、配信継続テスト中には実行しない。

### L-ACCEPT-02: 20回差し替え

1. 配信中に異なる画像を20回、ファイル選択とドラッグ＆ドロップを混ぜて適用する。
2. 各回で NicoFlow の `Applied` と視聴者側の表示を確認する。
3. 5回ごとに履歴から1つ前の画像へ戻す。
4. 同時に長文コメントを流し、コメントレイアウトの速度・密度が維持されることを確認する。

合格:

- 20回すべてで配信停止なし。
- 適用要求 p95 が 1.5 秒以内。
- 連打・二重送信で画像順序が壊れない。
- 失敗注入を行った場合、旧画像が残り、UI が成功と表示しない。

2026-12-09 実測:

- 限定公開配信を再開始せず、異なる画像を20回差し替えた。
- 各回で UI は `配信中 / drop 0` を維持し、OBS 診断でも
  `streamActive=true`、`reconnecting=false`、最終的に `skippedFrames=0`、
  `congestion=0`、管理画像ファイル一致を確認した。
- 配信開始から30分27秒まで継続し、最終診断は `duration=1827.566s`、
  `totalFrames=54827`。停止後の診断は `streamActive=false` だった。
- 視聴者側の画像反映、映像・音声、音声ずれの独立目視と apply p95 は未記録であり、
  L-ACCEPT-02 全体は Partial Pass とする。

2026-12-11 Windows実測:

- 対象動画は`https://www.youtube.com/live/66xDBlasKH8`。公開状態をUnlistedへ変更し、
  `2026-12-10T18:59:52.442Z`に開始、最終停止時34分43秒だった。
- 配信中の異なる画像適用は20回、失敗0、p95 599ms。全回で配信再開始なし。
- 31分監視は生63行 / 有効62サンプル。`2026-12-11T04:02:00.431+09:00`〜
  `04:32:43.246+09:00`、最終elapsed 1,968.683秒。非Live 0、OBS未Ready 0、
  最大drop 0、bps 10,026〜10,098、コメントOBS client 2、`onScreen`最大1。
- 実コメント7件をYouTubeとNicoFlowで確認し、OBS browser client `onScreen=1`と
  OBS上のコメント表示を確認した。
- 別タブで`LIVE / Unlisted`と映像再生を確認した。20画像の個別フレーム比較は未実施。
- 停止後NicoFlow/OBSは`stream.idle / ready`。YouTubeの約1分の終了猶予後、
  End Stream操作で`Offline / Stream Finished`へ遷移した。
- OBS音声ビットレートは0 kbpsで、YouTube Studioに128 kbps推奨警告が表示された。
  音声品質・音声ずれは未検証のままBlockedとする。

### L-ACCEPT-03: 失敗時

1. 配信中に適用先 source を OBS 側で削除または改名する。
2. NicoFlow が別 source へ切り替えず、警告を表示することを確認する。
3. 設定保存先の書き込みを失敗させ、OBS の画像が旧世代へ戻ることを確認する。
4. ロールバックも失敗させ、`Uncertain` と復旧導線が出ることを確認する。

### L-ACCEPT-04: NicoFlow 終了連動

1. NicoFlow から OBS を起動し、限定公開配信を開始する。
2. NicoFlow の tray から「終了」を選び、NicoFlow 所有 OBS と配信が終了することを確認する。
3. ユーザーが単独で OBS を起動した状態で NicoFlow を起動し、同じく正常終了する。
4. ユーザー起動 OBS とその配信が終了していないことを確認する。

合格:

- 所有 OBS は NicoFlow の正常終了に連動して終了する。
- NicoFlow は OBS の `stop_stream` API を終了処理に使わない。
- ユーザー起動 OBS は終了せず、配信も継続する。
- クラッシュ・強制終了は本受け入れの対象外であり、Pass と読み替えない。

## 13. 人手受け入れスクリプト

実施者は各項目を `Pass / Fail / Blocked` で記録する。

1. 作業ブランチのビルドを起動し、既存のコメント設定が残っていることを確認する。
2. `配信を準備` を押し、OBS の起動、接続、現在シーン取得を確認する。
3. OBS を表示し、既存の音声・映像設定が変更されていないことを確認する。
4. NicoFlow の `OBS を表示` で OBS が前面に出て、再度最小化できることを確認する。
   NicoFlow 自体を閉じてtrayへ隠した後、Dockまたは `open` から既存ウィンドウを
   前面へ戻せることも確認する。
5. OBS の更新確認その他のモーダルが表示された場合も、`OBS を表示` で復旧でき、
   自動操作せず `NeedsAttention` が残ることを確認する。
6. 画像スロットを作成し、PNG を選択して `Applied` になることを確認する。
7. JPEG、透過 PNG、4K、日本語名を順に適用し、視聴者側画像を確認する。
8. contain / cover / stretch を切り替え、中央配置と比率を確認する。
9. 配信を開始し、時間と bps が表示されることを確認する。
10. 配信中の画像変更を20回行い、配信時間が途切れないことを確認する。
11. 履歴から復帰し、画像とサムネイルが一致することを確認する。
12. OBS を NicoFlow 外で終了し、クラッシュせず再接続またはエラーになることを確認する。
13. OBS を再起動し、NicoFlow がソースと画像を再検出し、勝手に別ソースを変更しないことを確認する。
14. 診断ログを保存し、stream key、WebSocket password、overlay token、フルパスが無いことを検索する。
15. NicoFlow が起動した OBS で配信し、NicoFlow の正常終了により所有 OBS と配信が
    終了することを確認する。ユーザー起動 OBS では NicoFlow 終了後も OBS が残ることを確認する。
16. テスト結果、OS、OBS バージョン、画像 fixture、スクリーンショット、時刻を記録する。

## 14. テストデータ

`fixtures/studio/images/` に少なくとも次を置く。

| 名前 | 内容 | 期待 |
|---|---|---|
| `transparent.png` | 透過 PNG | 受理、透過維持 |
| `photo.jpg` | 通常 JPEG | 受理 |
| `japanese-name-日本語.png` | 日本語名 | 受理、パス化しない |
| `four-k.png` | 4K | 受理、UI 非ブロック |
| `minimum-16.png` | 16px | 受理 |
| `maximum-8192.png` | 8192px | 上限判定 |
| `oversize-20mib.bin` | 20 MiB 超 | 拒否 |
| `truncated.png` | 切り詰め PNG | 拒否 |
| `renamed.jpg.png` | JPEG を PNG 拡張子 | 内容判定 |
| `bomb.png` | 過大な展開寸法 | デコード前に拒否 |
| `same-a.png` / `same-b.png` | 同一バイト | 再利用 |

大きな fixture はリポジトリへ直接置かず、生成スクリプトとハッシュを保存する。
画像の外部送信は行わない。

## 15. 不具合の重大度

| 重大度 | 例 | リリース |
|---|---|---|
| S1 | 配信停止、秘密情報漏えい、管理外ソース変更 | 即時ブロック |
| S2 | 旧画像が残らない、復旧不能、誤った成功表示 | ブロック |
| S3 | OBS 非表示だけ失敗、サムネイル失敗、一部警告 | 条件付き |
| S4 | 文言、余白、軽微な表示 | 修正後リリース可 |

## 16. 受け入れ判定

次をすべて満たしたら MVP 完了とする。

- [x] Must の Unit / Contract / Integration が Pass。
- [ ] macOS と Windows の必須マトリクスが Pass。
- [x] L-ACCEPT-01 の30分連続テレメトリが Pass。
- [ ] L-ACCEPT-01 の視聴者側映像・音声を独立確認する。Windows映像はPass、音声は0 kbpsでBlocked。
- [x] L-ACCEPT-02 の配信を再開始しない20回差し替えが Pass。
- [x] L-ACCEPT-02 のp95を記録する（Windows 20回、599ms）。20画像の視聴者側個別比較はBlocked。
- [ ] L-ACCEPT-03 が Pass。
- [ ] L-ACCEPT-04 が Pass。
- [x] P-APPLY-01 の p95 ≤ 1.5 秒（Windows実配信 599 ms）。
- [x] SEC-SCAN-01 で秘匿 sentinel が 0 件。
- [ ] OBS 再起動、socket 切断、設定保存失敗、ロールバック失敗の記録がある。
- [ ] OBS 更新ダイアログ表示中の `OBS を表示` 復旧が Pass。
- [x] 既存コメント、NG、スーパーチャット、リプレイ、診断の自動回帰が Pass。実ライブコメントもPass。
- [ ] リリース判定者、実装者、QA が結果を確認。

2026-12-11時点では自動回帰、macOS / Windows正常経路、Windows限定公開34分43秒、
実差し替え20回、p95 599ms、視聴者タブ映像再生、実ライブコメントがPassした。
Windows所有OBSの自動起動・非表示・表示復旧・Child終了、実OBS再起動、
UNC・日本語・空白パス、OS DPI 100/125/150/175%もPassした。
配信中のtray終了E2E、音声、DPI 200%、OBS 29/32、Windows 10、異常系、署名が
未完了のため、MVP完了とは判定しない。詳細は
[検証・受け入れ記録](OBS_HIDDEN_STUDIO_ACCEPTANCE.md) を正とする。

## 17. 結果記録テンプレート

```text
日時:
ブランチ/コミット:
OS:
OBS:
YouTube Live:
テストID:
結果: Pass / Fail / Blocked
期待:
実際:
ログ:
スクリーンショット:
秘密情報検査: Pass / Fail
備考:
```

## 18. 2026-12-09 実行結果

| 検証 | 結果 |
|---|---|
| Rust 品質チェック | `cargo test --all-targets`: 191 passed。`cargo fmt --all --check` / `cargo check --all-targets` / clippy `-D warnings` も Pass。正式署名済み配布物は未実施 |
| Node tests | Pass: 66 passed（履歴フォーカス回帰と token 非露出の静的契約テストを含む） |
| JavaScript syntax | Pass |
| UI static fallback | Pass: 701〜720 px、長い日本語名、150% DPI、キーボード、適用・履歴。Busy追加後も 623 px で横スクロールなし |
| token 非露出 UI | Pass: 623 px 相当で手動 URL 入力欄なし、`OBS 用 URL をコピー` のみ、プレビュー iframe は token 非含有 URL、横スクロールなし。アクセシビリティツリーにも token なし |
| Markdown links / secret sentinels | Pass: `node scripts/verify-docs.mjs`、21ファイル、0件 |
| 実機ログ・設定 sentinels | Pass: `$HOME/Library/Application Support/NicoFlow`、0件 |
| OBS 33.0.3 Phase 0 | Partial: 画像 file 変更、終了イベント、transform は Pass |
| macOS 実装結合 | Pass（正常経路）: 最新バイナリで OBS 自動起動、自動接続、15秒以内の自動非表示、`OBS を表示`、配信開始・停止、実画像20回差し替え、正常終了時の所有 OBS 連動終了を確認 |
| macOS `.app` bundle | Partial Pass: 最新コードのローカル ad-hoc 再署名済み App は 22.43 MiB、arm64、`codesign --verify --deep --strict` Pass。binary SHA-256 `9602d47fff1373e480644b0696f9de80a7d5b79668fac905ef68ed892d6ddc81`、CDHash `93c02d9feda11364640abd93a534c085b21102a8`。`Signature=adhoc`、`TeamIdentifier=not set`。正式署名・公証は Blocked |
| macOS ad-hoc DMG | Partial Pass: 最新 App から `NicoFlow_0.1.0_aarch64-adhoc-live-validated.dmg` を生成。7.2 MiB、`hdiutil verify` Pass、読み取り専用マウント後の strict codesign も Pass。DMG SHA-256 `9d9b4ef996c4342f87b3774e8ba15baf39827115e0b84e46e71050cdc1fa018e`。正式署名・公証は Blocked |
| Windows 実機 | Pass（正常経路）: Windows 11 23H2 / OBS 28.1.2・30.2.3・31.1.2・33.0.3。接続、所有OBS起動、表示復旧、実再起動、画像、履歴、loopback、絵文字、限定公開配信、実コメント、DPI 100/125/150/175%、UNCパスを確認。Windows 10、OBS 29/32、DPI 200%はBlocked |
| Windows / macOS CI | Pass: GitHub Actions Build #10、run 48683780383、HEAD `5e49bd8`。Verify、Verify Windows、Build Windows、Build macOS、unsigned installer artifactがSuccess |
| OBS 28 / 30 / 31 / 33 | Pass: Windowsで28.1.2、30.2.3、31.1.2、33.0.3を確認。WebSocket接続、現在シーン、入力一覧、scene item、管理画像source作成・適用・読み戻し |
| OBS 29 / 32 | Blocked: 該当版の実機バイナリ未導入。OBS 27拒否はfake protocolでPass |
| 30 分限定公開配信 | Pass（テレメトリ / 視聴者映像）: Windows 34分43秒、31分監視62有効サンプル、非Live 0、drop 0。音声は0 kbpsでBlocked |
| 20 回以上の実配信差し替え | Pass（Windows）: 20回、失敗0、p95 599ms、配信再開始なし。20画像の視聴者側個別比較はBlocked |
| ライブコメント実回帰 | Pass（Windows）: 受信3→7、YouTube表示、OBS client `onScreen=1`を確認。スパチャ・メンバー通知の実発生は未実施 |
| 署名・更新・ロールバック | Blocked: 未実施 |

自動テストの成功を System / Live acceptance の Pass として扱わない。

追加した接続障害テスト:

- 所有 `Child` の明示終了、二重終了、非所有プロセスの維持、Controller から
  `stop_stream` を呼ばない `U-APP-01` / `U-APP-02` 回帰を確認した。実 NicoFlow 終了と
  実 OBS の連動終了（`S-LIVE-03` / `L-ACCEPT-04`）は Blocked のままとする。
- 一時画像の書込み後にディスク不足相当を注入し、最終画像、一時ファイル、履歴が
  残らないことを確認した。実ディスク枯渇と部分書込み後の OS 挙動は Blocked のままとする。
- 履歴保存の失敗では新規画像とサムネイルを削除し、サムネイル保存途中の失敗では
  一時ファイルだけを削除して画像本体の非致命動作を維持することを確認した。
- OBS の `file` 変更後のジャーナル保存失敗では旧画像へ戻し、最終ジャーナル
  phase だけの保存失敗では適用済み画像を維持して後始末することを確認した。
- フロントの初期 revision 0 snapshot が空状態に受理され、古いイベントは引き続き
  破棄されることを確認した。
- 所有OBSをPIDだけでなく `Child` で監視し、終了後の所有解除、明示終了時の所有子プロセス
  のみの停止、二重終了、非所有プロセスの維持をUnixプロセスで確認した。ProcessManager の
  単純破棄だけでは子プロセスを終了せず、Tauri の正常終了フックが明示終了を担当する。
- 異なるスロットの画像操作を `BUSY` で直列化し、通常設定とStudio設定の並行更新で
  両方の変更が保持されることを確認した。
- 実行中に `studio.enabled=false` へ変更すると接続を1回閉じ、所有 OBS だけを
  前面化し、`stop_stream` を呼ばないことを確認した。無効化中のイベントは状態と
  revision を変更せず、再有効化後の接続も成功する。
- 配信中の20回差し替えで `start_stream` / `stop_stream` が0回、active stream が
  維持されることを確認した。実配信でも drop/congestion/skipped 0 を確認したが、
  視聴者側の映像・音声確認は Blocked のままとする。
- OBS 切断で `Unknown` になった配信状態から停止要求を受理し、再接続同期で
  `reconnecting=true` の場合も `Unknown` を維持することを確認した。
- 500 msの画像適用中でも配信停止が待たされず、停止後に画像適用も完了することを確認した。
- 同じ OBS 入力名を複数スロットへ登録できないことを設定検証と Controller の両方で確認した。
- 二重の `Disconnected` / `ExitStarted` イベントでも再接続処理は 1 タスクだけ。
- 接続試行ごとに `connection_epoch` が進み、旧 epoch の `CurrentScene` が再接続後の
  状態を巻き戻さないことを確認した。実 WebSocket の切断イベントにも受信 epoch を付与する。
- イベント購読を接続・状態読み込みより先に開始し、購読失敗時は接続を進めず、
  バックオフ後に購読と接続を再確立して `Ready` へ戻ることを確認した。
- `studio.enabled=true` では Studio の初回準備完了、再接続、再有効化で `Ready` へ
  遷移するたび、既存コメント用ブラウザソースURLを1回再同期する。連続する同一
  `Ready` の重複実行、自動設定無効時、Studio無効時を Unit test で確認した。
  実配信では診断による再同期前はOBSクライアント接続がプレビュー1件だけだったが、
  再同期後は2件となり、新規コメント受信時に `onScreen: 1` とOBSプレビュー描画を
  確認した。ユーザーも限定公開ライブへの反映を確認した。修正版リリースバイナリは
  配信終了後に再ビルドして反映する。
- 初回接続の認証失敗でも再接続を開始し、`NeedsAttention` を維持したまま接続回復時に
  イベント購読を開始して `Ready` へ戻ることを確認した。
- 既存接続が認証失敗で切れた場合も `Reconnecting` で注意状態を上書きせず、
  `NeedsAttention` を維持して再試行することを確認した。
- バージョン非対応は `Incompatible` かつ自動再試行なし、手動再試行は再接続世代を
  更新することを Controller の契約テストで確認した。
- 配信中の切断は `Live` のまま成功扱いせず `Unknown` へ遷移する。
- Observable Transform の変更後に残ったジャーナルを再起動時に照合し、
  journal の target transform を復元する。
- 本番 transform 要求の読み戻しで alignment、bounds type、bounds width/height を
  保持し、`OBS_BOUNDS_NONE` では bounds の幅・高さを省略することを確認した。
- NicoFlow 更新の起動時確認とインストールは Studio 配信 phase が `Starting`、`Live`、
  `Stopping`、`Unknown` の間は実行せず、`Idle` / `Error` では実行可能なことを確認した。
- Studio 有効起動では OBS 準備と配信状態同期の完了後に更新確認を開始するよう修正し、
  既に配信中の OBS を初期 `Idle` と誤認して更新確認が先行する競合を避けた。
- 画像適用前の現在 file / transform 読み取り失敗では OBS を変更せず、新規作成途中の
  管理ソースを後始末することを確認した。初回 `apply-intent` 保存失敗でも新規ソースを
  残さないことを確認した。
- `manageTransform=false` のソースでは画像だけを変更し、既存 transform を保持し、
  fit 変更要求を `INVALID_INPUT` で拒否することを確認した。
- 配信開始処理中に2回目の開始を要求すると `BUSY` となり、OBS の開始 API は1回だけ、
  最終状態は `Live` になることを確認した。
- OBS の更新・権限モーダルを疑う fake 状態を配信中に注入し、OBS phase が
  `NeedsAttention`、stream phase が `Live` のまま、`start_stream` / `stop_stream` が
  0回であることを確認した。疑いが消えた後は WebSocket 状態取得成功後だけ `Ready` へ
  戻る。ダイアログの自動操作は行わない。
- モーダル探索を100 ms遅延させた状態で2つの snapshot を重ね、OS probe が1回だけ
  実行されることを確認した。定期更新の重複による探索タスク増加を防ぐ。
- モーダル探索中の snapshot task をキャンセルし、Drop guard により実行中フラグが
  解除され、次の snapshot が新しい probe を開始できることを確認した。
- 起動 phase 中にモーダル疑いを注入し、`NeedsAttention` へ遷移し、疑い解消後に
  WebSocket 接続完了を待たず直前の `Launching` 状態へ戻ることを確認した。
- macOS の CoreGraphics probe は現在の読み取り専用 OBS PID に対して `clear` を返し、
  スクリプト構文と出力解析を確認した。実更新ダイアログ中の検知・`OBS を表示` 復旧は
  Phase 6 の承認付き受入として残す。
- 突然の close、Hello 無応答、認証失敗を実 WebSocket client で処理する。
- 自動準備、サムネイル、履歴削除の失敗ログに OS エラー文字列や管理パスを出さない。

Controller と再接続の状態遷移は `MockObsTransport` で確認し、WebSocket の
プロトコル処理は fake server で確認した。どちらも実 OBS 再起動の受け入れ Pass
ではなく、プロトコル結合の部分 Pass として扱う。System / Live acceptance の
代替にはしない。

## 19. 2026-12-11 Windows実機結果

| 検証 | 結果 | 実測 |
|---|---|---|
| `cargo fmt --all --check` | Pass | Windows x64 |
| `cargo check --all-targets` | Pass | Windows x64、MSVC |
| `cargo clippy --all-targets -- -D warnings` | Pass | 警告0 |
| `cargo test` | Pass | 184 passed / 0 failed / 1 ignored |
| Windows実OBS所有終了 | Pass | 専用ignored testを`--ignored`で実行し、所有Childのみ正常終了 |
| Node / overlay / helper tests | Pass | 74 passed / 0 failed |
| Windows x64 Tauri build | Pass | app + NSIS |
| `dist` shortcut terminal regression | Pass | 修正版EXE起動後、子プロセスはWebView2と所有OBSのみ。`tasklist.exe`、PowerShell、CMD、Windows Terminalは0件 |
| 実Tauri起動 | Pass | WebView2 158.0.4370.61 |
| 最小ウィンドウ | Pass | 720×540、横overflow 0 |
| DPI実変更 | Pass（100 / 125 / 150 / 175%） | DPR 1.0 / 1.25 / 1.5 / 1.75で横overflow 0。200%は選択肢なし |
| 実OBS WebSocket | Pass | OBS 33.0.3、RPC1、`Ready` |
| IPv4 / IPv6 loopback | Pass | `127.0.0.1:4455` / `[::1]:4455` |
| Studio無効化・再有効化 | Pass | `ready → stopped → ready` |
| `OBS を表示` | Pass | CUAユーザー操作後、OBSをfrontへ復帰 |
| 所有OBS自動起動 | Pass | OBS未起動からPID 15804 / 23048を子プロセスとして起動、minimize-to-tray |
| OBS終了・再接続 | Pass | 終了検知後`reconnecting`、所有PID再同期、`ready`復帰 |
| 旧PID消失競合 | Pass | 1回の表示要求でPID 5372消滅後にPID 23048を起動、4.782秒 |
| browser source / test comment | Pass | `NicoFlow` source、OBS client `onScreen=1` |
| managed image source | Pass | 長い日本語名 |
| managed source deletion | Pass | 削除を検出し、別sourceへ切替えず、再適用で復旧 |
| UNC / 空白 / 日本語パス | Pass | OBS fileは`\\\\?\\C:\\...\\NicoFlow\\data\\studio\\images\\...`、`..\\`なし |
| PNG / JPEG選択 | Pass | file picker |
| HTML5 D&D | Pass | 3 PNG連続drop |
| contain / cover / stretch | Pass | 中央 `960,540`、`BoundsType=None` |
| 同一内容 / 同一パス変更 | Pass | 再利用、新asset生成 |
| 履歴復帰 / 5世代保持 | Pass | 5件保持、旧画像復帰 |
| 元画像削除 | Pass | managed data URL読出し |
| App再起動 | Pass | slot、history、current、OBS sceneを復元 |
| Unicode絵文字 | Pass | previewでネイティブ絵文字 |
| local replay | Pass | Windows形式 `replay://C:/...`、終了状態まで再生 |
| diagnostics | Pass | 7項目、OBS / port OK |
| thumbnail | Pass（修正後） | JPEG 13,789 bytes |
| user-started OBS維持 | Pass | NicoFlow終了後もOBS PID維持 |
| 限定公開配信 | Pass | 34分43秒、YouTube `Offline / Stream Finished` |
| 配信状態同期 | Pass | 62有効サンプル、非Live 0、OBS未Ready 0、bps 10,026〜10,098、drop 0 |
| 実画像差し替え | Pass | 20回 / 失敗0、p95 599ms、配信再開始なし |
| 実YouTubeコメント | Pass | 受信3→7、YouTube表示とOBS `onScreen=1`を確認 |
| 視聴者タブ | Pass（映像） / Blocked（音声） | `LIVE / Unlisted`と再生を確認。音声0 kbpsのため音声品質は未検証 |
| 所有OBS自動起動・終了 | Pass / Partial | 起動・非表示・Child正常終了Pass。配信中のtray終了E2Eは追加回帰 |
| 実OBS再起動・実接続断 | Pass（正常経路） | 終了確認モーダルを自動操作せず、手動承認後に再接続・配信再開 |
| OBS 28 / 30 / 31 / 33 | Pass | 28.1.2、30.2.3、31.1.2、33.0.3で接続・scene/input取得・管理画像の作成/適用/読み戻し |
| OBS 29 / 32 | Blocked | 該当版未導入 |
| DPI 200% | Blocked | 1920×1080では175%まで。DPR 2.0相当のWebView2補助検証はPass |
| Windows 10 1809 | Blocked | 実機なし |
| 署名・更新・ロールバック | Blocked | 証明書・署名済みReleaseなし |

Windowsの通常経路と限定公開配信の正常経路はPassとした。所有OBS、配信中の実OBS再起動、
OBS 28/30/31/33もPassした。Windows 10、OBS 29/32、音声、正式署名・更新が完了するまで
Phase 6とMVP全体をPassにしない。

## 20. 2026-12-11 macOS最終回帰

| 検証 | 結果 | 実測 |
|---|---|---|
| 検証HEAD | Pass | `5e49bd863e9f460a91ead9e8baf9c2a8eacdf6b03e9f5c5db8beb81f93c5574f`、`main...origin/main`、作業ツリーcleanから開始 |
| OS / Toolchain | Pass | macOS 27.0.1 arm64、CLT 26.5.0、Swift 6.3.2、Rust 1.100.1、Node 26.12.1、Tauri CLI 2.13.0、OBS 33.0.3 |
| `cargo fmt --all --check` | Pass | 差分なし |
| `cargo check --all-targets` | Pass | 5.06秒 |
| `cargo test` | Pass | 194 passed / 0 failed / 0 ignored |
| `cargo clippy --all-targets -- -D warnings` | Pass | 警告0 |
| Node / overlay / helper tests | Pass | 74 passed / 0 failed |
| GitHub Actions Build #10 | Pass | run 48683780383、macOS/Windows、unsigned installer artifacts |
| unsigned `.app` build / 起動 | Partial Pass | 23,550,739 bytes / 22.46 MiB、arm64、bundle content SHA-256 `d397c8fc22b4882cacb42a5303d90cf2d2ea58378a78ca94d7fa9aeccc5868fc`、binary SHA-256 `6ead84b984c4f5c25f24d4e29307c78cc4e22cbc5c8f674d0978248a4dc1a461` |
| unsigned DMG | Partial Pass | 6,896,041 bytes、SHA-256 `09b654c149b43bccdf7eebc951cf01525b59a504ba6e0d654dcf7d0f608eb8b4`、`hdiutil verify` VALID |
| strict codesign / spctl / stapler | Blocked | adhoc linker signature、0 identities、ticketなし |
| 最小ウィンドウ | Pass | 実測720×540、横overflowなし、長い日本語名を省略表示 |
| Unicode絵文字 | Pass | `😀👨‍👩‍👧‍👦🇯🇵`のテストコメントを入力・送信し、ネイティブ文字列として確認 |
| キーボード | Partial Pass | Tabで履歴ボタンへフォーカス。全導線とスクリーンリーダーは未実施 |
| 所有OBS自動起動 | Pass | NicoFlow PID 3028 → OBS PID 3036（親3028） |
| 非表示 / 表示復旧 | Pass | `hidden=true` → `OBS を表示` → `hidden=false, active=true`、16秒後も維持 |
| Studio無効化・再有効化 | Pass | OBS PIDを維持し、`接続済み → 無効 → 接続済み`。配信API停止なし |
| 画像file picker / fit / 履歴 | Pass | PNG取込み、contain/cover/stretch、旧画像復帰。終了時Containへ復帰 |
| 実ドラッグ＆ドロップ | Pass | Finderから`comment-overlay.png`をNicoFlowへ実D&Dし、`578 × 338 / 20 KiB`の取込み、プレビュー、履歴、`画像を適用しました。`を確認 |
| OBS終了・再接続 | Pass | PID 3036終了後`再接続中`、`OBS を表示`でPID 3786を起動し`接続済み` |
| 所有OBS連動終了 | Pass | NicoFlow正常終了後、PID 3028 / 3786とも終了 |
| ユーザー起動OBS維持 | Pass | PID 3959は親PID 1、`hidden=false`。NicoFlow終了後も存続 |
| 診断 | Pass（既存導線） | 7項目を実行。終了済みURLの継続トークンのみ要確認、OBS sourceとport 8787はOK |
| macOS最新30分配信 | Pass | 34:59の限定公開配信。OBS監視33サンプル（104.033〜2,024.766秒）でactive、再接続・congestion・skipは全件0。YouTube視聴者側も連続再生し、終了後は`ストリーム完了` |
| macOS最新20回差し替え | Pass | 20/20で`適用済み / 配信中 / drop 0`。配信再開始なし。ライブ開始、`comment-overlay.png`、最終画像の視聴者側フレームを確認 |
| macOS実YouTubeコメント | Pass | `https://www.youtube.com/live/NeV9Z9T8bP8`で外部チャット4件を投稿。NicoFlow `受信4 / 送信4 / フィルタ0 / local drop 0`、OBS client `onScreen=1 / queue=0 / local drop 0`、視聴者側チャット4件を確認 |
| macOSライブ停止・連動終了 | Pass | NicoFlow `配信中 → 待機中`、OBS `streamActive=false / duration 0`、YouTube `ストリーム完了`。終了前のNicoFlow PID 5363と子OBS PID 5370は正常終了後にともになし |
| 更新・ロールバック | Blocked | 署名済みReleaseなし |

macOSの通常経路、30分以上の限定公開配信、20回差し替え、視聴者側再生、実YouTubeコメント、
実D&D、停止と連動終了は最新unsignedバイナリでPassした。正式署名・公証・Gatekeeper、
モーダル復旧、更新・ロールバックは未完了のため、Phase 6とMVP全体はPassにしない。
