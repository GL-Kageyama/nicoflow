# NicoFlow 第3版 OBS 動画配信 詳細設計

| 項目 | 内容 |
|---|---|
| 状態 | Draft 2.0（実装反映、macOS display / window・30分18秒限定公開配信Partial Pass、限定公開チャット・ログアウト視聴Pass、実音声/A-V Blocked、Windows 11 / OBS 33結果を追記） |
| 親文書 | [第3版 OBS 動画配信 要件定義](OBS_VIDEO_STREAMING.md) |
| 実装計画 | [第3版 OBS 動画配信 実装計画](OBS_VIDEO_STREAMING_IMPLEMENTATION_PLAN.md) |
| テスト計画 | [第3版 OBS 動画配信 テスト計画](OBS_VIDEO_STREAMING_TEST_PLAN.md) |
| 既存仕様 | [OBS Hidden Studio 設計・仕様書](OBS_HIDDEN_STUDIO.md) |
| 既存詳細設計 | [OBS Hidden Studio 詳細設計](OBS_HIDDEN_STUDIO_DETAILED_DESIGN.md) |
| 対象ブランチ | `codex/obs-video-streaming-v3` |
| 基準 commit | `9af4cbffe5b2ec31df04b5843d7690a0f04c2ec289e906db818ae95272cd10f1` |
| 最終更新 | 2026-12-13 |

## 1. 本書の目的

本書は [第3版 OBS 動画配信 要件定義](OBS_VIDEO_STREAMING.md) の Must 要件を、
実装者が追加判断なしで作業できる粒度へ落とす。

設計の基本方針は次のとおり。

- OBS は引き続き別プロセスの映像・音声・合成・配信エンジンとする。
- NicoFlow は OBS WebSocket API の必要範囲だけを制御する。
- v3.0 は配信前の映像・音声構成だけを変更できる。
- 配信中の変更はマイクミュートと既存画像スロットの file 差し替えだけとし、
  映像ソース切替は v3.1 へ延期する。
- 既存 v2 のコメント、画像、NG、スーパーチャット、リプレイ、診断を維持する。
- `studio.enabled=false` と `studio.video.enabled=false` を独立した安全弁とする。

要件 ID の正は親文書とする。本書で追加する設計識別子は `VDD-*`、
実装判断は `VADR-*` とする。

## 2. 設計で確定した事項

### 2.1 VADR-001: v3.0 の映像入力は NicoFlow 新規作成だけ

v3.0 で NicoFlow が設定変更できる映像・マイク入力は、NicoFlow が新規作成し、
入力 UUID と所有状態を保存した Managed ソースだけとする。

ユーザーが既存 OBS で作成したカメラ、画面、ゲーム、音声ソースは変更しない。
それらを使いたい場合は、ユーザー自身が選択したベースシーン内で引き続き使用するか、
`OBS を表示` から OBS 上で編集する。

理由:

- 既存ソースの用途、音声トラック、transform、他シーンからの共有関係を
  NicoFlow が完全には推測できない。
- 既存ソースの明示登録を追加すると、管理所有、解除、旧設定復帰、
  二重音声確認、名前変更追跡が v3.0 の範囲を超えて増える。
- 新規 Managed ソースだけなら、失敗時に削除・復元できる対象を UUID で限定できる。

### 2.2 VADR-002: 専用シーンはラッパーシーンとする

NicoFlow は `NicoFlow Studio` を基本名とする Managed シーンを作り、
利用者が選んだ既存シーンをベースシーンとして内包する。既存ベースシーンの
ソース、transform、音声設定そのものは複製・編集しない。

専用シーン内の重なり順は上から次の順に固定する。

```text
上
  NicoFlow コメントブラウザ
  NicoFlow 管理画像（imageSlots の配列順、後ろの要素ほど上）
  カメラ重ね表示（任意）
  プライマリ映像
  ベースシーン（必須）
下
```

Managed マイクは音声専用の Managed source として扱う。選択したマイクが base scene
の合成グラフに含まれない場合は、配信音声へ参加できるよう wrapper に音声専用の
scene item を 1 件だけ追加する。base scene に同じ input UUID が既に含まれる場合は
wrapper へ重複追加しない。既存 audio input、volume、audio track、filter は変更しない。

### 2.3 VADR-003: v2 からの初回移設は明示同意を必須にする

v2 ではコメントと管理画像が現在シーンまたは設定済みシーンへ直接置かれている。
これを無断で移動すると、既存シーンの見た目と配信構成を変えてしまう。

初回の動画準備時だけ、対象ソースが対象 scene に直接存在するかを確認する。
存在する場合は `MIGRATION_REQUIRED` として準備を停止し、次の内容を表示して
1回だけ確認を求める。

- 対象は NicoFlow のコメントと、設定済み画像スロットに限る。
- 対象シーンアイテムをベースシーンから外し、専用シーンへ同じ入力ソースの
  scene item として追加する。
- 入力ソースそのもの、ベースシーン、他のシーン、transform の元設定は削除しない。
- 元のシーンアイテム位置、transform、enabled 状態を復旧ジャーナルへ保存する。
- 画像スロットの `ImageSlotConfig.sceneName` は wrapper 名へ変更し、
  OBS の移設と設定保存を同一トランザクションで完了させる。
- 設定保存に失敗した場合、OBS の scene item と `sceneName` を元へ戻す。
- 同意しなければ OBS を一切変更せず、動画準備を開始しない。

対象ソースが入れ子シーンまたは group 経由で見つかった場合、ユーザーの別シーンや
group を編集しないため自動移設しない。`BASE_SCENE_NESTED_CONFLICT` として
`OBS を表示` を提示し、ベースシーンの変更を利用者に委ねる。

### 2.4 VADR-004: `video.enabled` の無効化は2段階で v2 構成へ戻す

`studio.video.enabled=false` は即時に OBS や配信を変更しない。

配信中の無効化要求:

1. `disableRequested=true` を原子的に保存する。
2. 新しい動画・画像構成操作を拒否する。
3. 配信、現在の wrapper scene、Managed source、画像 file を変更しない。
4. `VideoPhase=disabling` とし、配信停止後まで処理中であることを表示する。

配信停止後の構成復帰:

1. OBS 接続と停止済み状態を確認する。
2. 初回移設 journal の元 scene、index、transform、enabled を使い、
   NicoFlow 管理のコメント scene item を元 scene へ戻す。移設元 journal がない
   v3 新規コメントは base scene へ戻す。
3. 管理画像 scene item をそれぞれの元 scene へ戻す。v3 で新規作成され、
   移設元 journal がない画像は、利用者が確認済みの base scene へ戻す。
4. 影響した全 `ImageSlotConfig.sceneName` を復帰先 scene 名へ戻す。
5. OBS 読み戻しと設定読み戻しが一致した後だけ `enabled=false`、
   `disableRequested=false` を保存する。
6. 配信前に記録した元 program scene が存在し、利用者が scene を変更していなければ
   元 scene へ戻す。
7. wrapper と Managed source は v3.1 の再準備で再利用できるよう削除しない。

復帰の一部でも失敗した場合は `DISABLE_ROLLBACK_FAILED`、`NeedsAttention`、
`OBS を表示` とし、`enabled=false` を保存しない。成功を捏造せず、次回起動時の
reconcile 対象として journal を残す。

`studio.enabled=false` は v2 と同じく Studio の WebSocket 接続だけを閉じ、
OBS と配信を停止しない。ただし動画の初回移設が残っている場合は、配信停止中に
上記の `video.enabled=false` 構成復帰を完了してから Studio を無効化する。
動画構成が有効なまま配信中に `studio.enabled=false` を要求した場合は、
WebSocket を閉じず `STUDIO_DISABLE_PENDING_STREAM_STOP` を返し、配信停止と
構成復帰を先に行う。v2 構成のままの配信では既存どおり接続だけを閉じ、
配信を維持する。

### 2.5 VADR-005: 音声メーターと A/V 同期補正を v3.0 から外す

v3.0 はマイク入力の作成、ミュート状態、`GetInputMute` の読み戻しだけを扱う。
`InputVolumeMeters` の常時購読、音量調整、音声ミックス、遅延補正は実装しない。

これにより 8 GB Windows 11 での高頻度イベント処理と UI 更新を避ける。
音声が実際に配信へ入ることは限定公開配信の受け入れで確認する。
要件 AUD-07 の音量メーターは v3.0 の Must ではない。

### 2.6 VADR-006: 既存ベースシーンを準備時の必須入力にする

映像を準備するには、利用者が確認した既存 scene を base scene とする。
base scene がない状態では `studio_video_prepare` を実行しない。

- `studio_video_list_base_scenes` は要求時だけ scene の一覧を返す。
- 初回は `GetCurrentProgramScene` の scene を既定候補として強調する。
- 既定候補も永続化や確認済み扱いにせず、利用者の選択操作で `baseScene` を確定する。
- `baseScene` が未設定なら `BASE_SCENE_REQUIRED` を返す。
- wrapper は base scene の代替ではなく、base scene を最下段に内包する。

base scene の選択と wrapper 名の変更は配信中に拒否する。

### 2.7 VADR-007: 画像スロット移設は OBS と設定を原子的に更新する

管理画像の scene item を wrapper へ移すだけでは、既存 image apply が
`ImageSlotConfig.sceneName` の旧 scene を参照して失敗または誤配置になる。
そのため移設対象の全画像スロットについて、次を一つの journal で扱う。

- 元 scene UUID/名前、scene item ID、index、transform、enabled。
- 元 `sceneName` と移設後 wrapper 名。
- wrapper の新規 scene item ID。
- OBS 変更、設定保存、読み戻し、rollback の phase。

OBS 移設後に設定保存が失敗した場合、wrapper item を削除し、元 scene の item と
`sceneName` を復元する。OBS と設定のどちらか一方だけを更新した状態で
`Prepared` にしない。

### 2.8 VADR-008: 配信中の画像操作は既存 file 差し替えだけにする

配信中に許可する画像操作は、準備時に存在したスロットの source UUID、scene item、
transform を変えず、管理アセットの `file` だけを差し替える操作と旧画像復帰に限る。

次は配信中に `IMAGE_COMPOSITION_LOCKED` で拒否する。

- 画像スロットの新規作成
- 既存 `image_source` の新規登録・binding
- source の削除、再作成、名前変更
- `sceneName`、fit、transform、bounds の変更
- wrapper への scene item 追加・削除・並べ替え

これにより配信を再開始せず画像だけを差し替えつつ、配信中の scene 構成を固定する。

### 2.9 VADR-009: 画像スロットも source UUID を保存して追跡する

v2 の `ImageSlotConfig` は `sourceName` だけで image source を解決するため、
OBS 上で同名の別 source が現れた場合や source 名が変更された場合に安全ではない。
v3 では `ImageSlotConfig.sourceUuid: Option<String>` を追加する。

- v2 設定移行時は `sourceUuid=null` を許し、既存 v2 動作を変えない。
- 動画 prepare では `sourceUuid` があれば UUID を正とし、名前へ fallback しない。
- `sourceUuid` がない場合は、`sourceName` と kind=`image_source` が一意に一致した
  1件だけを候補とし、その UUID を設定へ原子的に保存する。
- 同名複数、kind 不一致、保存 UUID 消失では `SOURCE_MISSING` または
  `AMBIGUOUS_IMAGE_SOURCE` とし、名前の類似で別 source を採用しない。
- `sourceUuid` 更新と `sceneName` 移設は同じ journal で rollback できるようにする。

## 3. アーキテクチャ

### 3.1 コンポーネント

```text
┌──────────────────────── Tauri WebView ────────────────────────┐
│ Studio UI                                                     │
│  - v2 の OBS / Stream / Image                                  │
│  - v3 の目的、対象、カメラ重ね、マイク、準備、プレビュー       │
└──────────────────────────┬────────────────────────────────────┘
                           │ Tauri command / studio://state
┌──────────────────────────▼────────────────────────────────────┐
│ StudioController                                              │
│  - 既存 v2 状態機械と排他                                     │
│  - VideoController の呼び出しと StudioSnapshot 合成            │
└───────────────┬───────────────────────────┬───────────────────┘
                │                           │
┌───────────────▼──────────────────┐ ┌──────▼───────────────────┐
│ VideoController                  │ │ 既存 ImageController      │
│  SourceManager                   │ │ ImageStore                │
│  SceneComposer                   │ │ ImageTransport            │
│  PrepareTransaction              │ │                           │
└───────────────┬──────────────────┘ └──────┬───────────────────┘
                │                           │
                └─────────────┬─────────────┘
                              │
┌─────────────────────────────▼─────────────────────────────────┐
│ 共有 OBS 接続 / RPC                                          │
│  - 1 本の制御セッション、接続 epoch、イベント、raw request    │
│  - ImageAdapter / VideoAdapter / OverlayAdapter               │
└─────────────────────────────┬─────────────────────────────────┘
                              │ obs-websocket 5
┌─────────────────────────────▼─────────────────────────────────┐
│ OBS Studio 31 / 33（別プロセス）                              │
└───────────────────────────────────────────────────────────────┘
```

### 3.2 新規モジュール

```text
src-tauri/src/studio/video/
  mod.rs
  controller.rs
  types.rs
  source_manager.rs
  scene_composer.rs
  prepare_transaction.rs
  composition_journal.rs
  capability.rs
  adapter_macos.rs
  adapter_windows.rs
  obs_video_transport.rs
  mock_video_transport.rs
```

| モジュール | 責務 |
|---|---|
| `controller.rs` | 目的、選択、準備、プレビュー、ミュート、復旧の状態機械 |
| `source_manager.rs` | Managed 入力の作成、UUID 追跡、target 設定、読み戻し |
| `scene_composer.rs` | 専用シーン、ベースシーン参照、scene item 順序、初回移設 |
| `prepare_transaction.rs` | 配信前トランザクション、補償処理、開始 gate |
| `composition_journal.rs` | 移設・復旧・再起動時 reconcile |
| `capability.rs` | OBS version、availableRequests、kind、既定設定の判定 |
| `adapter_*` | OS と OBS の入力 kind、許可設定キー、target property の差分 |
| `obs_video_transport.rs` | obws の詳細を閉じ込める本番 transport |
| `mock_video_transport.rs` | 障害注入可能な contract テスト実装 |

既存 `ObsImageTransport` へ動画メソッドを追加しない。既存画像 trait とテストを
維持し、共通部分だけを内部 RPC/connection に寄せる。無理な共通化で v2 の
再接続、epoch、画像適用トランザクションを壊さない。

### 3.3 排他

- 配信開始・停止は既存 `stream_operation_lock` を維持する。
- 動画準備、映像選択、マイク選択は `video_operation_lock` で直列化する。
- 専用シーンの作成・変更・移設は `scene_composition_lock` でも直列化する。
- 画像の `file` 差し替えは scene item を変更しないため、動画 lock と独立させる。
  ただし配信中の構成変更は `scene_composition_lock` を取り、許可された file
  差し替え以外を拒否する。
- 画像ソースの登録、transform 変更、シーン変更は `scene_composition_lock` を共有する。
- プレビューは `preview_lock` と最終取得時刻で制限し、制御 RPC を長時間占有しない。
- Busy 中でも `studio_stop_stream` と `studio_show_obs` は待たせない。

### 3.4 接続

- 制御用 WebSocket は既存 Studio と同様に 1 セッションを共有する。
- すべてのイベントへ `connection_epoch` を付け、再接続前の古いイベントを破棄する。
- 動画の設定変更中に切断された場合は、応答欠落を `Uncertain` とし、成功表示しない。
- 再接続後は設定値ではなく OBS の実状態を読み直して reconcile する。
- 認証が必要な OBS へパスワードを問い合わせない。`NeedsAttention` と
  `OBS を表示` に落とす v2 方針を維持する。

## 4. 設定 v3

### 4.1 schema

`CURRENT_VERSION` を `3` に上げ、`StudioConfig` に `video` を追加する。

```json
{
  "version": 3,
  "studio": {
    "enabled": true,
    "video": {
      "enabled": false,
      "disableRequested": false,
      "consentVersion": null,
      "consentedAt": null,
      "purpose": null,
      "baseScene": null,
      "wrapperScene": null,
      "primary": null,
      "cameraOverlay": null,
      "microphone": null,
      "cameraOverlayPreset": "bottom_right"
    }
  }
}
```

```rust
pub struct VideoConfig {
    pub enabled: bool,
    pub disable_requested: bool,
    pub consent_version: Option<String>,
    pub consented_at: Option<String>,
    pub purpose: Option<VideoPurpose>,
    pub base_scene: Option<ObsSceneRef>,
    pub wrapper_scene: Option<ObsSceneRef>,
    pub primary: Option<ObsManagedSourceRef>,
    pub camera_overlay: Option<ObsManagedSourceRef>,
    pub microphone: Option<ObsManagedSourceRef>,
    pub camera_overlay_preset: CameraOverlayPreset,
}

pub struct ObsSceneRef {
    pub uuid: String,
    pub name: String,
}

pub struct ObsManagedSourceRef {
    pub uuid: String,
    pub name: String,
    pub kind: VideoSourceKind,
    pub role: VideoSourceRole,
    pub ownership: SourceOwnership,
}

pub struct ImageSlotConfig {
    // 既存 v2 field は維持する。
    pub source_name: String,
    pub source_uuid: Option<String>,
    // sceneName は wrapper 移設時に同時更新する。
    pub scene_name: String,
}
```

`ownership` は v3.0 では常に `managed` だが、schema の意味を明示し、
将来の Bound 追加時に v3 設定を読み直せるようにする。

### 4.2 保存しない情報

次は NicoFlow の設定へ保存しない。

- ウィンドウ名、アプリ名、ディスプレイ表示名
- カメラ・マイクの表示名
- target property の raw value
- スクリーンショット
- OBS のストリームキー、WebSocket パスワード、overlay token
- フルパス

映像・音声の選択値は OBS の Managed 入力設定へ保存し、NicoFlow 側は UUID と
内部 kind、role だけを保持する。UI の選択肢名は target 一覧取得の応答として
一時的に返し、永続化しない。

### 4.3 v2 から v3 への移行

1. 読み込んだ raw JSON の `version` を確認する。
2. `version > 3` は上書きせず読み込み拒否する。
3. v2 は `config.v2.bak` へ raw JSON を保存してから v3 へ移行する。
4. `studio.video` がない場合は、上記の安全な既定値を追加する。
5. `studio.enabled`、画像スロット、OBS 設定は変更しない。
6. 移行後の typed config を validate し、不正なら元ファイルを上書きしない。
7. v1 は v1→v2→v3 と同じ結果になるよう、単一の移行関数で連鎖させる。

移行だけでは OBS を起動せず、映像・音声権限も要求しない。

### 4.4 検証

- `enabled=false` では映像選択の未完成を許可する。
- `disable_requested=true` は `enabled=true` の構成復帰待ちだけに許可する。
- `enabled=false` は復帰完了後にだけ永続化し、その時点で
  `disable_requested=false` とする。
- `enabled=true` でも選択途中を許可する。準備時だけ完全性を要求する。
- source UUID は空でなく、制御文字を含まず、長さ 1〜128 とする。
- 同じ UUID を primary、cameraOverlay、microphone に重複指定できない。
- `primary.role=primary`、`cameraOverlay.role=cameraOverlay`、
  `microphone.role=microphone` を必須とする。
- primary kind と purpose を一致させる。
- camera overlay は camera 以外の purpose でだけ有効とする。
- microphone kind は microphone だけを許可する。
- `ImageSlotConfig.sourceUuid` は未設定を許可するが、設定済みなら UUID 形式と重複を検証する。
- base scene と wrapper scene は UUID が異なる。
- preset は既定 4 種のいずれかとする。
- scene/source name は表示用上限 200 文字とし、制御文字を拒否する。

## 5. ランタイム型

### 5.1 snapshot

`StudioSnapshot.video` を追加する。revision は既存どおり Studio 全体で単調増加する。

```rust
pub struct VideoSnapshot {
    pub phase: VideoPhase,
    pub capabilities: VideoCapabilitySnapshot,
    pub purpose: Option<VideoPurpose>,
    pub selection: VideoSelectionSnapshot,
    pub selection_revision: u64,
    pub previewed_revision: Option<u64>,
    pub disable_requested: bool,
    pub composition: VideoCompositionSnapshot,
    pub operation: VideoOperationSnapshot,
    pub microphone_muted: Option<bool>,
    pub preview: VideoPreviewStatus,
    pub message: Option<String>,
}
```

```text
VideoPhase
  disabled
  unsupported
  needs_consent
  needs_selection
  ready
  needs_preview
  preparing
  prepared
  disabling
  needs_attention
  failed
  uncertain
```

`live` は `VideoPhase` に持たせず、既存 `stream.phase` を正とする。
映像変更可否は `stream.phase` と準備状態の組み合わせで判定する。

`selectionRevision` は目的、base scene、primary、camera overlay、preset の
意味ある変更ごとに単調増加する。`previewedRevision` は wrapper preview が
その revision と現在の `connection_epoch` で成功した時だけ更新する。
マイク選択と mute は映像 preview の revision を無効化しない。

`VideoOperationSnapshot` は画像と同じ正直な表現を使う。

```text
idle
probing
applying
auto_previewing
applied
restoring_v2
failed { code, previous_preserved }
uncertain { code }
```

プレビューの JPEG data URL は snapshot に含めない。revision ごとの巨大イベント増加と
画面内容の履歴化を避けるため、`studio_video_preview` の応答だけに含める。

### 5.2 event

既存 `studio://state` の `StudioEvent { revision, snapshot }` に `video` を含める。
動画専用 event は増やさない。フロントは 1 reducer で OBS、配信、画像、動画を
同じ revision で適用する。

### 5.3 target 候補

target 一覧は要求時だけ返す短命な catalog とする。

```rust
pub struct SceneOption {
    pub selection_id: String,
    pub label: String,
    pub is_current_program_scene: bool,
}

pub struct CaptureTargetOption {
    pub selection_id: String,
    pub label: String,
    pub available: bool,
}
```

- `selection_id` は backend が生成する短命な UUID で、OBS の raw value を含まない。
- label は UI 表示だけに使い、通常ログ、診断、設定、commit に保存しない。
- catalog は 5 分または目的変更・再接続で失効する。
- UI から任意の settings JSON を受ける IPC は作らない。
- base scene catalog も同じ短命 ID 方式とし、UI から raw scene UUID を受け取らない。

`GetInputPropertiesListPropertyItems` は対象 input を必要とするため、catalog 作成時に
候補入力が未作成なら staged Managed input を作る。これは target 値を列挙するだけで、
scene item はまだ作らない。

staged Managed input のライフサイクル:

1. `video-selection-intent.json` を `creating` で原子的に保存する。
2. role 用の Managed input を `CreateInput` し、応答 UUID を journal に保存する。
3. その UUID と adapter が許可した target property 名に対してだけ
   `GetInputPropertiesListPropertyItems` を呼ぶ。
4. 利用者が target を選んだとき、selection ID を OBS raw value へ戻し、
   staged input の許可 property だけへ書き込んで読み戻す。
5. 読み戻しに失敗した場合、旧 settings へ戻し、選択を確定しない。
6. 利用者が target を選んだ後も staged input を保持する。
7. prepare 時は同じ UUID の input を再利用し、重複作成しない。
8. 目的・role の取消、catalog の 5 分失効、OBS 切断、アプリ終了時は、
   scene item と設定に採用されていない staged input だけを UUID 一致で削除する。
9. プロセス終了時は起動時 reconcile で journal と OBS 実状態を比較し、
   今回作成した未採用 input だけを削除する。

staged input の作成自体がカメラ、画面、マイクの権限確認を誘発し得るため、
利用規約への同意後、利用者が対象一覧を要求した操作でのみ開始する。自動作成や
起動時先読みは行わない。

## 6. Capability

### 6.1 動画対応判定

既存 Studio は OBS 28 以降で動く。動画機能だけは次をすべて満たす場合に有効とする。

- OBS major version が 31 または 33
- `GetVersion.availableRequests` が必要 request を含む
- 入力 UUID を取得・追跡できる
- scene の UUID を取得できる
- 必要な入力 kind が `GetInputKindList(false)` に存在する
- `GetInputDefaultSettings` が成功する
- target catalog が安全な adapter では、選択した purpose に必要な target property の
  `GetInputPropertiesListPropertyItems` が成功する
- target catalog が安全でない adapter では、利用者が OBS UI で対象を確定し、
  NicoFlow が許可 property の非空値だけを読み戻して managed source を採用できる
- JPEG の `GetSourceScreenshot` が利用できる
- OS 別 adapter が kind と設定キーを確定できている

必要 request の例:

```text
GetVersion
GetInputList
GetInputKindList
GetInputDefaultSettings
GetInputSettings
SetInputSettings
CreateInput
RemoveInput
GetInputPropertiesListPropertyItems
CreateScene
RemoveScene
GetSceneList
GetSceneItemList
GetGroupSceneItemList
GetSceneItemSource
CreateSceneItem
RemoveSceneItem
SetSceneItemIndex
GetSceneItemTransform
SetSceneItemTransform
GetCurrentProgramScene
SetCurrentProgramScene
StartStream
StopStream
GetStreamStatus
GetInputMute
SetInputMute
GetSourceScreenshot
```

いずれかが欠ける場合、`capabilities.supported=false` と理由コードを返し、
v2 のコメント、画像、配信操作は継続する。

`obws 0.14` の型定義では `CreateInput` が `inputUuid`、`CreateScene` が
`sceneUuid` を返し、scene item の `isGroup` と `list_group` が利用できる。
OBS 33.0.3 / macOS 27.0.1 ではUUID、scene item source、nested sceneを実測済みで、
OBS 31の実応答はPhase 0で追加確認する。

macOS OBS 33.0.3のPhase 0では、`screen_capture` に対する
`GetInputPropertiesListPropertyItems` が `display_uuid`、`display`、`monitor_id`、
`window` の全候補で復号エラーとなり、直後にobs-websocketがクラッシュした。
そのためmacOS screen purposeでは `GetInputPropertiesListPropertyItems` を再実行しない。
代わりに利用者がOBS UIで `screen_capture` の対象を確定し、NicoFlowは許可された
target propertyが非空であることだけを確認して managed source として採用する。
候補一覧とraw valueはNicoFlowへ返さない。この経路を実装済みのため、必要な
`screen_capture` kindと共通requestが揃う環境では `supported=true` とする。

この制約はcamera、microphone、Windows purposeのcapabilityを同時に無効化しない。
capabilityはpurpose単位で評価し、target catalogの可否とpurpose自体の可否を
混同しない。

### 6.2 OS adapter

adapter は OBS の kind 名と target property の差分を閉じ込める。

| OS | 目的 | kind 候補 | 主な target property |
|---|---|---|---|
| macOS | カメラ | `macos-avcapture` | `device` |
| macOS | ディスプレイ | `screen_capture` | `type=0`, `display_uuid` |
| macOS | ウィンドウ | `screen_capture` | `type=1`, `window` |
| macOS | マイク | `coreaudio_input_capture` | `device_id` |
| Windows | カメラ | `dshow_input` | `video_device_id` |
| Windows | ディスプレイ | `monitor_capture` | `monitor_id` |
| Windows | ウィンドウ | `window_capture` | `window` |
| Windows | ゲーム | `game_capture` | `window`, `capture_mode` |
| Windows | マイク | `wasapi_input_capture` | `device_id` |

この表は Phase 0 の実機結果で確定する。実機で property 名が異なる場合、
adapter だけを修正し、Controller と frontend の契約を変えない。

### 6.3 設定の許可制

frontend から OBS の任意設定 JSON を受け取らない。adapter が許可した
target property と、次の固定安全設定だけを overlay する。

- カメラの埋め込み音声を無効化できる場合、その指定
- 画面キャプチャで OBS 自身を除外できる場合、`hide_obs=true`
- カーソル表示の既定値
- 既定の解像度・FPS は OBS の既定または既存値を維持し、v3.0 では変更しない

`DefaultSettings` を基礎にし、設定書き込み後に許可キーを読み戻す。
読み戻し不一致は `SOURCE_SETTINGS_UNVERIFIED` とし、旧設定へ戻す。

### 6.4 Windows Game Capture

`game_capture` の作成・設定・読み戻しが失敗した場合、ウィンドウキャプチャや
ディスプレイへ自動で切り替えない。`GAME_CAPTURE_UNAVAILABLE` を返し、
UI に「ウィンドウ」または「画面を共有」へ変更する選択肢を表示する。

## 7. Managed ソース

### 7.1 命名

候補名は用途が分かる固定 prefix と短い乱数を使う。

```text
NicoFlow Camera - <6>
NicoFlow Screen - <6>
NicoFlow Game - <6>
NicoFlow Camera Overlay - <6>
NicoFlow Microphone - <6>
NicoFlow Studio - <6>
```

名前衝突時は別の suffix を生成する。既存の同名ユーザーソースを Managed と
みなして再利用しない。入力 UUID が保存済みなら UUID を正とし、OBS 上で名前が
変わっていてもその UUID の入力だけを追跡する。

### 7.2 作成と復旧

1. adapter の kind と既定設定を取得する。
2. 空き名を生成して `CreateInput` を呼ぶ。
3. 応答の input UUID を保存候補にする。
4. adapter の許可設定を書き込み、読み戻す。
5. Managed として journal と設定へ保存する。
6. scene item は準備トランザクションで作る。

UUID を取得できない OBS では動画機能を開始しない。名前一致だけで既存入力を
引き継がない。

target 列挙で staged input が作成済みなら、role、kind、UUID が一致する場合だけ
その input を採用する。prepare で別の Managed input を新規作成しない。

### 7.3 再接続

- UUID で入力一覧を引き直す。
- 存在し、kind が一致する場合だけ再利用する。
- 同じ名前で別 UUID の入力があっても採用しない。
- UUID の入力が消えた場合、自動再作成しない。`SOURCE_MISSING` と
  `OBS を表示` を提示し、利用者の再準備で新しい Managed 入力を作る。

## 8. 専用シーンと移設

### 8.1 専用シーン作成

1. 保存済み wrapper UUID を入力一覧から解決する。
2. 未作成なら候補名の衝突を確認し、`CreateScene` を呼ぶ。
3. wrapper UUID と実際の名前を保存する。
4. ユーザー scene を wrapper として再利用しない。
5. 保存済み wrapper は NicoFlow だけが scene item 集合を管理する専用 scene
   として扱い、prepare と再接続 reconcile のたびに直下 item を desired set と
   照合する。

wrapper の直下に残った旧 base、旧 primary、旧 camera overlay などの item は、
現在の構成に不要なら UUID ではなく scene item ID の読み戻し後に削除する。
この cleanup は wrapper 直下だけに限定し、旧 source 本体、ユーザー scene、
base scene、他 scene の item、音声設定は削除・変更しない。desired set の sourceが
複数 item として存在する場合は引き続き `AMBIGUOUS_BASE_SCENE_ITEM` とし、
自動選択しない。

### 8.2 ベースシーン

- 利用者が確認または変更して明示選択した既存 scene だけを base とする。
- `studio_video_list_base_scenes` は短命な scene selection ID、表示名、
  `isCurrentProgramScene` を返す。
- 保存済み wrapper scene は base 候補から除外する。
- UI は現在 program scene を既定候補として表示するが、利用者の選択操作があるまで
  `baseScene` を確定しない。
- base scene 未確定では `BASE_SCENE_REQUIRED` とし、wrapper を作らない。
- base は wrapper 自身、または wrapper を参照する scene graph を含んではならない。
- 循環参照を検出した場合は `BASE_SCENE_CYCLE` とし、準備しない。
- OBS の scene item として base scene を wrapper の最下段へ1回だけ追加する。
- base scene の内部は NicoFlow から変更しない。
- 既存 wrapper がある場合は、prepare のたびに base から wrapper への参照が
  新たに増えていないか再検査する。

### 8.3 対象参加者

wrapper に配置する NicoFlow 管理対象は次のとおり。

1. base scene scene item
2. primary Managed source
3. camera overlay Managed source
4. 設定済み image slot の image source
5. NicoFlow コメント source

コメント source は既存 `obs.sourceName` と完全一致し、kind が
`browser_source` の場合だけ参加させる。画像 source は画像スロット設定の
`sourceUuid` を正とし、UUID がない v2 設定だけ `sourceName` と
kind=`image_source` の一意一致で採用する。類似名は使わない。

### 8.4 コメント source の共通化

現行の `output::obs::ObsOutput.ensure` はコメント browser source の作成と
現在シーンへの追加を同時に行う。このままでは専用シーンへ安全に配置できない。

実装時に次の責務へ分離する。

- `CommentSourceService`: URL 更新、source の作成・取得、UUID/名前の解決
- `ObsOutput`: v2 互換 facade と visible 切替
- `SceneComposer`: 取得済みコメント source を指定シーンへ1回だけ配置

作成済み browser source を複製せず、scene item の参照だけを専用シーンへ追加する。
v2 では従来どおり現在シーンへ配置する。

### 8.5 初回移設アルゴリズム

1. コメント source は base と現在 program scene、画像 source は base と各
   `ImageSlotConfig.sceneName` から、対象となる scene を列挙する。
2. 各対象 scene の直接 scene item を読む。
3. scene item から `GetSceneItemSource` で source UUID を解決し、同じ source UUID が
   直接 1 件だけ存在する場合は移設候補にする。
4. 直接 item がない場合、子 scene と group を再帰確認し、対象 source が
   内側にだけ存在すれば nested conflict として停止する。
5. 移設 ID を発行し、source UUID、元 scene UUID/名前、元 item ID、index、
   transform、enabled、画像スロット ID、元/新 `sceneName`、元/新
   `sourceUuid` を journal へ書く。
6. UI へ `MIGRATION_REQUIRED`、対象画像スロットの label、対象件数だけ返す。
   window 名、source 設定値、path は返さない。
7. 同意後に元 scene から対象 scene item を外す。
8. wrapper に同じ source UUID の scene item を作り、保存した transform と
   enabled を適用する。
9. 全画像スロットの `sceneName` を wrapper 名へ変え、解決した `sourceUuid` を
   保存した設定を原子的に書き込み、読み戻す。
10. OBS item、全 `sceneName`、`sourceUuid` が一致した後だけ journal を
    `migrated` へ進める。
11. 途中失敗時は wrapper の新規 item を削除し、元 scene の元 index へ戻し、
    設定を旧 `sceneName` 群へ戻す。

同一 source が対象 scene に複数 scene item として存在する場合は、
`AMBIGUOUS_BASE_SCENE_ITEM` とし自動移設しない。

group の内側は自動移設しない。`GetGroupSceneItemList` は group 名を識別子として
呼び、ネストした group も再帰確認するが、group 内の item の削除・移動は行わない。

### 8.6 transform

- 初回移設では元 scene item transform をそのまま複製する。
- 移設後の `ImageSlotConfig.sceneName` は wrapper 名と一致させる。
- 新規の primary は contain で中央配置する。
- camera overlay は 4 隅 preset、既定 `bottom_right` を使う。
- camera overlay の幅はキャンバス幅の 20%、キャンバス端から 2% の余白、
  映像比率は source 比率を contain する。
- 画像の既存 fit 管理設定は変更しない。
- base scene は canvas と一致するよう必要最小限の position/scale だけ設定する。
- `boundsType=none` を使う場合、boundsWidth / boundsHeight を送らない。
  OBS の読み戻し応答には未使用の既定値が含まれることがあるため、読み戻し判定は
  `boundsType` だけを対象とする。

### 8.7 順序

scene item 作成後に `GetSceneItemList` を読み、管理対象 item だけを次の index へ
並べる。OBS の index は大きいほど前面とする。

```text
index 0: base scene
index 1: primary video
index 2: camera overlay
index 3..: image slots
last: comment browser
```

配置後に再度 scene item list を読み、UUID/名前、index、enabled を検証する。
検証できない状態を `Prepared` と表示しない。

## 9. 配信前トランザクション

### 9.1 状態

```text
Idle
  -> Probing
  -> Applying
  -> Verifying
  -> Applied
  -> Committed
```

失敗時:

```text
Applying / Verifying
  -> Rollback
  -> Failed（復旧成功）
  -> Uncertain（復旧失敗）
```

### 9.2 journal

`studio/video-apply-intent.json` を原子的に保存する。内容は UUID、role、
scene item ID、変更前 settings のうち secret でない許可キー、変更前 transform、
現在 phase を持つ。

初回移設を含む場合は、次も同じ journal に持つ。

- 対象画像スロット ID とコメントの識別子
- 元 scene UUID/名前、元 item ID、index、transform、enabled
- 元 `sceneName` と移設後 wrapper 名
- 元/新 `sourceUuid`
- wrapper item ID
- 設定保存前後の比較用 revision
- OBS、設定、読み戻し、rollback の各 sub-phase

window 名、device 名、target raw value、screenshot、path、token は保存しない。

### 9.3 実行順

1. Studio が `Ready`、配信が `Idle` であることを確認する。
2. Capability と consent を確認する。
3. purpose、base scene、必須選択を検証する。base scene がなければ
   `BASE_SCENE_REQUIRED` で何も変更しない。
4. base scene の自己参照、循環参照、scene/group nested conflict を確認する。
   移設が必要なら `MIGRATION_REQUIRED` とし、未同意なら何も変更しない。
5. journal を `applying` で作成する。
6. Managed 入力を作成または staged UUID で解決する。
7. adapter の許可設定を書き込み、読み戻す。
8. 専用シーンと scene item を作成・移設する。
9. transform、順序、enabled を設定して読み戻す。
10. comment source を1回だけ配置する。
11. 画像スロットの `sceneName` を含む設定を原子的に保存し、読み戻す。
12. wrapper 全体の JPEG preview を自動取得する。
13. OBS と設定の全項目、preview の revision が一致したら `previewedRevision` を
    `selectionRevision` に更新し、`Prepared` とする。
14. journal を `committed` にして削除し、元 scene 復旧用 journal だけ残す。

preview 取得に失敗した場合、開始不可の `needs_preview` とし、
`PREVIEW_FAILED` を表示する。手動 preview の再試行は許可するが、配信開始は
revision が一致するまで許可しない。

### 9.4 補償

- 今回新規作成した Managed 入力だけを削除できる。
- 今回新規作成した wrapper scene だけを削除できる。
- 既存 Managed 入力を変更した場合は、読み取った旧設定へ戻す。
- 画像 scene item の移設と `sceneName` / `sourceUuid` 変更は、OBS と設定の
  両方を旧値へ戻す。
- ユーザー scene、ユーザー source、管理対象外 source は削除しない。
- rollback の削除・復元も UUID 一致を必須とする。
- rollback 失敗時は `Uncertain` とし、配信開始を拒否する。
- 再起動時は journal と OBS 実状態を比較して reconcile する。

### 9.5 開始 gate

次のすべてを満たす場合だけ `StartStream` を呼ぶ。

- Studio `Ready`
- `video.enabled=true` なら `Prepared`
- `phase` が `needs_preview` ではない
- `previewedRevision >= selectionRevision` かつ preview が現在の接続 epoch に属する
- 必要な Managed source が UUID で存在
- source kind と設定が読み戻し一致
- 専用シーンが存在し、必須 scene item と順序が一致
- 選択したマイクが存在し、kind が一致
- 同一デバイスの未ミュート音声入力が検出されない
- 移設 journal と apply journal が未完了状態でない
- stream phase が `Idle` または復旧可能な `Error`

開始直前にもう一度軽量 verify を行う。重い target 列挙や権限要求は行わない。

## 10. 配信開始・停止

### 10.1 開始

1. 既存 start gate と動画 gate を確認する。
2. `GetCurrentProgramScene` で元 scene UUID/名前を記録する。
3. `SetCurrentProgramScene(wrapper)` を呼ぶ。
4. `GetCurrentProgramScene` で切り替えを読み戻す。
5. `StartStream` を呼ぶ。
6. stream event と status で `Live` を確定する。

`SetCurrentProgramScene` 成功後に `StartStream` が失敗した場合、
利用者が scene を変更していなければ元 scene へ戻す。戻し失敗は
`RESTORE_SCENE_FAILED` として `NeedsAttention` にする。

### 10.2 配信中の制約

- purpose、primary、camera overlay、base scene の変更を拒否する。
- 映像ソースの作成、削除、並べ替え、設定変更を拒否する。
- マイクのミュートだけを許可する。
- 画像差し替えは、準備時に確定済みの同じ image source の file 更新なので継続可能とする。
- 配信中の画像 file 差し替えは、設定済み `sourceUuid` と scene item の source UUID が
  一致する場合だけ許可する。
- 配信中の画像操作では、スロット作成、binding、source 再作成、fit、transform、
  `sceneName`、scene item の追加・削除・並べ替えを拒否する。
- 上記の構成変更を要求した場合は `IMAGE_COMPOSITION_LOCKED` を返す。

### 10.3 利用者による scene 変更

`CurrentProgramSceneChanged` が wrapper 以外へ変わった時点で
`scene_changed_by_user=true` を記録する。

- NicoFlow は自動で wrapper へ戻さない。
- 配信は維持する。
- 状態を `NeedsAttention` とし、`OBS を表示` を残す。
- 一度でも変更した場合、停止後の自動復帰対象にしない。

### 10.4 停止と復帰

`StopStream` 後は、OBSの`outputActive=false`を最大12秒まで再確認する。
OBSがRTMP接続を閉じる処理は、ウィンドウ最小化中やエンコーダー負荷時に
4秒を超えることがある。OBS側で停止済みなのにUIへ失敗通知を出さないため、
遅延したinactive statusも成功として回収する。

停止は次を満たす場合だけ元 scene へ戻す。

- NicoFlow が開始時に元 scene を記録している。
- `scene_changed_by_user=false`。
- 現在 scene が wrapper のまま。
- 元 scene が UUID で存在する。

復帰後は `RESTORED_ORIGINAL_SCENE` を短い通知として表示する。
外部から開始された配信、元 scene 不明、利用者が変更した配信では scene を戻さない。

`disableRequested=true` の場合は、停止確認後に VADR-004 の v2 構成復帰を実行する。
利用者が scene を変更していても、配信停止後の scene item 移設復帰と
`ImageSlotConfig.sceneName` 復帰は実行する。現在 program scene だけは自動変更しない。

### 10.5 OBS 再起動・切断

- 配信中に接続が切れても `StopStream` を送らない。
- OBS 再起動を検出した場合、配信は停止したものとして状態を再構築する。
- 旧 wrapper、source UUID、シーン変更 journal は再照合する。
- 自動で再配信しない。
- `OBS を表示` で復旧できる状態を常に残す。

## 11. プレビューとマイク

### 11.1 プレビュー

- `GetSourceScreenshot` の source は専用シーンまたは primary source とする。
- Phase 0では、wrapperがprogram sceneでない場合、wrapper sceneのscreenshotは
  平均輝度0になった。preview取得はwrapperをprogram sceneへ切り替えた後、
  描画更新を待って行い、取得後に元sceneへ戻す。
- program scene切替を伴うpreviewは、配信停止中だけ許可する。
- 最大幅 640 px、JPEG、品質 65〜75 とする。
- `studio_video_prepare` は構成の適用後に wrapper preview を1枚自動取得する。
- UI には自動取得結果を表示し、状態確認のための手動更新も用意する。
- backend は最短 2 秒の cooldown を設ける。
- 配信中は既定で無効とし、取得 API を拒否する。
- 返却値は `data:image/jpeg;base64,...` と `capturedAt` だけとする。
- 画像をディスク、設定、診断、ログ、履歴へ保存しない。
- 対象一覧変更、scene 変更、再接続で古いプレビューを破棄する。
- 映像選択が変わった場合は `selectionRevision` を増やし、それ以前の
  `previewedRevision` では配信開始できない。
- アプリ再起動時は `previewedRevision` を復元せず、構成を reconcile できても
  `needs_preview` とし、新しい preview の成功前に配信開始しない。

### 11.2 マイク

- Managed audio input を1つだけ作る。
- 選択した Managed マイクが base scene の合成グラフにない場合は、音声専用の
  scene item として wrapper へ1回だけ追加する。base scene 内に同じ input UUID が
  ある場合は追加せず、管理対象外音声の設定、音量、track、filter を変更しない。
- 音量、音声トラック、フィルタは v3.0 では変更しない。
- live mute/unmute は `SetInputMute` 後に `GetInputMute` で読み戻す。
- 読み戻し不一致は `MICROPHONE_MUTE_UNVERIFIED` とする。
- 映像入力の組み込み音声は adapter が無効化できる場合にだけ無効化する。
- 組み込み音声を無効化できない、または無効状態を読み戻せない場合は
  `EMBEDDED_AUDIO_UNVERIFIED` として開始を拒否し、`OBS を表示` を提示する。
- base scene または作成済み wrapper scene の合成グラフ内、もしくはどの scene にも
  属さず常時合成される global audio input に、同じ kind と target の既存 audio
  input が未ミュートで含まれるなら `DUPLICATE_AUDIO_DEVICE` で開始を止める。
- 別 scene だけに含まれる既存 audio input は、今回の wrapper 合成へ入らないため
  準備を止めず、設定、名前、mute を変更しない。
- ユーザーが OBS で既存音声をミュートまたは変更した後、再準備できる。

## 12. IPC

既存コマンドは維持する。追加候補は次のとおり。

| command | 入力 | 出力 | 制約 |
|---|---|---|---|
| `studio_video_enable` | `enabled` | `StudioSnapshot` | 初回有効化は consent を要求 |
| `studio_video_accept_terms` | `consentVersion` | `StudioSnapshot` | 定義済み版だけ受理 |
| `studio_video_list_base_scenes` | なし | `SceneOption[]` | 要求時だけ読み、現在 scene を既定候補として返す |
| `studio_video_set_purpose` | `purpose`, `baseSceneSelectionId` | `StudioSnapshot` | 配信中と catalog 失効時は拒否 |
| `studio_video_list_targets` | `role` | `CaptureTargetOption[]` | 要求時だけ OBS を読む |
| `studio_video_select_target` | `role`, `selectionId` | `StudioSnapshot` | catalog 失効を検証 |
| `studio_video_clear_role` | `role` | `StudioSnapshot` | 配信中は拒否 |
| `studio_video_set_overlay_preset` | `preset` | `StudioSnapshot` | 配信中は拒否 |
| `studio_video_prepare` | なし | `VideoPrepareResult { snapshot, preview }` | 配信中、未同意、base scene 未確定では拒否 |
| `studio_video_preview` | なし | `PreviewFrame` | 2 秒 throttle |
| `studio_video_set_microphone_muted` | `muted` | `StudioSnapshot` | Prepared/Live で利用 |

既存 `studio_prepare` は OBS 接続を準備する。UI の「配信を準備」は
OBS 準備後に `studio_video_prepare` を呼び、動画が無効なら呼ばない。

`studio_video_list_targets` は staged Managed input の UUID を内部 catalog に保持する。
その UUID は snapshot、preview、エラー envelope、ログへ返さない。

エラー envelope は既存 `EngineError` を拡張し、必要なら `role` を追加する。
raw OBS 応答、target 名、window 名、device 名を envelope に含めない。

## 13. フロントエンド

### 13.1 reducer

`web/studio_state.js` に `video` の初期値と merge を追加する。

- `StudioSnapshot.revision` が現在値以下の event は捨てる。
- `video` は `operation` を含めて snapshot を正とする。
- preview data URL は reducer に含めず、成功応答時だけ UI の一時状態へ置く。
- target catalog は reducer に含めず、目的、scene、再接続でクリアする。
- `Busy` はローカル action state だけで捏造せず、snapshot の operation でも示す。

### 13.2 標準 UI

既存 Studio パネルへ次を統合する。

1. 動画機能の有効化
2. 目的の segmented control
   - カメラ
   - 画面を共有
   - ウィンドウ
   - ゲームを配信（Windows だけ）
3. 映像とマイクの dropdown
4. カメラ重ね表示の追加と位置 preset
5. プレビューを確認
6. 配信を準備
7. 既存の配信開始、停止、状態、画像、履歴
8. 配信中のマイクミュート

OBS 用語は標準経路に出さない。source kind、input UUID、scene item、
WebSocket、availableRequests は詳細診断でのみ確認できる。

### 13.3 状態表示

| 状態 | 表示 | 操作 |
|---|---|---|
| Disabled | 動画はオフ | 有効化 |
| Unsupported | このOBSでは動画を利用できない | OBS を表示 |
| NeedsConsent | カメラ・画面・音声取得の説明 | 同意、キャンセル |
| NeedsSelection | 映像またはマイクを選択 | 対象選択、OBS を表示 |
| NeedsPreview | プレビュー未確認または古い | プレビュー更新、OBS を表示 |
| Probing | 対象を確認中 | 停止、OBS を表示 |
| Applying | 配信を準備中 | 停止、OBS を表示 |
| Prepared | 準備完了 | 配信開始、プレビュー、OBS を表示 |
| Disabling | 配信停止後に v2 構成へ復帰 | 配信停止、OBS を表示 |
| NeedsAttention | OBS 側の確認が必要 | OBS を表示 |
| Failed | 準備失敗 | 再試行、OBS を表示 |
| Uncertain | 状態を確認できない | OBS を表示 |
| Live | 配信中 | ミュート、画像差し替え、配信停止、OBS を表示 |

### 13.4 操作制約

- 配信中は目的、映像、カメラ重ね、base scene、preset を変更できない。
- 配信中の画像スロット新規作成、binding、fit/transform 変更を無効化する。
- 準備後に映像選択が変わった場合、新しい revision のプレビュー完了まで開始を無効化する。
- 配信停止と `OBS を表示` は Busy、NeedsAttention、Uncertain でも非表示にしない。
- target の長い日本語名は省略表示し、title/aria-label で全文を確認できる。
- ドロップダウンは keyboard で開閉、選択できる。
- 最小ウィンドウ幅でボタン、状態、プレビューが重ならない。
- DPI 100 / 125 / 150 / 200% を確認する。

## 14. セキュリティとプライバシー

### 14.1 取得の同意

Phase 0 の取得試験より前に、利用条件・プライバシー表示をカメラ、画面、ウィンドウ、
ゲーム、マイク取得に対応させる。実装後は初回だけ利用条件の新版を表示し、
取得し得ることを明示する。同意版を設定へ保存し、TOS 改版時は再同意とする。

同意だけではキャプチャを開始しない。目的と対象の選択、プレビュー、準備は
別の明示操作とする。

### 14.2 ログ

次を通常ログ、診断、エラー envelope、受け入れ成果物へ出さない。

- stream key
- WebSocket password
- overlay token
- window title、app name
- camera / microphone name
- display name / device path
- フルパス
- preview image、screenshot

ログには UUID の先頭 8 文字、role、kind、error code、OBS major version だけを
出せる。target label は UI 応答にだけ含める。

### 14.3 OBS UI

- 権限、更新、終了確認、クラッシュ復旧 dialog を自動操作しない。
- dialog の疑いがある場合は `NeedsAttention` と `OBS を表示` にする。
- `OBS を表示` は所有・非所有にかかわらず利用できる。
- ユーザー起動 OBS を NicoFlow の判断で終了しない。

### 14.4 secret sentinel

テスト用 sentinel をログ、設定、journal、snapshot、HTTP 応答へ混入させ、
次が含まれないことを自動検査する。

```text
stream-key-sentinel
ws-password-sentinel
overlay-token-sentinel
window-title-sentinel
app-name-sentinel
device-name-sentinel
full-path-sentinel
```

## 15. エラー

| code | 状態 | 開始可否 | 表示 |
|---|---|---|---|
| `VIDEO_UNSUPPORTED` | Unsupported | 不可 | OBS を表示 |
| `VIDEO_CONSENT_REQUIRED` | NeedsConsent | 不可 | 同意 |
| `CAPTURE_TARGET_MISSING` | NeedsSelection | 不可 | 対象選択 |
| `CAPTURE_PERMISSION_REQUIRED` | NeedsAttention | 不可 | OBS を表示 |
| `SCENE_MIGRATION_REQUIRED` | NeedsAttention | 不可 | 1回限りの確認 |
| `BASE_SCENE_REQUIRED` | NeedsSelection | 不可 | ベースシーンを選択 |
| `BASE_SCENE_NESTED_CONFLICT` | NeedsAttention | 不可 | OBS を表示 |
| `BASE_SCENE_CYCLE` | Failed | 不可 | OBS を表示 |
| `AMBIGUOUS_BASE_SCENE_ITEM` | NeedsAttention | 不可 | OBS を表示 |
| `SOURCE_UUID_UNAVAILABLE` | Unsupported | 不可 | OBS 更新 |
| `SOURCE_MISSING` | NeedsAttention | 不可 | OBS を表示 |
| `AMBIGUOUS_IMAGE_SOURCE` | NeedsAttention | 不可 | OBS を表示 |
| `SOURCE_SETTINGS_UNVERIFIED` | Failed | 不可 | 再試行 |
| `GAME_CAPTURE_UNAVAILABLE` | NeedsAttention | 不可 | 別の目的を選ぶ |
| `DUPLICATE_AUDIO_DEVICE` | NeedsAttention | 不可 | OBS を表示 |
| `EMBEDDED_AUDIO_UNVERIFIED` | NeedsAttention | 不可 | OBS を表示 |
| `MICROPHONE_MUTE_UNVERIFIED` | Uncertain | 不可 | OBS を表示 |
| `PREVIEW_FAILED` | NeedsPreview | 不可 | 再試行 |
| `PREVIEW_REQUIRED` | NeedsPreview | 不可 | プレビューを更新 |
| `IMAGE_COMPOSITION_LOCKED` | NeedsAttention | 配信継続 | 停止後に変更 |
| `PREPARE_ROLLBACK_FAILED` | Uncertain | 不可 | OBS を表示 |
| `DISABLE_ROLLBACK_FAILED` | Uncertain | 停止済み | OBS を表示 |
| `STUDIO_DISABLE_PENDING_STREAM_STOP` | NeedsAttention | 配信継続 | 配信停止後に再実行 |
| `SCENE_CHANGED_BY_USER` | NeedsAttention | 配信継続 | OBS を表示 |
| `RESTORE_SCENE_FAILED` | NeedsAttention | 停止済み | OBS を表示 |
| `VIDEO_PREVIEW_BLACK` | NeedsAttention | 不可 | 対象映像と表示状態を確認 |
| `VIDEO_BUSY` | Busy | 不可 | 完了待ち |

safe message は操作と復旧先を示し、内部 UUID や raw OBS 応答を含めない。

## 16. 永続化と reconcile

### 16.1 ファイル

```text
<app-data>/studio/video-selection-intent.json
<app-data>/studio/video-apply-intent.json
<app-data>/studio/video-composition.json
```

`video-selection-intent.json` は target 列挙用 staged input の UUID と cleanup 状態を
保持する。

`video-apply-intent.json` は配信前トランザクション中の一時 journal とする。
`video-composition.json` は初回移設の元 scene、item index、transform、
enabled、元 `ImageSlotConfig.sceneName`、v2 構成復帰状態を保持する。

どちらも一時ファイル + rename + directory sync で原子的に保存する。

### 16.2 起動時 reconcile

1. 設定 version と `video.enabled` を読む。
2. `disableRequested=true` なら配信停止を確認し、v2 構成復帰を再開する。
3. selection journal の未採用 staged input を UUID 一致で cleanup する。
4. journal がない場合、OBS 接続後に UUID で準備状態を検証する。
5. `applying` journal がある場合、作成対象と OBS 実状態を比較する。
6. 新しい Managed source だけを削除できる。
7. 元 scene item が journal にあり、対象が消失している場合は復元を試みる。
8. 画像 scene item と `sceneName` は OBS、設定の両方を照合して復元する。
9. 復元できない場合は journal を `uncertain` で残し、自動配信しない。
10. `prepared` と設定が一致すれば `Prepared` へ戻す。
11. 一致しなければ `NeedsAttention` とし、勝手に削除・再作成しない。

### 16.3 OBS 実状態を正とする項目

- 入力 UUID、kind、存在
- scene UUID、名前、存在
- scene item ID、index、enabled
- 許可された input settings の読み戻し
- microphone mute
- 現在 scene
- stream status

NicoFlow 設定だけを根拠に成功表示しない。

## 17. v2 回帰境界

`studio.video.enabled=false` では次を実行しない。

- video capability request
- target 列挙
- CreateInput / CreateScene / CreateSceneItem
- SetCurrentProgramScene
- preview
- microphone query

ただし `disableRequested=true` の構成復帰処理は例外とし、動画の新規選択・準備・
プレビュー・キャプチャ開始は行わず、既知 UUID の scene item と設定の復元だけを
実行する。

既存 v2 の ImageTransport は現在のシーン名を使い続ける。動画コードは設定された
base/wrapper を参照しない。`studio.enabled=false` では既存どおり WebSocket を閉じ、
所有 OBS を表示し、配信を停止しない。

回帰の正は既存
[OBS Hidden Studio テスト計画](OBS_HIDDEN_STUDIO_TEST_PLAN.md) とし、
本書の動画テストを追加しても既存 Must を減らさない。

## 18. Phase 0 で確定する未決事項

Windows 11 / OBS 33.0.3の2026-12-13実測は
[Windows 11 実機受け入れ記録](WINDOWS_11_V3_ACCEPTANCE.md) を正とする。特に次を
実装差分として確定した。

- Windows cameraは `enable_audio` を持たないため、Managed sourceのmuteと
  `GetInputMute` 読み戻しで埋め込み音声を無効化する。
- `game_capture` は作成時に `capture_mode=window`、`capture_audio=false` を設定し、
  target `window` を適用する。
- scene移設はwrapper item作成とtransform読み戻し後に対象base itemを外す。
  逆順ではOBS 33で最後の入力参照が失われ、`ResourceNotFound` になる場合がある。
- 移設後はwrapper item一覧を必ず再取得する。
- rollbackは元scene itemを復元してからwrapper itemと作成wrapper sceneを削除する。
- 動画有効時の既存コメント同期先はbaseではなくManaged wrapper sceneとする。
- composition journalが無い再起動後でも、設定名・kind・UUIDでManaged画像と
  既存コメントを一意に特定してv2構成へ戻す。

2026-12-12のmacOS 27.0.1 / OBS 33.0.3実測で次を確定した。

- scene UUID、input UUID、scene item source UUIDを取得できる。
- scene/inputを改名してもUUIDで追跡できる。所有OBSの正常再起動後もscene UUID、
  Managed input UUID、wrapper内のbase scene参照UUIDが安定し、wrapperと
  Managed sourceは重複作成されなかった。
- macOSではowned OBSを`/usr/bin/open -n OBS.app --args ...`で起動し、TCCの
  帰属をOBSアプリへ揃える。LaunchServices起動後のOBSはNicoFlowの直接の子ではなく
  parent PID 1になるため、所有PIDの稼働確認と通常終了・強制終了をchild handle
  なしでも扱う。
- OBS再起動後、macOSのwindow captureに保存済みの生ウィンドウIDが失効し、
  screenshotが`702`になる場合がある。Managed source本体を再作成せず、OBS UIで
  対象を再選択できる安全経路を使い、危険なtarget property列挙APIは再実行しない。
- base sceneのnested配置とcontain中央配置、`boundsType=none`読み戻しが成立する。
- wrapperがprogram sceneのとき、640x360 JPEGのnested合成を取得できる。
- cameraの`device`、microphoneの`device_id`列挙は成立する。
- cameraの`enable_audio=false`、screenの`hide_obs=true`、mute読み戻しは成立する。
- scene/input削除はUUIDで行え、一覧反映遅延には最大1秒の再読みが必要な場合がある。
- purposeを画面・ウィンドウからカメラへ変えた際、期限内の未採用
  `screen_capture` staged inputをkind確認なしで再利用していた。staged inputは
  `staged.kind == adapter.kind` のときだけ再利用し、設定から未参照のsourceは
  adopted flagにかかわらず削除してから現在kindを作る。
- purpose変更で採用済みsourceの設定参照が消えても、cleanupが`adopted=true`だけを
  根拠に保持していた。`primary / camera_overlay / microphone`の現在設定を正とし、
  未参照entryを削除する。`save_selection_journal(false)`も未参照の採用済みentryを
  journalへ残し、OBS照会または削除に失敗した場合は次回reconcileで再試行する。
- 開始直前preflightの`verify_prepared`が失敗した場合、snapshotが`Prepared`のまま
  残り、直前に成功したpreviewを開始根拠として扱える余地があった。失敗時は
  error codeに対応するphase、`Failed` operation、preview失効、safe messageへ遷移し、
  特に`SOURCE_MISSING`は`NeedsAttention`として開始を拒否する。
- YouTubeのチャット取得では古いUser-Agentがアクセス拒否HTMLを受け、HTML内の
  エラーメッセージを`Parse`として扱っていた。User-Agentを更新し、既知のアクセス拒否
  文言を`LoginRequired`へ分類する。限定公開・非公開の取得制限は認証で回避しない。
- 初期チャット応答の`liveChatRenderer.actions`に既存コメントが含まれる場合がある。
  旧実装は継続トークンだけを保存して初期actionを捨てていたため、初回resolve時だけ
  初期actionを送信し、再接続時は同じbacklogを再送しない。
- 初期actionの`timestampUsec`を絶対時刻へ変換して`received_at`へ設定する。
  これがない履歴は接続時刻として扱われ、同じユーザーの過去コメントにも連投抑制が
  誤適用されるため、field欠落時だけ現在時刻へfallbackする。

受入更新:

- macOS cameraは既存管理sourceをOBS UIで非黒確認した後、NicoFlowの候補取得、
  管理source採用、prepare、専用previewまで実映像を確認した。
- macOS displayはOBS UIで物理ディスプレイを確定し、NicoFlowのprepareと
  専用previewで非黒の実映像を確認した。`screen_capture`のtarget列挙は
  obs-websocketを2回クラッシュさせるため、今後も再実行しない。
- 2026-12-13再検証でもOBS UIでdisplay sourceを作成・採用し、画像・コメント込みの
  非黒合成previewを確認した。同じsourceをwindow方式へ変更し、targetを
  「ターミナル」にしたprepareと非黒previewもPassした。wrapperは1件、itemは4件で、
  program sceneはbase sceneのままだった。
- camera / displayの配信中previewは最後の確認済み静止フレームを保持し、
  配信開始後も無地の黒枠へ戻らないことを確認した。
- Windows 11 / OBS 33.0.3の限定公開配信は初回18分33秒で、独立視聴ページ、
  実コメント、配信中の画像差し替え20回、音声mute / unmuteと非ゼロ音声bitrateを
  確認した。1080p / 10 Mbpsの初回設定ではYouTube品質警告が出たため、
  720p / 6 Mbpsへ変更した修正版を新しい枠で32分00秒再配信し、`Excellent`、
  drop 0、独立視聴720p、失敗通知なしの停止、元scene復帰を確認した。
- OBS停止の`outputActive=false`反映が4秒を超えた実測に合わせ、停止確認を
  12秒まで待ち、遅延停止を回帰テストで固定した。
- 先行したmacOSの限定公開配信は30分25秒、約6,171 kbps、drop 0で継続し、画像差し替え20回で
  stream再開始・停止は発生しなかった。停止通知は失敗せず、待機中`00:00:00`、
  OBS`配信開始`、元scene復帰となり、YouTube Studioは`オフライン / ストリームが終了しました`。
  投稿コメントはStudioで表示されたが、この限定公開枠はログアウト視聴者と未認証HTTP取得へ
  アクセス拒否を返したため、その枠のNicoFlowコメント受信と独立視聴はBlockedだった。
- 公開YouTube Liveでは初期応答の既存コメントを取り込み、`timestampUsec`修正前の
  `受信64 / 送信14 / フィルタ50`から、修正後は
  `受信64 / 送信53 / フィルタ11`となった。限定公開のアクセス拒否は
  `LoginRequired`となり、解析失敗メッセージへ誤分類されなかった。
- 最終DMGの限定公開枠`UEGDurnfCAk`は30分18秒、約6,171 kbps、drop 0、再接続0で、
  YouTube品質は`非常に良い`だった。画像差し替え2回でstream再開始はなく、
  実コメント`MM`を`受信1 / 送信1 / フィルタ0 / OBS表示1`、初回6.5秒で表示した。
  ログアウトした独立ブラウザでも限定公開バッジ、進行中の映像、ライブ時計、
  チャットパネル、実コメントを確認し、先行枠のBlockedを解消した。停止後は元scene
  `NicoFlow Setup - 04D2BE`、Studio`データなし`、encoder切断を確認した。

未解決:

- display / windowのsource消失と`CAPTURE_PERMISSION_REQUIRED`はfake transportで
  注入し、`NeedsAttention`、scene不変、開始不可を確認した。macOSの実TCC権限拒否、
  実OBSでcamera / display / window対象を削除する操作は未注入。
- prepare後のsource消失とwrapper item消失をfake transportで注入し、開始直前
  preflight失敗時に`NeedsAttention`、preview失効、safe message、program scene不変、
  開始不可となることを確認した。実OBSで同じ消失を再現する操作は未実施。
- 2026-12-13再検証環境はcamera / audio入力0件で、実カメラ、実カメラpreview、
  実マイクmute、A-Vを再実施できず。
- Windowsの物理camera実映像、hook可能なgame実映像。
- group内source、実cycle拒否、OBS 31、OBS 28 / 30のv2回帰。
- 独立した視聴者側の実音声聴取・A/V同期、8 GB Windows負荷。

未決事項が Must 要件を満たせない場合、該当 OS または目的だけを
`Blocked` とし、v2 機能と他目的を同時に無効化しない。

## 19. 要件トレーサビリティ

詳細なテスト ID は
[第3版 OBS 動画配信 テスト計画](OBS_VIDEO_STREAMING_TEST_PLAN.md) に定義する。
本章では設計上の責務だけを対応付ける。

| 要件群 | 主な設計箇所 |
|---|---|
| UX-01〜08 | 5, 12, 13 |
| VID-01〜12 | 6, 7, 8, 9, 11 |
| AUD-01〜07 | 6, 11, 14 |
| OBS-01〜06 | 3, 8, 9, 10, 16 |
| LIVE-01〜05 | 9, 10, 16 |
| CFG-01〜06 | 2, 4, 6, 17 |
| SAFE-01〜06 | 2, 4, 12, 14, 16 |
| PERF-01〜03 | 8, 9, 11, 13 |
| COMP-01〜03 | 6, 18 |
