# NicoFlow 第3版 OBS 動画配信対応スパイク

| 項目 | 内容 |
|---|---|
| 状態 | Phase 0実機一部完了（UUID / scene構成 Pass、macOS映像取得とWindows Blocked） |
| 実施日 | 2026-12-12 |
| 対象ブランチ | `codex/obs-video-streaming-v3` |
| 調査基準 commit | `9af4cbffe5b2ec31df04b5843d7690a0f04c2ec289e906db818ae95272cd10f1` |
| 要件定義 | [第3版 OBS 動画配信 要件定義](../OBS_VIDEO_STREAMING.md) |
| 親文書 | [OBS Hidden Studio 設計・仕様書](../OBS_HIDDEN_STUDIO.md) |
| 詳細設計 | [OBS Hidden Studio 詳細設計](../OBS_HIDDEN_STUDIO_DETAILED_DESIGN.md) |
| 第3版詳細設計 | [第3版 OBS 動画配信 詳細設計](../OBS_VIDEO_STREAMING_DETAILED_DESIGN.md) |
| 実装計画 | [OBS Hidden Studio 実装計画](../OBS_HIDDEN_STUDIO_IMPLEMENTATION_PLAN.md) |
| テスト計画 | [OBS Hidden Studio テスト計画](../OBS_HIDDEN_STUDIO_TEST_PLAN.md) |

> 第1〜14章の初期調査は 2026-12-12 の静的調査記録である。規範要件は
> [第3版 要件定義](../OBS_VIDEO_STREAMING.md)、規範設計は
> [第3版 詳細設計](../OBS_VIDEO_STREAMING_DETAILED_DESIGN.md) を優先する。
> 本文中の「配信中のソース切替」「音声スロット」「base scene 任意」に関する
> 初期案は v3.0 の設計レビューで採用せず、v3.1 以降の候補または履歴として扱う。
> OBS 33.0.3 / macOS 27.0.1 の Phase 0 実測は 1.1 と 15 章へ追記し、
> 静的調査だけを Pass 根拠にしない。

## 1. 判定

静的調査の結論は **Conditional Go（条件付き Go）** だった。

NicoFlow 第3版で、カメラ、画面、ウィンドウ、ゲーム画面、マイク、
Windows のデスクトップ音声を扱う動画配信対応は実現可能である。
ただし、NicoFlow が独自に映像をキャプチャ、合成、エンコードするのではなく、
既存方針どおり OBS をキャプチャ、合成、エンコード、配信エンジンとして使う。
`libobs` の埋め込みや独自 WebRTC エンコーダへの置換は行わない。

条件付きとした理由は次のとおり。

- OBS WebSocket は入力作成、設定変更、シーン配置、音声、状態イベントを公開している。
- 一方で入力 kind、設定キー、対応 OS バージョンは macOS と Windows、
  OBS 28 / 30 / 31 / 33 で完全には一致しない。
- カメラ、マイク、画面収録の権限は OBS のプロセスに付与され、
  NicoFlow がダイアログを自動操作することはできない。
- ユーザーの既存シーンや音声を推測で変更すると、二重音声、不要な映像公開、
  シーン破壊につながる。
- 本調査は公式ソース、`obws 0.14`、ローカル OBS 33.0.3 のプラグイン構成を使った
  静的調査であり、カメラ、画面、音声の実機入力試験はまだ実施していない。

Phase 0実機では、scene/input UUID、nested wrapper、base transform、cleanup、
JPEG生成、camera/microphoneのtarget列挙まで成立した。一方、macOSでcameraと
screenの実映像を確認できず、`screen_capture` のtarget列挙はOBSを2回クラッシュ
させた。WindowsとOBS 31も未実施であるため、現時点の総合判定は
**Conditional Go / Phase 0未完了** とする。

### 1.1 Phase 0実機結果

実施環境:

| 項目 | 実測値 |
|---|---|
| 日付 | 2026-12-12 |
| OS | macOS 27.0.1 arm64 |
| OBS | 33.0.3 |
| obs-websocket | 5.7.6 |
| RPC | 1 |
| Canvas | 1728x1117 |
| 配信 | 全試験の前後とも停止 |
| 録画・画像保存 | なし |
| 使用scene | `NicoFlow Phase0 Video` 接頭辞の専用sceneのみ |

Pass:

- `GetVersion.availableRequests` は必要28 requestをすべて含み、JPEGをサポートした。
- `CreateScene` / `CreateInput` からUUIDを取得し、名前変更後もUUIDで解決できた。
- OBS正常再起動後もscene UUID、wrapper内のbase scene参照UUIDは安定した。
  この再起動試験は`run core`で作成したsceneだけを対象としており、input UUIDの
  再起動後安定性は未検証である。
- base sceneをwrapperへnested配置し、1728x1117へcontain・中央配置できた。
  `boundsType=none`、position中央、scale 1.0を読み戻した。
- wrapperをprogram sceneにした1.5秒後、640x360 JPEGを取得できた。
  不透明white fixtureは平均輝度255、全サンプル255で、nested合成を確認した。
- program scene切替後、元sceneへ復帰し、読み戻したprogram scene UUIDが一致した。
  scene名は再確認していない。
- 削除RPC直後の一覧は反映が遅れる場合があった。最大1秒の再読みで、
  作成した入力とsceneの完全削除を確認した。
- `macos-avcapture`: kind、default settings、`device`候補2件、rename、
  `enable_audio=false`、mute読み戻しを確認した。
- `screen_capture`: kind、default settings、`hide_obs=true`、mute読み戻しを確認した。
- `coreaudio_input_capture`: kind、`device_id`候補2件、mute読み戻しを確認した。

Blocked / Fail:

- camera候補2件をそれぞれ設定し、設定値の読み戻しは成功したが、wrapperを
  program sceneにした1.5秒後のJPEGは平均輝度0だった。macOS camera権限または
  デバイス供給を切り分ける必要がある。
- screen入力は作成できたが、`display_uuid`、`display`、`monitor_id`、`window` の
  `GetInputPropertiesListPropertyItems` はすべて復号エラーになり、直後に
  obs-websocketがクラッシュした。再現は2回で、診断レポートは
  `OBS-2026-12-12-105409.ips` と `OBS-2026-12-12-105758.ips`。
  クラッシュしたスレッドはいずれもobs-websocket内だった。
- screen入力の既定targetでは、program scene経由のJPEGも平均輝度0だった。
  安全なtarget選択経路が未確定であり、画面収録の実映像はBlockedとする。
- groupが存在しなかったため、`GetGroupSceneItemList` の実応答は未検証。
- wrapperからbaseへの読み取り専用walkは成功したが、実cycleを作った拒否試験は未実施。
- Windows 11、OBS 31、カメラ/マイク権限拒否、実音声、8 GB負荷は未実施。

## 2. 調査範囲

### 2.1 対象

- カメラ映像
- デスクトップ画面
- 特定ウィンドウ
- macOS の特定アプリケーション
- Windows のゲーム画面
- マイク
- Windows のデスクトップ音声、アプリケーション音声
- macOS 13 以降の画面音声、アプリケーション音声
- NicoFlow 所有の映像ソースと専用シーンの構成
- ソース変更中の障害復旧

### 2.2 対象外

- NicoFlow 自身による H.264 / AV1 エンコード
- `libobs` の埋め込み
- OBS UI の WebView への埋め込み
- OBS の全設定、全フィルタ、全プラグインの管理
- YouTube の配信枠作成、OAuth、ストリームキー管理
- 4K60、複数カメラ、複数ゲームの同時合成
- 権限ダイアログ、更新ダイアログの自動操作
- ユーザー起動 OBS の無断終了、非表示、設定変更

## 3. 現行実装との接続点

現行第2版は、OBS を別プロセスとして起動し、`obws` 経由で配信開始、停止、
画像ソース、シーンアイテム、transform を制御している。

主な接続点は次のとおり。

| 現行要素 | 第3版での扱い |
|---|---|
| `StudioController` | 映像ソースの状態機械、排他、復旧も調整する |
| `ObsImageTransport` | 画像専用のまま維持し、映像用 trait を混在させない |
| `ObwsImageTransport` | 接続、イベント購読、raw request の実装参考にする |
| `StudioSnapshot` | `video` スナップショットを追加する |
| `web/studio_state.js` | revision reducer を動画状態にも再利用する |
| `config.rs` | v2 から v3 への移行を追加する |

推奨する新しい境界は次のとおり。

```text
StudioController
  ├─ ImageStore / ObsImageTransport       既存
  ├─ VideoSourceManager                   新規
  ├─ ObsVideoTransport                    新規
  └─ CaptureCapabilityAdapter             OS / OBS 差分を閉じ込める
```

`VideoSourceManager` は映像ファイルを管理するのではなく、NicoFlow が所有または
明示登録した OBS 入力ソース、シーンアイテム、選択対象、音声 binding を管理する。
画像の不変世代ストアとは責務を分ける。

## 4. WebSocket API の実現可否

`obws 0.14` と obs-websocket 5 系で、第3版に必要な API は提供されている。

| 機能 | API / イベント | 判定 |
|---|---|---|
| 利用可能 kind の列挙 | `GetInputKindList` | 利用可能 |
| kind の既定設定取得 | `GetInputDefaultSettings` | 利用可能 |
| 入力ソース作成 | `CreateInput` | 利用可能 |
| 入力設定変更 | `SetInputSettings` | 利用可能 |
| デバイス、画面、ウィンドウ一覧 | `GetInputPropertiesListPropertyItems` | 利用可能 |
| シーン作成、切替 | `CreateScene`, `SetCurrentProgramScene` | 利用可能 |
| シーンアイテム作成、削除、並び替え | `CreateSceneItem`, `RemoveSceneItem`, `SetSceneItemIndex` | 利用可能 |
| 位置、スケール、bounds、crop | `GetSceneItemTransform`, `SetSceneItemTransform` | 利用可能 |
| 表示、非表示 | `SetSceneItemEnabled` | 利用可能 |
| ミュート、音量、音声トラック | `GetInputMute`, `SetInputVolume`, `SetInputAudioTracks` | 利用可能 |
| 音声メーター | `InputVolumeMeters` イベント | 利用可能。高頻度 |
| 低解像度プレビュー | `GetSourceScreenshot`, `SaveSourceScreenshot` | 利用可能 |
| 入力、シーン、配信状態イベント | `Input*`, `Scene*`, `StreamStateChanged` | 利用可能 |

接続時の `GetVersion` は `availableRequests` と `supportedImageFormats` を返す。
動画機能の capability 判定には OBS のメジャーバージョンだけでなく、
この `availableRequests` と `GetInputKindList` を使う。

### 4.1 型定義の静的確認

`obws 0.14.0` のローカル crate 定義では次を確認した。

- `CreateInput` 応答の `inputUuid`
- `CreateScene` 応答の `sceneUuid`
- `CreateSceneItem` の `sceneItemId`
- `SceneItem.isGroup`
- `GetGroupSceneItemList` と `SceneItems::list_group`
- `GetSceneItemSource`

これはコンパイル可能な API 型の確認であり、OBS 31 / 33 の実応答、UUID の
再起動後の安定性、名前変更追跡を保証しない。Phase 0 で実機確認する。

## 5. OS 別ソース kind

### 5.1 macOS

OBS 公式ソースで確認した kind は次のとおり。

| 用途 | OBS 28 | OBS 30 / 31 / 33 | 備考 |
|---|---|---|---|
| カメラ | `av_capture_input` | `macos-avcapture` | OBS 28 は versioned kind を返す場合がある |
| キャプチャカード | 同上 | `macos-avcapture-fast` | 低遅延向け |
| 画面、ウィンドウ、アプリ | `screen_capture` | `screen_capture` | macOS 12.5 以降 |
| 従来の画面 | `display_capture` | `display_capture` | 新しい OS では deprecated |
| 従来のウィンドウ | `window_capture` | `window_capture` | 新しい OS では deprecated |
| マイク | `coreaudio_input_capture` | `coreaudio_input_capture` | 安定 |
| 音声出力 | `coreaudio_output_capture` | `coreaudio_output_capture` | システム音声は環境依存 |
| デスクトップ、アプリ音声 | なし | `sck_audio_capture` | OBS 30 以降かつ macOS 13 以降 |

`screen_capture` の `type` は次の値を使う。

| 値 | 内容 |
|---:|---|
| `0` | ディスプレイ |
| `1` | ウィンドウ |
| `2` | アプリケーション |

OBS 33 のカメラ設定には `device`、`use_preset`、`preset`、
`supported_format`、`buffering`、`frame_rate`、`enable_audio` がある。
OBS 28 のカメラは `input_format`、`color_space`、`video_range` なども使う。
同じ「カメラ」でも全設定キーを共通化してはいけない。

OBS 28 の画面キャプチャは `display` を整数で持つが、OBS 30 以降は
`display_uuid` を使う。ここも固定 JSON の使い回しはできない。

### 5.2 Windows

OBS 28 / 30 / 31 / 33 で kind 名は安定していた。

| 用途 | kind | 備考 |
|---|---|---|
| カメラ、キャプチャカード | `dshow_input` | DirectShow |
| ディスプレイ | `monitor_capture` | DXGI または WGC |
| ウィンドウ | `window_capture` | BitBlt または WGC |
| ゲーム | `game_capture` | ゲームフック。制約が多い |
| マイク | `wasapi_input_capture` | WASAPI |
| デスクトップ音声 | `wasapi_output_capture` | WASAPI |
| アプリ音声 | `wasapi_process_output_capture` | Windows 10 2004 以降 |

Windows 10 1809 では `wasapi_process_output_capture` を利用できない。
プロジェクトの対応下限を維持するなら、Windows 10 1809 では
アプリ音声を `Blocked` または非対応と表示する。

`game_capture` と `window_capture` は `capture_audio` で子音声ソースを
作れるが、Windows 公式 locale にも二重音声の注意がある。
第3版 MVP では映像と音声を別スロットにし、`capture_audio` の暗黙作成を
初期値にしない。

## 6. 入力設定の差分管理

入力 kind ごとの設定キーは OBS バージョンと OS で異なる。
そのため、NicoFlow は任意の `serde_json::Value` を画面から受け取って
そのまま `SetInputSettings` へ渡さない。

推奨手順は次のとおり。

1. `GetInputKindList(false)` で kind の存在を確認する。
2. `GetInputDefaultSettings(kind)` で既定設定を取得する。
3. アダプターが許可したキーだけを overlay する。
4. OBS に設定を書き込む。
5. `GetInputSettings` で許可キーを読み戻す。
6. 一致しなければ旧設定へ戻す。
7. 戻せない場合は `Uncertain` として `OBS を表示` を提示する。

代表的な設定キーは次のとおり。

| 対象 | 主なキー |
|---|---|
| macOS カメラ | `device`, `preset`, `frame_rate`, `supported_format`, `enable_audio` |
| macOS 画面 | `type`, `display_uuid`, `window`, `application`, `show_cursor`, `hide_obs` |
| macOS マイク | `device_id`, `enable_downmix` |
| Windows カメラ | `video_device_id`, `resolution`, `frame_interval`, `video_format`, `audio_device_id` |
| Windows 画面 | `monitor_id`, `method`, `capture_cursor`, `force_sdr` |
| Windows ウィンドウ | `window`, `method`, `priority`, `client_area`, `cursor` |
| Windows ゲーム | `capture_mode`, `window`, `priority`, `anti_cheat_hook`, `capture_overlays` |
| Windows 音声 | `device_id`, `use_device_timing` |
| Windows アプリ音声 | `window`, `priority` |
| macOS 13 以降の音声 | `type`, `application` |

デバイス一覧、ウィンドウ一覧は `GetInputPropertiesListPropertyItems` を使う。
一覧にはウィンドウタイトル、ユーザー名、アプリパスが含まれる可能性があるため、
通常ログ、エラー envelope、commit、スクリーンショットへそのまま出さない。

## 7. 音声

### 7.1 基本方針

- v3.0 で NicoFlow が新規作成・管理する音声はマイク 1 系統だけとする。
- 既存のデスクトップ音声、アプリ音声、音声ミキサー設定は変更・複製・削除しない。
- 既存音声は選択した base scene 内でそのまま利用する。
- 映像入力の埋め込み音声は、adapter が安全に無効化できる場合だけ無効化する。
- 同じ target の未ミュート音声入力が残る場合は配信開始を拒否する。
- `InputVolumeMeters` は v3.0 の Must とせず、購読しない。

### 7.2 macOS

- マイクは `coreaudio_input_capture` で扱える。
- システム音声は macOS 13 以降の `sck_audio_capture` または
  画面キャプチャ内蔵音声を使う。
- macOS 12 では標準 OBS だけでのシステム音声取得を MVP の Pass 条件にしない。
  仮想音声デバイスは外部依存として分離する。
- 画面収録、カメラ、マイクの TCC 許可後、OBS の再起動が必要になる場合がある。

### 7.3 Windows

- マイクは `wasapi_input_capture`。
- デスクトップ音声は `wasapi_output_capture`。
- アプリ音声は Windows 10 2004 以降で `wasapi_process_output_capture`。
- OS のプライバシー設定でマイク、カメラが禁止されている場合、
  OBS WebSocket から許可を変更できない。
- 配信アプリ、ゲーム、音声アプリを同じ GPU や音声デバイスに揃えられない場合は
  音声欠落、黒画面、音ずれが起こり得る。

## 8. 合成方式

### 8.1 比較

| 方式 | 長所 | 短所 | 判定 |
|---|---|---|---|
| 現在のユーザーシーンへ直接追加 | 実装が短い | 既存ソースの順序、transform、シーン切替を壊しやすい | 非推奨 |
| NicoFlow 専用ラッパーシーン | 既存シーンを保持し、重ね順を固定できる | プログラムシーンの切替管理が必要 | 推奨 |
| ユーザーに毎回 OBS で合成させる | 安全 | 第3版の価値が小さい | 補助経路として維持 |

### 8.2 推奨するラッパー構成

NicoFlow は `NicoFlow Studio` のような専用シーンを作り、次の順序で合成する。

```text
上
  NicoFlow コメントブラウザ
  NicoFlow 管理画像
  NicoFlow 管理カメラ、画面、ウィンドウ、ゲーム
  ユーザーが明示選択した既存ベースシーン
下
```

既存ベースシーンは削除せず、ラッパーシーン内のシーンソースとして参照する。
利用者が現在 scene を既定候補として確認または変更し、base scene を確定してから
ラッパーシーンを作る。base scene 未確定では準備しない。

配信開始前にラッパーシーンへ切り替える。配信中にユーザーが OBS で別シーンへ
切り替えた場合は、NicoFlow が勝手に戻さず `NeedsAttention` とする。
配信停止後は、利用者が scene を変更していない場合に限り、配信前の元 scene へ
自動復帰する。利用者が変更した場合は戻さない。

### 8.3 管理所有

- 新規作成する入力名は `NicoFlow ... <UUID短縮>` とし、表示名変更に依存しない。
- OBS の input UUID を保存し、名前より UUID を優先して照合する。
- v3.0 では NicoFlow が新規作成した `Managed` だけを設定変更、削除できる。
- 既存映像・音声ソースの `Bound` 登録は v3.1 以降の候補とし、v3.0 では行わない。
- 管理対象外ソースを名前の類似や現在の選択状態から推測しない。

## 9. 設定、IPC、フロント状態

### 9.1 設定 v3

`CURRENT_VERSION` を `3` に上げ、v2 から次の安全な既定値を追加する。

```json
{
  "version": 3,
  "studio": {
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

- `video.enabled=false` は配信中に scene を変えず `disableRequested` を保存し、
  配信停止後に v2 構成へ戻してから確定する。
- `studio.enabled=false` は第2版同様、Studio 接続だけを閉じ、
  ユーザー OBS と配信を止めない。
- v2 から v3 への移行前にバックアップを作る。
- 未知バージョンは上書きせず拒否する。
- 新設定の検証では、base/wrapper、purpose/kind、role、重複 UUID を確認する。

### 9.2 snapshot

`StudioSnapshot` に独立した `video` を追加する。

```text
VideoSnapshot
  phase: disabled | unsupported | needs_consent | needs_selection
       | ready | needs_preview | preparing | prepared | disabling
       | needs_attention | failed | uncertain
  capabilities
  purpose
  selection
  selectionRevision / previewedRevision
  composition
  operation
  microphoneMuted
  preview
  disableRequested
  message
```

画像の `Importing / Applying / Applied / Failed / Uncertain` と同じく、
動画でも `Probing / Applying / Applied / Failed / Uncertain / NeedsAttention` を
正直に表示する。Busy 中も配信停止と `OBS を表示` は待たせない。

### 9.3 プレビュー

WebView で 30 fps のスクリーンショットを取り続けない。

- prepare が wrapper の 1 枚を自動取得し、手動更新も可能とする。
- 必要な場合も最大幅 640 px、JPEG、1〜2 秒間隔。
- 配信中の常時プレビューは OBS の GPU 負荷に追加負荷をかけるため、
  8 GB Windows 機の MVP では既定オフとする。
- 最新の selectionRevision と一致する preview がない場合は開始しない。

## 10. 権限と安全

### 10.1 権限

| OS | 権限 | 対応 |
|---|---|---|
| macOS | カメラ | OBS の TCC ダイアログをユーザーが処理 |
| macOS | マイク | 同上 |
| macOS | 画面収録 | システム設定で OBS を許可。再起動が必要な場合あり |
| Windows | カメラ | OS のカメラプライバシー設定 |
| Windows | マイク | OS のマイクプライバシー設定 |
| Windows | 画面、ゲーム | 保護対象、UAC、管理者権限、GPU 条件あり |

NicoFlow は権限を自動承認しない。権限要求、更新、警告が疑われる場合は
`NeedsAttention` とし、`OBS を表示` を必須にする。

### 10.2 プライバシー

第2版の [利用条件](../TOS.md) は「デスクトップ、他のアプリ、音声を
キャプチャしない」と明記している。第3版の実装前に、少なくとも次を更新する。

- 初回の動画機能オプトイン
- カメラ、画面、音声の取得開始を常にユーザー操作にする
- 取得中を NicoFlow と OBS の両方で判別できる表示
- 対象アプリ、ウィンドウ名をログへ残さない
- スクリーンショットを診断へ自動添付しない
- 配信先、ストリームキー、WebSocket パスワードを引き続き扱わない

## 11. 性能

8 GB Windows 11 の既存検証では、OBS 1920x1080 / 60 fps で
エンコーダー高負荷と 12.2% のフレームスキップが発生している。
第3版の初期基準は次とする。

| 項目 | MVP 基準 |
|---|---|
| 出力 | 1280x720 または 1920x1080 |
| FPS | 30 |
| エンコーダー | GPU ハードウェア H.264 |
| 同時映像 | カメラ 1 + 画面またはゲーム 1 |
| プレビュー | 手動または低頻度 |
| 4K / 60 fps | MVP 対象外 |

8 GB 環境ではゲーム本体、OBS、NicoFlow、ブラウザの同時使用でメモリ不足になり得る。
カメラと画面だけであれば 1080p30 の検証対象にできるが、ゲーム実況は
ゲームの要件と実測メモリを別途確認する。

## 12. 障害注入

| 障害 | 期待する状態 |
|---|---|
| WebSocket 切断 | `Reconnecting`。配信は OBS に維持させる |
| WebSocket 認証失敗 | `NeedsAttention`。パスワードは取得しない |
| OBS 再起動 | source UUID、kind、scene を再照合 |
| カメラ切断 | 対象だけ `NeedsAttention`。他ソースは維持 |
| 権限拒否 | `NeedsAttention`。OBS 表示導線 |
| 画面対象消失 | 自動切替せず `NeedsAttention` |
| ソース削除 | 勝手に再作成せず `SOURCE_MISSING` / `NeedsAttention` |
| 設定書き込み失敗 | 読み戻し後に旧設定へ復帰 |
| 復帰失敗 | `Uncertain`。配信は止めず OBS を表示 |
| ディスク不足 | 映像ストアは使わないため直接影響なし。画像取込は既存仕様で失敗 |
| OBS モーダル | `NeedsAttention`。自動操作しない |

## 13. 実装フェーズ

この章の初期 6 Phase 案は設計レビューで置き換えた。実装順序、終了条件、
チェックボックスは
[第3版 実装計画](../OBS_VIDEO_STREAMING_IMPLEMENTATION_PLAN.md) を正とする。

v3.0 では配信中の映像ソース切替、デスクトップ音声・アプリ音声の管理、
音声メーターを実装しない。配信中の変更はマイクミュートと、準備済み画像スロットの
file 差し替えだけとする。

## 14. Go / Blocked マトリクス

v3.0 の Go 判定はカメラ、画面、ウィンドウ、Windows ゲーム、マイク、
macOS 12.5+ / Windows 11、OBS 31 / 33 に限定する。次の表のデスクトップ音声、
アプリ音声、配信中の切替は将来候補であり、v3.0 の Pass 条件に含めない。

| 項目 | 判定 | 条件 |
|---|---|---|
| カメラ | Blocked（macOS 33.0.3実映像） | 入力作成と候補列挙はPass。権限またはデバイス供給を解消し、非黒frameを確認する |
| ディスプレイ | Conditional Go（macOS 33.0.3） | target列挙は行わず、OBS UIで対象を確定する代替経路を実装。実映像と権限拒否は未確認 |
| ウィンドウ | Conditional Go | OBS UIでNicoFlow窓の実映像を目視。NicoFlowは候補列挙0件でmanaged sourceを採用 |
| macOS アプリ画面 | Conditional Go | macOS 12.5+、対象 bundle の消失対応 |
| Windows ゲーム画面 | Conditional Go | 失敗時は自動 fallback せず画面またはウィンドウを案内 |
| マイク | Conditional Go（API） | kind、device候補、mute読み戻しはPass。実音声とA/Vずれは未検証 |
| Windows デスクトップ音声 | Future | v3.0 は既存 OBS 設定を変更しない |
| Windows アプリ音声 | Future | v3.0 対象外 |
| macOS システム音声 | Future | v3.0 対象外。既存 OBS 設定を利用 |
| 8 GB Windows 1080p30 | Conditional Go | ハードウェアエンコーダー、GPU 実測 |
| Windows 1080p60 | Blocked | 現行実機でスキップ実績あり |
| 4K、複数同時キャプチャ | Blocked | MVP 対象外 |
| 権限の自動承認 | No-Go | 安全条件に反する |
| ユーザーシーンの無断変更 | No-Go | 安全条件に反する |
| libobs 埋め込み | No-Go | 現行アーキテクチャを維持する |
| 独自エンコーダへの置換 | No-Go | OBS の安定性を失う |

## 15. 未検証と次の作業

Phase 0で確認済みの項目と、未検証項目を分離する。

確認済み:

- macOS 27.0.1 / OBS 33.0.3でscene UUIDとwrapper内base scene参照UUIDが
  OBS再起動後も安定する。input UUIDの再起動後安定性は未検証。
- nested base scene、contain中央配置、program scene切替、JPEG preview、元scene復帰。
- camera、screen、microphoneのkind作成と、それぞれの限定された設定読み戻し。
- テスト用scene/入力だけをUUIDでcleanupできる。
- 既存NicoFlow scene/inputを変更せず、試験前後の配信状態が停止のままである。

Blocked:

- macOS cameraの非黒frame。OBSのカメラ権限、実デバイス、選択candidateを
  OBS UIまたは権限設定で確認する。権限dialogは自動操作しない。
- macOS screenのtarget列挙は `GetInputPropertiesListPropertyItems` を使わず、
  OBS UIで対象を確定する代替経路を実装した。displayの実映像と権限拒否は未確認。
- screen収録権限の拒否時挙動。許可dialogは実測したが、拒否後の応答を未確認。
- camera / microphone権限を拒否した場合の応答と、実音声・A/Vずれ。
- group内scene item、実cycle、OBS 31、Windows 11、OBS 28 / 30のv2回帰。
- 8 GB Windowsでの同時負荷、30分限定公開、配信中の画像差し替えとの結合。

次に行うべき作業:

1. 修正版NicoFlowでOBS UI確定済みwindow sourceのprepareとpreviewを再試験する。
2. macOS camera権限と実デバイスを利用者確認のうえNon-Black frameを再試験する。
3. OBS再起動後のinput UUID、reconcile、実音声を確認する。
4. OBS 31とWindows 11で同じspikeを実行する。

## 16. 参照

- [OBS Studio 33.0.3 mac-avcapture](https://github.com/obsproject/obs-studio/blob/33.0.3/plugins/mac-avcapture/plugin-main.m)
- [OBS Studio 33.0.3 mac-capture](https://github.com/obsproject/obs-studio/tree/33.0.3/plugins/mac-capture)
- [OBS Studio 33.0.3 win-capture](https://github.com/obsproject/obs-studio/tree/33.0.3/plugins/win-capture)
- [OBS Studio 33.0.3 win-wasapi](https://github.com/obsproject/obs-studio/blob/33.0.3/plugins/win-wasapi/win-wasapi.cpp)
- [OBS Studio 33.0.3 win-dshow](https://github.com/obsproject/obs-studio/blob/33.0.3/plugins/win-dshow/win-dshow.cpp)
- [OBS Studio 28.1.2 mac-avcapture](https://github.com/obsproject/obs-studio/blob/28.1.2/plugins/mac-avcapture/av-capture.mm)
- [obs-websocket protocol](https://github.com/obsproject/obs-websocket/blob/master/docs/generated/protocol.md)
- `obws 0.14.0` の inputs / scenes / scene_items / sources / media_inputs API
