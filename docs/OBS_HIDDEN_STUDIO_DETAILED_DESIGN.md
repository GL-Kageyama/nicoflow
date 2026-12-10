# NicoFlow OBS Hidden Studio 詳細設計

| 項目 | 内容 |
|---|---|
| 状態 | macOS / Windows 11・OBS 28/30/31/33 正常経路 Pass / Phase 6 Partial Pass（配信tray終了E2E・音声・Windows 10・OBS 29/32・DPI 200%・署名等Blocked） |
| 親文書 | [OBS Hidden Studio 設計・仕様書](OBS_HIDDEN_STUDIO.md) |
| 実装計画 | [実装計画](OBS_HIDDEN_STUDIO_IMPLEMENTATION_PLAN.md) |
| テスト計画 | [テスト・受け入れ計画](OBS_HIDDEN_STUDIO_TEST_PLAN.md) |
| 受け入れ記録 | [検証・受け入れ記録](OBS_HIDDEN_STUDIO_ACCEPTANCE.md) |
| 対象ブランチ | `main` |
| 対象OS | macOS 12 以降、Windows 10 1809 以降 |
| OBS | OBS Studio 28 以降、obs-websocket 5 系 |
| 最終更新 | 2026-12-11 |

## 1. 文書の目的

本書は [OBS Hidden Studio 設計・仕様書](OBS_HIDDEN_STUDIO.md) の要件を、
実装時に判断が残らない粒度へ落とすものである。対象は MVP とし、OBS の
ライフサイクル、WebSocket 接続、配信操作、画像取り込み、配信中の画像差し替え、
UI、永続化、障害復旧、セキュリティを扱う。

要件 ID は親文書を正とする。本書で追加する設計上の識別子は `DD-*`、実装上の
決定は `ADR-*` とし、要件 ID を置き換えない。

## 2. アーキテクチャ境界

### 2.1 コンポーネント

```text
┌──────────────────────── Tauri WebView ────────────────────────┐
│ Studio UI                                                     │
│  - OBS / Stream / Image の直交状態を表示                       │
│  - Tauri command を呼ぶ。OBS API を直接呼ばない                │
└──────────────────────────┬────────────────────────────────────┘
                           │ invoke / event
┌──────────────────────────▼────────────────────────────────────┐
│ Tauri Commands                                                │
│  studio_* : 入力検証、ユースケース呼び出し、イベント発行       │
└──────────────────────────┬────────────────────────────────────┘
                           │
┌──────────────────────────▼────────────────────────────────────┐
│ StudioController                                              │
│  - 状態機械、排他制御、復旧、スナップショット                  │
│  - ImageStore / ImageSlotManager / ObsImageTransport を調整   │
└───────────────┬───────────────────────┬───────────────────────┘
                │                       │
┌───────────────▼──────────────┐ ┌──────▼───────────────────────┐
│ ImageStore                   │ │ ObsImageTransport             │
│ 検証、コピー、ハッシュ、履歴 │ │ obws 実装 / mock 実装         │
└───────────────┬──────────────┘ └──────┬───────────────────────┘
                │                       │
        NicoFlow app data          OBS Studio process
```

### 2.2 責務境界

| 層 | 責務 | 禁止事項 |
|---|---|---|
| WebView UI | 入力、状態表示、画像プレビュー、結果通知 | OBS 設定の推測、ファイルパスの任意組み立て |
| Tauri command | IPC 入力検証、タイムアウト、イベント発行 | 長い処理を UI スレッドで実行 |
| `StudioController` | ユースケース、排他、状態遷移、復旧 | OBS 固有 API の詳細保持 |
| `ObsImageTransport` | OBS API の最小抽象化、読み戻し、イベント | 画像ファイルの検証や保存 |
| `ImageStore` | 不変アセット、検証、サムネイル、履歴 | 管理対象外の OBS ソース変更 |
| `ObsProcessManager` | 検出、起動、所有PID、表示要求 | 所有していない OBS の無断非表示 |

既存の `src-tauri/src/output/obs.rs` はコメント用ブラウザソースを担当する。
`studio` モジュールから内部実装を直接呼ばず、接続情報の取得だけを共通化する。
既存の `ObsTransport` を Studio 用に拡張して責務を混在させない。

### 2.3 スレッドと非同期実行

- Tauri command は `async` とし、I/O と画像デコードを `spawn_blocking` へ逃がす。
- OBS 接続は 1 本の制御セッションを共有し、送信は `ObsImageTransport` 内で直列化する。
- 画像スロットごとに `tokio::sync::Mutex<()>` を持ち、同一スロットの操作を直列化する。
- 適用ジャーナルは MVP では 1 ファイルを共有するため、Controller 全体の画像操作
  Mutex でも直列化する。異なるスロットへの同時取り込み・適用・復帰・フィット変更は
  `BUSY` とし、ジャーナル上書きや current asset の更新消失を防ぐ。
- 画像操作の直列化は画像 API だけに限定する。遅い `file` 差し替え中でも配信停止や
  `OBS を表示` を待たせず、配信制御と画像適用を独立して進められるようにする。
- 通常設定 patch と Studio 設定更新は同一の設定ファイル Mutex を共有し、並行保存で
  片方の変更を失わない。将来、スロット別ジャーナルへ分離した場合はグローバル画像
  Mutexを外して並行化できるが、MVP では復旧可能性を優先する。
- `studio.enabled=true` の起動時は、Studio の OBS 準備が完了してから既存のコメント用
  ブラウザソース設定を実行する。NicoFlow が OBS を起動する場合に旧設定処理だけが
  接続前に失敗する競合を避けるためである。`studio.enabled=false` では従来どおり
  旧設定処理を独立して起動し、既存動作を維持する。
- 起動後に UI で `studio.enabled=true` へ変更した場合も、設定保存直後に
  `studio_prepare` を自動実行する。ユーザーが別途 `準備` を押さなくても OBS 起動、
  WebSocket 接続、最小化まで進む。
- NicoFlow 更新確認も `studio.enabled=true` では OBS 準備と配信状態同期の完了後に
  開始する。初期 `Idle` の間に OBS 側の既存配信を検出せず更新確認が先行する競合を
  避ける。`studio.enabled=false` では従来の起動時確認を維持する。
- UI イベントは最後のスナップショットを正とし、古いイベントで状態を巻き戻さない。
- WebSocket イベント受信とコマンド呼び出しは同じ状態機械へ遷移を要求する。

## 3. Rust モジュール設計

```text
src-tauri/src/studio/
  mod.rs
  types.rs
  controller.rs
  image_store.rs
  obs_image_transport.rs
  obws_image_transport.rs
  obs_process.rs
  window_control.rs
  error.rs
```

| ファイル | 主な公開 API |
|---|---|
| `types.rs` | IPC、設定、状態、履歴、イベント型 |
| `controller.rs` | `StudioController::{prepare, snapshot, start_stream, stop_stream, import_image, apply_image, restore_image, set_fit, show_obs}` |
| `image_store.rs` | `ImageStore::{import, load_asset, thumbnail, history, prune, begin_apply, finish_apply}` |
| `obs_image_transport.rs` | `ObsImageTransport` trait とテスト用 mock |
| `obws_image_transport.rs` | `obws` を使う本番実装 |
| `obs_process.rs` | OBS 実行ファイル検出、起動、終了監視、所有権 |
| `window_control.rs` | macOS / Windows の最小化、前面化、対応可否判定 |
| `error.rs` | エラーコード、ユーザー向け文言、秘匿情報除去 |

現実装では画像スロット操作と reconciliation は `controller.rs` の内部処理に置く。
どちらもスロット Mutex、適用ジャーナル、transport 読み戻し、設定保存の順序に
密接に依存するため、MVP では境界を無理に分けず 1 か所でトランザクションを
追える形を優先した。影響として `controller.rs` は大きいが、適用順序を読み違える
リスクを抑えられる。インターフェースが安定した後に `image_slot.rs` と
`reconcile.rs` へ分割する。

## 4. 共通型

型名は設計上の例であり、Serde では `camelCase` を使う。

```rust
pub type SlotId = String;
pub type AssetId = String;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioConfig {
    pub enabled: bool,
    pub launch_obs: bool,
    pub hide_obs_when_ready: bool,
    pub scene_collection: Option<String>,
    pub scene_name: Option<String>,
    pub retain_image_versions: u8,
    pub image_slots: Vec<ImageSlotConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageSlotConfig {
    pub id: SlotId,
    pub label: String,
    pub source_name: String,
    pub scene_name: String,
    pub mode: ImageSlotMode,
    pub fit: ImageFit,
    pub manage_transform: bool,
    pub current_asset_id: Option<AssetId>,
    pub transform_snapshot: Option<ObsTransformSnapshot>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageSlotMode {
    Managed,
    Bound,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageFit {
    Contain,
    Cover,
    Stretch,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioSnapshot {
    pub revision: u64,
    pub obs: ObsConnectionSnapshot,
    pub stream: StreamSnapshot,
    pub image: ImageSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageSnapshot {
    pub slots: Vec<ImageSlotSnapshot>,
    pub active_slot_id: Option<SlotId>,
    pub apply: ImageApplySnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ImageApplySnapshot {
    Idle,
    Importing { slot_id: SlotId, progress: Option<u8> },
    Applying { slot_id: SlotId, asset_id: AssetId },
    Applied { slot_id: SlotId, asset_id: AssetId },
    Failed { slot_id: SlotId, code: String, previous_preserved: bool },
    Uncertain { slot_id: SlotId, message: String },
}
```

### 4.1 ID と時刻

- `SlotId` は新規作成時に UUID v4 で生成し、表示名変更後も変えない。
- `AssetId` は `<slotId>-<unix_ms>-<sha256-prefix-12>` とする。
- ファイル名は `AssetId` と正規化済み拡張子だけで構成する。
- 永続化時刻は UTC RFC 3339、表示時に Asia/Tokyo へ変換する。
- ユーザー入力の元ファイル名は履歴メタデータにだけ保持し、パスへ使わない。

## 5. OBS 制御インターフェース

### 5.1 trait

```rust
#[async_trait]
pub trait ObsImageTransport: Send + Sync {
    async fn connect(&self) -> Result<ObsCapabilities, StudioError>;
    async fn subscribe(&self, sender: mpsc::Sender<ObsEvent>) -> Result<(), StudioError>;
    async fn current_scene(&self) -> Result<String, StudioError>;
    async fn canvas_size(&self, scene: &str) -> Result<CanvasSize, StudioError>;
    async fn input_kind(&self, input_name: &str) -> Result<Option<String>, StudioError>;
    async fn input_settings(&self, input_name: &str) -> Result<serde_json::Value, StudioError>;
    async fn image_file(&self, input_name: &str) -> Result<PathBuf, StudioError>;
    async fn set_image_file(&self, input_name: &str, path: &Path) -> Result<(), StudioError>;
    async fn create_image_input(&self, input_name: &str, path: &Path) -> Result<(), StudioError>;
    async fn remove_input_if_owned(&self, input_name: &str) -> Result<(), StudioError>;
    async fn scene_item(&self, scene: &str, source: &str)
        -> Result<Option<SceneItemRef>, StudioError>;
    async fn ensure_scene_item(&self, scene: &str, source: &str)
        -> Result<SceneItemRef, StudioError>;
    async fn transform(&self, scene: &str, item: SceneItemId)
        -> Result<ObsTransform, StudioError>;
    async fn set_transform(&self, scene: &str, item: SceneItemId, transform: &ObsTransform)
        -> Result<(), StudioError>;
    async fn stream_status(&self) -> Result<StreamStatus, StudioError>;
    async fn start_stream(&self) -> Result<(), StudioError>;
    async fn stop_stream(&self) -> Result<(), StudioError>;
}
```

実際の `obws` API 名と型は Phase 0 のスパイクで確定する。trait は外部
クレートの型を UI や Controller に漏らさない。

### 5.2 接続とイベント

現在の `EventSubscription::NONE` は Studio では使用しない。`obws` 0.14 の
`events` feature を有効にし、少なくとも次を購読する。

```toml
obws = { version = "0.14", features = ["events"] }
```

- 配信状態の変更
- OBS 終了
- 入力作成・削除・設定変更
- シーン変更
- 現在プログラムシーン変更

イベントには単調増加する `connection_epoch` を付け、切断前のイベントを新しい
接続状態へ適用しない。購読開始前に `stream_status`、現在シーン、対象入力を
読み、購読開始後のイベントと重複しても冪等に処理する。

### 5.3 再接続

再接続間隔は `0.5s, 1s, 2s, 4s, 5s, 5s...` とし、ユーザーが手動再試行した場合は
バックオフをリセットする。接続成功ごとに次の順で照合する。

初回接続に失敗した場合も、OBS バージョン非対応などの恒久エラーを除いて同じ
バックオフ再試行を開始する。認証失敗は `NeedsAttention`、バージョン非対応は
`Incompatible` とし、後続の再試行失敗で `Reconnecting` に上書きしない。再試行で
接続と同期に成功した場合は、イベント購読を開始して `Ready` へ戻す。手動の
`studio_prepare` は再接続世代を更新し、以前の再接続タスクが接続を二重に開始しない
ようにする。

実装ではイベント購読を WebSocket 接続と状態読み込みより先に確立し、購読開始に
失敗した場合も同じバックオフ対象とする。`Disconnected` / `ExitStarted` の受理時と
`studio.enabled=false` への変更時には epoch を進め、バックオフ中や再有効化直後に
旧接続のイベントが状態を変更しないようにする。

スクリーン収録権限などにより macOS の読み取り専用ウィンドウ probe が `Unknown` を
返す場合がある。このため、恒久エラーと認証失敗を除く接続失敗が5回続いた場合は
`NeedsAttention` へ移し、OBS を表示して確認する導線を出す。再接続処理は停止せず、
ユーザーが OBS 側の初回・セーフモード・更新などのダイアログを解消した後の接続成功で
自動的に `Ready` へ戻す。ダイアログのボタンは自動操作しない。

1. OBS バージョンと WebSocket バージョンを確認する。
2. 配信状態、現在シーンを取得する。
3. 管理対象スロットの入力種別、シーンアイテム、現在 `file` を取得する。
4. 未完了の適用ジャーナルがあれば `reconcile.rs` の復旧処理を実行する。
5. ジャーナルが無ければ、設定上の現在アセットと OBS の `file` を比較する。
6. 不一致は `NeedsAttention` とし、配信中でも勝手に上書きしない。

`obws` 0.14 の既定値は OBS 30.2 以降を前提とするため、その既定比較だけに
依存しない。接続設定で既定の version gate を無効化したうえで、`GetVersion` の
結果から OBS major >= 28、obs-websocket major >= 5 を明示的に検証する。
fake WebSocket では OBS 28 handshake と OBS 27 拒否を確認した。Windows実機では
OBS 28.1.2 / 30.2.3 / 31.1.2 / 33.0.3 で接続、scene/input取得、管理画像sourceの
作成・適用・読み戻しを確認した。OBS 29 / 32は未導入のためBlockedとして残す。

## 6. OBS プロセスとウィンドウ

### 6.1 起動と所有権

```rust
pub struct ObsProcessManager {
    owned: Mutex<Option<OwnedObsProcess>>,
    window: Arc<dyn ObsWindowControl>,
}

pub struct OwnedObsProcess {
    pub pid: u32,
    pub child: Child,
}
```

- 標準インストール先と実行中プロセスを別々に検出する。
- NicoFlow が起動した場合だけ `owned` を設定する。
- 既存 OBS へ接続した場合、`owned = false` とし、自動最小化しない。
- `hideObsWhenReady=true` で NicoFlow が OBS を起動する場合、Windows は
  `--minimize-to-tray` で起動時からバックグラウンド状態にする。macOS は通常起動し、
  WebSocket 接続と初期ダイアログの解消を確認してから `NSRunningApplication.hide` で
  NicoFlow 所有アプリを隠す。
  `OBS を表示` から明示的に起動する場合はどちらの OS も前面表示する。
- macOS の `--minimize-to-tray` はOBS 33.0.3で通常ウィンドウを生成せず、
  `NSRunningApplication` とSystem Eventsによる再表示ができない状態を実機確認した。
  そのため起動引数はOSで分けるが、「接続後はバックグラウンド」「`OBS を表示`で復旧可能」
  という外から見た契約は共通にする。
- `OBS を表示` は所有権に関係なく、OBS の起動と前面化を試みる。
- 起動直後はプロセスが存在してもメインウィンドウ未生成の場合があるため、
  activateの`WINDOW_UNSUPPORTED`を最大10秒リトライする。
- 終了途中の旧PIDが一時的に残る競合では、25ms/100ms程度の安定確認後も生きた
  メインウィンドウが得られなければ、旧PIDを復旧成功と扱わず新規所有OBSを起動する。
- OBS が終了したら子プロセス待機と WebSocket 切断の両方から通知する。
- `ExitStarted` / `Disconnected`後のreconnectが`Ready`へ戻る際は、その時点の所有PIDを
  snapshotへ再同期する。所有していないOBSへ所有権を付け替えない。
- NicoFlow の正常終了時は Tauri の `RunEvent::Exit` で、保持している所有 `Child` だけに
  正常終了を要求して待機する。macOS は `NSRunningApplication.terminate`、Windows は
  `/F` なしの `taskkill` を使い、応答しない場合だけ強制終了へフォールバックする。
  PID 検索結果やユーザー起動 OBS へ終了要求を送らない。
- 終了連動は `stop_stream` API を呼ばない。所有 OBS で配信中なら、OBS プロセス終了に
  伴って配信も終了する。ユーザー起動 OBS は NicoFlow 終了後もそのまま動作する。
- tray の「終了」、OS のアプリ終了、`Cmd+Q` など通常のイベントループ終了を対象とする。
  クラッシュ、強制終了、OS シャットダウンでは終了フックを保証しない。
- 同じプロセスを二重起動せず、PID が消えた場合は所有権を解除する。
- Windows の実行中プロセス判定は Toolhelp32 で `obs64.exe` の PID を直接列挙する。
  GUIサブシステムのアプリから `tasklist` を起動すると標準入力の継承で待機する実機
  不具合があったため、子プロセス、表示言語、標準入出力に依存しない。PID生存確認も
  同じ列挙結果を使う。

### 6.2 ウィンドウ制御

```rust
pub trait ObsWindowControl: Send + Sync {
    fn attention_state(&self, pid: u32) -> WindowAttentionState;
    fn minimize(&self, pid: u32) -> Result<(), WindowError>;
    fn activate(&self, pid: u32) -> Result<(), WindowError>;
}
```

- macOS と Windows で実装を分け、PID が一致するトップレベルウィンドウだけを操作する。
  Windows は user32 API を直接呼び、`OBS ...` メインウィンドウだけを
  `ShowWindowAsync` / `BringWindowToTop` / `SetForegroundWindow` の対象にする。
  GDI、Qt titlebar、統計、トレイなどOBSの補助ウィンドウは対象外とする。
- モーダル検知はクリックやキー入力を送らない読み取り専用処理とする。macOS は
  CoreGraphics の可視トップレベルウィンドウ名を、Windows は user32 の可視ウィンドウ、
  owner、class、title を調べる。取得値を解釈できない環境は `Unknown` とし、状態を
  変更しない。フロントの定期更新が重なっても OS probe が多重実行されないよう、
  Controller は probe を単一実行にする。呼び出しがキャンセルされても Drop guard で
  実行中フラグを解除し、次回の probe を止めない。
- macOS の CoreGraphics が画面収録権限の制約で他プロセスのウィンドウを返さない
  環境では、probe の `Unknown` をモーダル確定に使わない。代わりに WebSocket の
  再試行が規定回数続いたことを `NeedsAttention` のフォールバック条件とし、誤操作より
  ユーザー確認を優先する。このフォールバックも再接続を停止しない。
- 最小化 API が使えない環境では非表示にせず、`hideObsWhenReady` を実質無効として
  警告する。アクセシビリティで OBS のボタンを自動操作しない。
- OBS の権限ダイアログ、WebSocket 未有効、キャプチャ入力なしを検出した場合は
  `NeedsAttention` を表示し、`OBS を表示` からユーザーが復旧できるようにする。
  MVP では所有権にかかわらず自動前面化せず、ユーザー操作を要求する。
- OBS の更新確認その他のモーダルを検出または疑う場合は `NeedsAttention` とし、
  `OBS を表示` を必須導線にする。モーダルの自動操作は行わない。解消後は
  WebSocket の状態取得に成功した場合だけ以前の `Ready` へ戻し、失敗時は
  `Reconnecting` として再接続を開始する。起動中・接続中も読み取り専用 probe を行い、
  初回起動を妨げる更新・権限ダイアログを早い段階で `NeedsAttention` にできる。
- NicoFlow のウィンドウを閉じた場合は従来どおり tray へ隠す。macOS で Dock の
  NicoFlow またはアプリ起動操作から再度開かれた場合は `RunEvent::Reopen` を受け、
  既存プロセスのメインウィンドウを show / unminimize / focus する。二重起動は作らない。
- `hideObsWhenReady=true` の自動起動は、Windowsでは `--minimize-to-tray`、macOSでは
  通常起動後の `NSRunningApplication.hide` を使う。初回ダイアログ完了と
  `OBS を表示` による復旧は、macOS / Windowsの実機でPassした。
- 実装方式と利用APIは Phase 0 スパイクと Windows 11 / OBS 33.0.3 実機の結果で確定した。
  PowerShell `Add-Type` は子プロセスが終了せず復旧操作が待機したため使わない。

## 7. 設定 v2 と移行

### 7.1 設定構造

```json
{
  "version": 2,
  "obs": {
    "autoSetup": true,
    "sourceName": "NicoFlow"
  },
  "studio": {
    "enabled": false,
    "launchObs": true,
    "hideObsWhenReady": true,
    "sceneCollection": null,
    "sceneName": null,
    "retainImageVersions": 5,
    "imageSlots": []
  }
}
```

`studio.enabled` は安定版で機能を有効化するランタイムフラグとして使う。既存設定を
読み込んだだけでは画像ソースを作らない。初期値はリリース段階に応じて設定する。

### 7.2 移行アルゴリズム

1. 生JSONを読み、`version` を数値として取得する。
2. 未知の将来バージョンなら読み込みを拒否し、上書きしない。
3. v1 の場合は既存キーを保持したまま `studio` 既定値を追加する。
4. `version` を 2 に変更し、一時ファイルへ書く。
5. `fsync` 後に rename し、成功後に旧設定を `config.v1.bak` として保持する。
6. 不正JSONは既存挙動どおり `config.json.bak` へ退避し、既定値で起動する。

移行は一度だけ実行し、`retainImageVersions` を `1..=20`、スロット数を
`0..=16`、スロットID重複なし、空のソース名なしを検証する。

### 7.3 ダウングレード

v2 設定を v1 バイナリで読ませない。リリースノートに「機能を無効化して保存してから
v1 へ戻す」手順を記載する。ロールバック時は `studio.enabled=false` で v2 のまま
起動できる版を先に提供し、設定ファイルを手作業で編集する運用を避ける。

### 7.4 実行中の無効化と再有効化

`studio.enabled` が `true` から `false` へ変わった場合、Controller は次の順で退出する。

1. revision を増やし、OBS 接続・配信・画像適用の表示を初期状態へ戻す。
2. 進行中の接続処理と切断処理を同じ接続 Mutex で直列化する。
3. Studio の WebSocket 接続とイベント購読を閉じる。
4. NicoFlow が起動して `Child` で所有している OBS だけを前面へ戻す。
5. OBS プロセスを終了せず、`stop_stream` も呼ばない。

無効化中に届いた OBS イベントは revision も Studio 状態も変更しない。無効化完了時点で
所有 OBS がない場合、実行中に見える別の OBS を推測して前面化しない。再度有効化した
場合は `prepare` が接続と状態同期をやり直し、以前のイベント購読を再利用できる。
無効化と再有効化が競合した場合、古い切断タスクが新しい接続を閉じないよう、切断直前に
現在の設定を再確認する。

## 8. 画像ストア

### 8.1 ディレクトリ

```text
<app-data>/studio/
  images/<slot-id>/<asset-id>.<ext>
  thumbnails/<slot-id>/<asset-id>.webp
  history/<slot-id>.json
  apply-intent.json
```

ルートは起動時に `create_dir_all` し、canonicalize した固定ルートを保持する。
`slot-id` は UUID として検証し、ユーザー入力をパスへ連結しない。

### 8.2 取り込み

```rust
pub struct ImportedAsset {
    pub asset: ImageAsset,
    pub reused: bool,
}

impl ImageStore {
    pub async fn import(
        &self,
        slot_id: &SlotId,
        original_name: &str,
        source_bytes: &[u8],
    ) -> Result<ImportedAsset, StudioError>;
}
```

手順:

1. WebView の file input またはドロップで得た bytes を IPC で受け、20 MiB 以下を
   確認する。IPC は元ファイルの絶対パスを受け取らない。
2. BOM や拡張子ではなく、画像デコーダの形式判定で PNG / JPEG を確定する。
3. `16..=8192` px の範囲を確認し、デコードバッファ上限 512 MiB を適用する。
4. 全体をデコードして破損・切り詰めを検出する。
5. 生バイト列の SHA-256 を計算する。
6. 同じスロットに同じ SHA-256 のアセットがあれば再利用する。
7. 新規なら一時ファイルへコピーし、内容を再ハッシュして一致を確認する。
8. `sync_all` 後、同一ディレクトリ内で rename して不変アセットを確定する。
9. サムネイルをJPEGの別ファイルへ同上の方法で作る。Windowsでは読み取り専用
   ハンドルの `sync_all` が失敗するため、一時ファイルを読み書き可能で開いて同期する。
   サムネイル失敗は警告に留める。
10. 履歴へ追加し、現在アセットと未完了ジャーナルを保護対象から除外して削除する。

同名・同一パスでも内容が変われば SHA-256 が変わるため、新しい `AssetId` になる。
コピー後は元ファイルを再読込せず、世代ファイルだけを OBS へ渡す。

### 8.3 履歴

```json
{
  "slotId": "uuid",
  "currentAssetId": "uuid-1730000000000-abcdef123456",
  "entries": [
    {
      "assetId": "uuid-1730000000000-abcdef123456",
      "sha256": "...",
      "relativePath": "images/uuid/....png",
      "width": 1920,
      "height": 1080,
      "byteSize": 482100,
      "importedAt": "2026-12-08T12:00:00Z",
      "appliedAt": "2026-12-08T12:00:01Z"
    }
  ]
}
```

- 新しい順に最大 `retainImageVersions` 件を保持する。
- `currentAssetId`、適用中アセット、ジャーナル参照先は削除しない。
- 1件でも削除失敗した場合、履歴削除を中止し、配信操作は継続する。
- 復帰は過去アセットを新規コピーせず、既存の不変ファイルを再適用する。

## 9. 画像スロットと配置

### 9.1 新規管理ソース

1. ソース名 `NicoFlow Image - <label>` を OBS の既存入力と照合する。
2. 同名の管理対象外入力がある場合は自動作成せず、別名を求める。
3. 画像入力を作成し、初期アセットを設定する。
4. 指定シーンへシーンアイテムを追加する。
5. `manageTransform=true` として transform を保存する。

### 9.2 既存ソースの登録

- OBS から入力種別を取得し、`image_source` のときだけ登録候補に出す。
- 同じ OBS 入力名を複数スロットへ登録しない。OBS 入力はシーンをまたいで共有される
  ため、設定検証と明示登録の両方で重複を拒否し、current asset の所有者を一意にする。
- 登録前に、画像差し替えと transform 変更がそのソースへ影響することを表示する。
- 登録時の transform を `transform_snapshot` へ保存する。
- ソース削除・改名を検出しても、別の同名・類似名ソースへ自動で切り替えない。
- 再作成する場合は新しいスロット紐付けとして明示確認する。

### 9.3 fit 計算

画像の元寸法を `iw, ih`、シーンキャンバスを `cw, ch`、スケールを
`sx, sy`、描画寸法を `rw = iw * sx`, `rh = ih * sy` とする。

| mode | 計算 |
|---|---|
| `contain` | `sx = sy = min(cw / iw, ch / ih)` |
| `cover` | `sx = sy = max(cw / iw, ch / ih)` |
| `stretch` | `sx = cw / iw`, `sy = ch / ih` |

中央配置は、シーン座標の基準点をシーンアイテムの中央に合わせ、
`x = cw / 2`, `y = ch / 2` とする。transform の alignment は中央、
bounds type は `none`、管理対象では crop を初期化する。`boundsType=none` の
ときは `boundsWidth` と `boundsHeight` を送らない。0 を送ると OBS が
`RequestFieldOutOfRange` を返すため、幅・高さが必要な bounds mode だけで設定する。
`cover` のはみ出しはシーン側のクロップで処理し、画像ファイル自体を切らない。

既存ソースの transform を管理する場合は、登録時に保存したスナップショットを
「配置管理を解除」で復元できるようにする。既存 transform を更新する場合も
alignment、bounds type、bounds width/height を保持し、`boundsType=none` では
bounds の幅・高さを要求へ含めない。 `manageTransform=false` の場合は画像だけを
変更し、transform と fit 変更要求を変更しない。 fit 変更だけでは配信を停止しない。

## 10. 配信中の適用トランザクション

### 10.1 前提

- アセットは取り込み済みで、完全に書き込み済みである。
- OBS へ渡す `file` は canonicalize 済みの絶対パスである。OBS が相対パスを
  受理しても、NicoFlow は相対パスを送らない。
- Windowsの`canonicalize`は`\\?\C:\...`形式を返すことがある。これは絶対・canonicalの
  拡張長パスとしてそのままOBSへ渡し、UNCの取込元パスをOBSへ直接渡さない。
- スロット Mutex を取得済みである。
- OBS 接続は `Ready` である。
- 対象入力は `image_source` で、スロットの管理対象と一致する。
- 既存入力の現在 `file` と、transform 管理時の現在 transform を読み取れる。
  読み取りに失敗した場合は変更せず、新規作成途中の入力は後始末する。

### 10.2 アルゴリズム

```text
apply(slot, target_asset):
  1. slot mutex を取得。取得できなければ BUSY を返す
  2. target_asset が slot に属し、ファイルが存在することを確認
  3. 現在の OBS file と source kind を取得
  4. target_asset == current_asset かつ OBS file も一致なら AlreadyApplied
  5. apply-intent.json を phase=prepared で原子的に保存
  6. OBS の file を target_asset の絶対パスへ設定
  7. OBS settings を読み戻し、正規化したパスを比較
  8. 読み戻し不一致/曖昧なら復旧判定へ移る
  9. history と設定の currentAssetId を原子的に保存
 10. apply-intent.json を削除
 11. Applied イベントを発行
```

手順 9 の保存に失敗した場合:

1. OBS `file` を手順 3 の旧パスへ戻す。
2. 読み戻して旧パスへの復帰を確認する。
3. 成功なら `PERSIST_FAILED_ROLLED_BACK` を返し、UI は旧画像維持を表示する。
4. 失敗または確認不能なら `Uncertain` とし、再適用・OBS 表示・再起動案内を出す。

手順 6 の呼び出しがタイムアウトでも、OBS 側で反映済みの可能性がある。直ちに
再送せず、まず settings を読み戻す。読み戻し不能なら旧パスへ戻す試行をする。

### 10.3 ジャーナル

```json
{
  "operationId": "uuid",
  "slotId": "uuid",
  "fromAssetId": "uuid-...",
  "fromFile": "/managed/.../old.png",
  "fromTransform": {
    "positionX": 0.0,
    "positionY": 0.0,
    "boundsType": "OBS_BOUNDS_NONE"
  },
  "toAssetId": "uuid-...",
  "toFile": "/managed/.../new.png",
  "toTransform": {
    "positionX": 960.0,
    "positionY": 540.0,
    "boundsType": "OBS_BOUNDS_NONE"
  },
  "phase": "prepared",
  "createdAt": "2026-12-08T12:00:00Z"
}
```

`phase` は `prepared`, `obs_applied`, `persisted` を持つ。ジャーナルは 1 回の適用
だけを表し、新しい適用前に残存ジャーナルがあれば復旧を完了してから進む。
ジャーナルが参照するアセットは削除対象にしない。`fromTransform` と
`toTransform` は古いジャーナルとの互換性のため省略可能とする。ファイルだけでなく
transform も OBS と設定のどちらへ回復するかをジャーナルから決める。

### 10.4 再起動時の復旧

| 観測結果 | 動作 |
|---|---|
| OBS file == `toFile`、設定 current == `toAssetId` | `toTransform` を反映し、ジャーナルを削除して整合 |
| OBS file == `toFile`、設定 current == `fromAssetId` | `toTransform` と設定 current を回復 |
| OBS file == `fromFile`、設定 current == `fromAssetId` | `fromTransform` を復元してジャーナルを破棄 |
| OBS file が不一致で書き戻し不能 | `Uncertain` とし、自動で再配信しない |
| 対象ソースが消失 | `NeedsAttention` とし、再作成・再登録を求める |

### 10.5 二重送信と冪等性

- スロット Mutex と Controller 全体の画像操作 Mutex が取得できた場合だけ適用する。
  待機キューには積まず `BUSY` を返す。
- 同じアセットを再適用した場合は OBS を変更せず `AlreadyApplied` を返す。
- 連打時は UI がボタンを無効化し、バックエンドも `BUSY` で防ぐ。
- 適用完了イベントには `operationId` を含め、UI が同じ完了を重複表示しない。

## 11. 配信操作

- `start_stream` は OBS の状態を取得し、`Idle` または `Error` からのみ要求する。
- 開始要求後は OBS の `LIVE` イベントまで `Starting` とする。
- `stop_stream` は `Live` または切断後に状態が不明な `Unknown` から要求し、停止確認まで
  `Stopping` とする。`Unknown` を許可するのは、再接続を待つだけで停止操作が
  できなくなる状態を避けるためである。OBS が応答しなければ `Error` として表示する。
- 配信開始・停止は Controller 全体の操作 Mutex で直列化し、処理中の別要求は
  `BUSY` とする。UI のボタン無効化だけに依存せず、OBS API の二重呼び出しを防ぐ。
- OBS 側で開始・停止された場合もイベントを正として状態を更新する。
- NicoFlow 自身の更新確認と更新インストールは、Studio 配信 phase が `Starting`、
  `Live`、`Stopping`、`Unknown` の間は実行しない。`Idle` と `Error` では実行可能とし、
  OBS の更新確認その他のモーダルを自動操作しない方針とは分離する。
- NicoFlow の正常終了時は所有 OBS の `Child` へ正常終了を要求して待機し、必要な場合だけ
  強制終了する。`stop_stream` は呼ばず、所有していない OBS プロセスへは影響させない。
  所有 OBS の配信はプロセス終了とともに終わる。
- OBS プロセスの終了を検出したら `Stopped` と `StreamError` を別イベントで通知する。
- 配信開始時に画像パスやストリームキーをログへ出さない。

## 12. UI 設計

### 12.1 状態モデル

```js
const studio = {
  revision: 0,
  obs: { phase: "stopped", scene: null, message: null },
  stream: { phase: "idle", elapsedMs: 0, kbps: null, droppedFrames: null },
  image: {
    activeSlotId: null,
    slots: [],
    apply: { kind: "idle" },
  },
};
```

`revision` が現在値以下のイベントは破棄する。コマンド応答とイベントが競合した場合は
大きい `revision` を採用する。

### 12.2 操作

| UI | コマンド | 無効条件 |
|---|---|---|
| 配信を準備 | `studio_prepare` | OBS 接続処理中 |
| 配信開始 | `studio_start_stream` | `Starting`, `Live`, `Stopping` |
| 配信終了 | `studio_stop_stream` | `Idle`, `Starting`, `Stopping` |
| 画像を変更 | dialog 後 `studio_import_image` → `studio_apply_image` | 同一スロット適用中 |
| 履歴から戻す | `studio_restore_image` | 同一スロット適用中 |
| OBS を表示 | `studio_show_obs` | なし |

### 12.3 画像選択とドロップ

- ファイル選択は WebView 内の `<input type="file">` を使い、`File.arrayBuffer()`
  で得た bytes を `studio_import_image` へ渡す。バックエンドはパスを受け取らない。
- ドラッグ＆ドロップもブラウザの `File` API で bytes を取得する。`File.name` は
  履歴表示用の入力として扱い、ローカルパスとして解決しない。
- 複数ドロップは最初の1件だけを受け付け、2件目以降は無視したことを表示する。
- 選択直後にサムネイルを出し、状態を `Importing` → `Applying` → `Applied` と更新する。
- 失敗時は前画像のサムネイルを残し、再試行と OBS 表示を提示する。
- 適用中も配信開始・停止など独立操作を妨げない。画像操作だけをスロット単位で無効化する。
- プレビューは AssetId から生成した data URL を使い、管理ディレクトリの絶対パスを
  UI や IPC 応答へ含めない。

### 12.4 表記

- 状態は「OBS」「配信」「画像」の3行以上に分ける。
- API エラーコードをそのまま表示せず、日本語の行動可能な文言にする。
- OBS 設定を開く必要がある場合は `OBS を表示` を同じ画面内に置く。
- ストリームキー、WebSocket パスワード、フルパス、トークンを表示しない。

## 13. エラーコード

| code | ユーザー向け概要 | 復旧 |
|---|---|---|
| `OBS_NOT_FOUND` | OBS が見つからない | インストール先確認、手動設定 |
| `OBS_NOT_RUNNING` | OBS が起動していない | 起動、再試行 |
| `OBS_AUTH_FAILED` | OBS に接続できない | OBS を表示して設定確認 |
| `OBS_VERSION_UNSUPPORTED` | 対応外バージョン | OBS 更新案内 |
| `OBS_DISCONNECTED` | 接続が切れた | 自動再接続 |
| `SOURCE_NOT_FOUND` | 管理対象ソースが無い | 再作成、再登録 |
| `SOURCE_KIND_MISMATCH` | 画像ソースではない | 再登録 |
| `IMAGE_FORMAT_UNSUPPORTED` | PNG / JPEG ではない | 別ファイル |
| `IMAGE_TOO_LARGE` | サイズ・寸法超過 | 縮小 |
| `IMAGE_CORRUPT` | 画像を読み込めない | 別ファイル |
| `IMAGE_STORE_WRITE_FAILED` | 保存できない | 容量・権限確認 |
| `IMAGE_APPLY_FAILED` | 適用できない | 再試行、OBS 表示 |
| `IMAGE_APPLY_UNCERTAIN` | 反映状態を確認できない | 再適用、OBS 表示 |
| `CONFIG_WRITE_FAILED` | 設定を保存できない | 保存先確認 |
| `BUSY` | 同じ画像を処理中 | 完了後に再試行 |
| `STREAM_START_FAILED` | 配信開始失敗 | OBS の配信設定確認 |
| `STREAM_STOP_FAILED` | 配信停止失敗 | OBS を表示 |

IPC のエラー envelope は次に固定する。

```json
{
  "code": "IMAGE_APPLY_UNCERTAIN",
  "message": "画像の反映状態を確認できません。OBS を表示して状態を確認してください。",
  "safeMessage": "画像の反映状態を確認できません。OBS を表示して状態を確認してください。",
  "retryable": true,
  "slotId": "uuid",
  "operationId": null
}
```

`message` と `safeMessage` は同じユーザー向け文言とし、内部エラー、秘密値、
フルパスを IPC へ返さない。診断に必要な詳細は秘密値を除去した内部ログだけに残す。

## 14. ログと秘匿情報

- 構造化ログの主キーは `operation_id`, `slot_id`, `asset_id`, `connection_epoch`。
- 画像は `asset_id` と SHA-256 の先頭12文字だけを記録する。
- 元ファイル名と絶対パスは既定で記録しない。診断の明示操作でもマスクする。
- Studio と既存コメント用 OBS transport は OBS の設定ファイルを読まず、WebSocket
  パスワードを取得・保存・表示・ログ出力しない。ローカル WebSocket は認証無効で
  運用し、認証が要求された場合は接続を失敗させて `NeedsAttention` と
  `OBS を表示` を返す。
- ストリームキーと YouTube OAuth 情報は NicoFlow へ取り込まない。
- overlay token は `AppState` 起動時に生成する短命値とし、設定ファイル、バックアップ、
  IPC snapshot、DOM、アクセシビリティツリーへ保存・表示しない。プレビューは token を
  含まない `/preview` と同一オリジン限定 WebSocket を使い、手動設定用 URL はユーザーが
  `OBS 用 URL をコピー` を明示した瞬間だけクリップボードへ渡す。
- 旧 v2 設定に残る `server.token` は読み込み時に除去する。移行バックアップは token を
  除いた JSON を書き、元の未知バージョン設定は上書きしない。
- HTTP エラー本文や OBS 応答をそのままログへ出さず、最大長と機密キーを検査する。
- 自動準備、サムネイル生成、履歴削除の失敗は、`std::io::Error` の文字列をそのまま
  出さず、固定 error code、safe message、または `ErrorKind` だけを記録する。
- ユーザーがログを開く操作を提供し、保存先を説明する。

## 15. 性能設計

- 画像ファイルのコピー・ハッシュ・デコードは `spawn_blocking` で実行する。
- OBS 適用は取り込み完了後 1.5 秒以内を p95 目標とする。
- 適用中の OBS 読み戻しは短いポーリングとし、UI をブロックしない。
- 20 MiB の上限を超えるファイルは読み込まない。
- サムネイル生成は最大 512 px の長辺とし、UI 表示用に JPEG を使う。
- 履歴読み込みはスロット単位で遅延し、起動時に全画像をデコードしない。
- イベントは 100 ms 以内にまとめ、每秒の高頻度更新で DOM を再構築しない。

## 16. テスト可能な境界

- `ObsImageTransport` の mock で、OBS を起動せず成功・失敗・タイムアウトを再現する。
- `ImageStore` のルートを一時ディレクトリへ差し替える。
- 時計、乱数、ファイル rename、rename 後 fsync を注入可能にする。
- `ObsWindowControl` の fake で、所有PIDと非所有PIDの挙動を検証する。
- `ObsWindowControl` の fake で、モーダル疑いが `NeedsAttention` になり、配信中でも
  start / stop を呼ばず、解消後に `Ready` と `Live` へ戻ることを検証する。
- 設定保存と履歴保存を別々に失敗させ、ロールバック経路を検証する。
- 実 OBS 結合テストは Phase 6 の手動・限定公開配信で行う。

## 17. 設計上の追加決定

| ADR | 決定 |
|---|---|
| ADR-008 | 画像は per-slot の不変世代とし、同一スロット内の同一 SHA-256 は再利用する |
| ADR-009 | 適用前に `apply-intent.json` を書き、再起動時に OBS 実状態と照合する |
| ADR-010 | OBS 設定保存失敗時は旧パスへ戻し、戻せない場合だけ `Uncertain` とする |
| ADR-011 | 既存画像ソースの transform 管理は登録時に明示同意を得る |
| ADR-012 | OBS 制御は Studio 専用 trait に隔離し、既存のコメント用 transport を再利用しない |
| ADR-013 | OBS の非表示は所有PIDに対する最小化だけを許可し、失敗時は表示を維持する |
| ADR-014 | OBS 更新その他のモーダルは自動操作せず、対象PIDを表示できるまで `NeedsAttention` とする |
| ADR-015 | `boundsType=none` では bounds の幅・高さを省略し、OBS の入力検証エラーを避ける |
| ADR-016 | 画像選択は dialog のパスではなく WebView の File bytes を IPC で渡す |
| ADR-017 | プレビューは AssetId から data URL を作り、管理画像の絶対パスを返さない |
| ADR-018 | macOS のウィンドウ操作は PID を限定した `osascript`/JXA と System Events を使う |
| ADR-019 | Windowsのウィンドウ操作はWin32 APIを直接呼び、対象PIDのOBSメインウィンドウだけを操作する。実機で復旧を確認済み |
| ADR-020 | Studio IPC のエラーは安全な固定 envelope だけを返し、内部エラー文字列を公開しない |
| ADR-021 | スロット管理と reconciliation は MVP では `controller.rs` にまとめる |
| ADR-022 | NicoFlow 更新の確認・インストールは Studio 配信 phase の `Starting` / `Live` / `Stopping` / `Unknown` を抑止条件にする |
| ADR-023 | overlay token はプロセス内だけに保持し、プレビューは token 非含有 URL と同一オリジン WebSocket、手動 OBS 設定は明示的な一時コピーだけを許可する |

### 17.1 実装差分

| 項目 | 設計時の想定 | 実装 | 理由・影響・代替 |
|---|---|---|---|
| ファイル選択 | Tauri dialog から絶対パスを渡す | WebView File API の bytes を渡す | パスを IPC へ露出せず Tauri plugin 追加を避ける。20 MiB 上限でメモリ影響を限定する。大容量化時は認可付き一時トークン方式へ変更する |
| 画像プレビュー | 管理パスを画像 URL に使う | AssetId 指定で data URL を返す | 絶対パスを UI へ出さない。base64 の一時メモリを使う。大量表示時は専用プロトコルへ置換する |
| macOS 非表示・前面化 | OS 公式 API または安全な代替 | PID 限定の `osascript`/JXA で `NSRunningApplication.hide` / `unhide` / `activateWithOptions(3)` | System EventsのAutomation権限に依存せず、最小化ウィンドウを直接操作しない。OBSのモーダルやボタンは自動操作しない |
| OBS モーダル検知 | OS ダイアログを直接操作せず状態を要求 | macOS は CoreGraphics、Windows は user32 で可視ウィンドウ情報を読む | 画面収録権限等で title が取れない場合は `Unknown` として誤検知を避ける。ヒューリスティックの実機受入は Phase 6 に残す |
| モーダル表示復旧 | 検出時に OBS を自動前面化 | `NeedsAttention` と `OBS を表示` を提示 | ユーザー起動 OBS の意図しない前面化を避け、ダイアログを自動操作しない。復旧は明示操作にする |
| Windows ウィンドウ操作 | Phase 0 で方式確定 | Rustからuser32 APIを直接呼ぶ | PowerShell `Add-Type` 子プロセスが終了せず表示操作が待機したため。GDI/Qt補助ウィンドウを除外し、Windows 11 / OBS 33.0.3で所有OBSの自動最小化・表示復旧・最後のウィンドウ消失競合からの復旧を実機確認 |
| エラー IPC | 内部エラーと user message を併記 | 安全な `message` / `safeMessage` と code のみ | フルパスや OBS 応答を漏らさない。詳細診断は内部ログへ分離する |
| モジュール分割 | `image_slot.rs`、`reconcile.rs` | `controller.rs` 内の private 処理 | 適用排他と読み戻し順序を一体で維持する。安定後に分割する |
| OBS version gate | `obws` の既定 OBS 30.2+ 判定 | 既定 gate を無効化し、OBS 28+ / WebSocket 5+ を明示検証 | 製品要件の OBS 28 以降を満たす。Windows実機の28.1.2 / 30.2.3 / 31.1.2 / 33.0.3で対象APIをPass。29 / 32は未検証 |
| 適用ジャーナル | file と current asset の復旧 | from/to transform も保存・復旧 | transform 変更を伴う適用でも再起動後に画像と配置を一致させる。古いジャーナルは transform なしを許容する |
| transform 要求 | fit で算出した位置とスケールだけを送る | 読み戻した alignment / bounds も保持し、`none` では bounds 寸法を省略 | 既存配置を不必要に変えず、OBS の `RequestFieldOutOfRange` を避ける。未対応 bounds mode は実機差として扱う |
| 起動順序 | Studio と既存 OBS 設定を独立起動 | feature flag 有効時だけ Studio 準備後に旧設定を直列実行。UI で有効化した場合も直ちに準備 | NicoFlow 起動 OBS への接続競合を避ける。無効時は既存動作をそのまま維持する |
| OBS バックグラウンド起動 | OS ごとに個別実装 | Windows は `--minimize-to-tray`、macOS は通常起動して接続後に `NSRunningApplication.hide`。状態遷移と `OBS を表示` は共通 | macOSの`--minimize-to-tray`は通常ウィンドウを生成せず復旧不能、System Eventsの最小化解除はAutomation待ちになる実機結果があるため、外から見た挙動だけを揃える |
| NicoFlow 更新 | ソース配信中だけ更新を抑止 | Studio 配信 phase も抑止対象へ追加 | 配信中の再起動・インストールを避ける。OBS 自体の更新モーダルは引き続き自動操作しない |
| 失敗ログ | 元の OS エラーを記録 | code / safe message / error kind だけを記録 | パスや OS 固有文字列の漏えいを防ぐ。詳細原因の切り分けは再現テストと固定コードで行う |
| WebSocket 認証 | OBS 設定からパスワードを取得して認証 | OBS 設定を読まず、認証無効の `127.0.0.1:4455` だけへ接続 | 明示された「WebSocket パスワードを取得しない」要件を優先する。認証ありの自動設定は `NeedsAttention` となり、ユーザーが OBS 側で認証を無効化するか手動設定を使う。将来も認証を残す必要がある場合は、パスワードを NicoFlow が取得しない外部認証ブローカーを別途設計する |
| overlay token | 設定 v2 に保存し、プレビューにも同じ token 付き URL を使う | 起動ごとの UUID をメモリだけに保持。プレビューは `/preview`、手動 OBS 設定は明示操作時の一時コピー | token の保存・表示とアクセシビリティ露出をなくす。設定バージョンは 2 のまま、読み込み時に旧 `server.token` を除去し、sanitize 済みバックアップを作る。既存 OBS ソースは起動時に新 URL へ更新する |
