# NicoFlow 第3版 OBS 動画配信 テスト・受け入れ計画

| 項目 | 内容 |
|---|---|
| 状態 | Draft 2.4（実装・自動テスト・macOS display / window再検証Pass、macOS 30分18秒限定公開配信Partial Pass、限定公開チャット・ログアウト視聴Pass、macOS camera / 実音声Incomplete、Windows 11 / OBS 33画面・限定公開配信Partial Pass、視聴者側A/V同期Blocked） |
| 親文書 | [第3版 OBS 動画配信 要件定義](OBS_VIDEO_STREAMING.md) |
| 詳細設計 | [第3版 OBS 動画配信 詳細設計](OBS_VIDEO_STREAMING_DETAILED_DESIGN.md) |
| 実装計画 | [第3版 OBS 動画配信 実装計画](OBS_VIDEO_STREAMING_IMPLEMENTATION_PLAN.md) |
| 既存テスト計画 | [OBS Hidden Studio テスト・受け入れ計画](OBS_HIDDEN_STUDIO_TEST_PLAN.md) |
| Windows受入 | [Windows 11 実機受け入れ記録](WINDOWS_11_V3_ACCEPTANCE.md) |
| macOS受入 | [macOS 実機受け入れ記録](MACOS_V3_ACCEPTANCE.md) |
| 対象ブランチ | `codex/obs-video-streaming-v3` |
| 基準 commit | `9af4cbffe5b2ec31df04b5843d7690a0f04c2ec289e906db818ae95272cd10f1` |
| 最終更新 | 2026-12-13 |

## 1. 目的

本書は第3版の動画配信 MVP について、全 Must 要件を自動テスト、contract、
integration、実 OBS、macOS / Windows 実機、限定公開配信へ割り当てる。

2026-12-12 に macOS 27.0.1 / OBS 33.0.3 で Phase 0 と第3版実機受け入れを
実施した。scene 構成、UUID 追跡、program scene 中の JPEG 合成、camera / display /
windowの実映像、mic、mute、cleanupはPassした。macOSのcameraとdisplayは、
危険なtarget property列挙を使わずOBS UIで対象を確定する経路でprepare、preview、
配信中previewまで確認した。OBS再起動後の再選択・再照合、管理マイクの実入力、
所有OBSの連動終了、限定公開30分超の配信も実機確認した。最終候補では配信中の
画像20回差し替えもPassした。独立した視聴者側A/V同期、一部の障害注入、
Windows / OBS 31は未完了であり、未実行項目をPassとして扱わない。

判定:

- `Pass`: 実施日、環境、結果、証跡が記録され、期待結果と一致した。
- `Fail`: 実施して期待結果と異なった。
- `Blocked`: 必要機材、権限、配信枠、承認がないため実施できなかった。
- `Not Run`: まだ実施していない。リリース判定では Pass ではない。

Windows 11 / OBS 33.0.3の2026-12-13実機結果は
[Windows 11 実機受け入れ記録](WINDOWS_11_V3_ACCEPTANCE.md) を正とし、macOSの
結果を流用しない。

## 2. 品質目標

| 目標 | 判定 |
|---|---|
| v2 回帰 | 動画無効時、既存コメント、画像、配信、OBS 操作に差分がない |
| 管理対象限定 | NicoFlow が作成・明示同意した UUID の source / scene だけを変更する |
| 配信安全 | 配信中の映像構成変更を拒否し、停止と OBS 表示を妨げない |
| 状態の正直さ | Applying、Applied、Failed、Uncertain、NeedsAttention を区別する |
| 復旧 | 権限、切断、OBS 再起動、scene 変更、rollback 失敗から安全側へ遷移する |
| 秘匿 | キー、password、token、window / device / app 名、path、画像を漏らさない |
| 性能 | 8 GB Windows 11 で 720p30 または 1080p30 を扱える |
| 互換性 | 動画は macOS 12.5+ / Windows 11 / OBS 31 / 33、v2 は既存範囲を維持 |

## 3. テスト階層

| 階層 | 目的 | 実行 |
|---|---|---|
| Unit | config、validation、純粋状態、transform、adapter key |
| Contract | `ObsVideoTransport`、scene composition、transaction、error envelope |
| Integration | fake WebSocket、journal、reconcile、config save、reducer |
| UI | 状態表示、操作制約、keyboard、長い文字、DPI、重なり |
| System | 実 OBS 31 / 33、macOS / Windows、権限 |
| Live acceptance | 限定公開 30 分以上、実映像、実音声、実コメント |
| Regression | 既存 Hidden Studio Must 全件 |

## 4. 要件トレーサビリティ

### 4.1 UX

| 要件 | テスト |
|---|---|
| UX-01 | UI-V3-01, SYS-V3-01 |
| UX-02 | UI-V3-02, SYS-V3-01 |
| UX-03 | UI-V3-03, SYS-V3-10 |
| UX-04 | UI-V3-04 |
| UX-05 | U-CFG-01, UI-V3-05 |
| UX-06 | UI-V3-06, C-VID-15 |
| UX-07 | UI-V3-07, SYS-V3-20 |
| UX-08 | U-STATE-01, UI-V3-08, UI-V3-20, UI-V3-21 |

### 4.2 映像

| 要件 | テスト |
|---|---|
| VID-01 | C-VID-01, SYS-V3-01, SYS-V3-02 |
| VID-02 | C-VID-02, C-VID-03, SYS-V3-03, SYS-V3-04 |
| VID-03 | C-VID-14, SYS-V3-05 |
| VID-04 | C-VID-04, UI-V3-09, SYS-V3-06 |
| VID-05 | U-CFG-02, C-VID-05 |
| VID-06 | C-PREP-06, I-VID-01, UI-V3-10 |
| VID-07 | C-VID-06, P-V3-01 |
| VID-08 | C-VID-07, C-LIVE-14, C-LIVE-15, UI-V3-11, UI-V3-22 |
| VID-09 | U-TRANS-01, U-TRANS-02, SYS-V3-06 |
| VID-10 | C-VID-08, SYS-V3-07 |
| VID-11 | C-VID-09, SEC-V3-01 |
| VID-12 | C-VID-10, C-SCENE-17, I-VID-02 |

### 4.3 音声

| 要件 | テスト |
|---|---|
| AUD-01 | C-VID-11, SYS-V3-08 |
| AUD-02 | C-VID-12, SYS-V3-08 |
| AUD-03 | C-VID-13, C-VID-22, SYS-V3-09 |
| AUD-04 | C-VID-16, I-VID-03 |
| AUD-05 | C-VID-17, I-VID-04 |
| AUD-06 | UI-V3-12, DOC-V3-01 |
| AUD-07 | U-AUD-01, P-V3-02 |

### 4.4 シーン、配信

| 要件 | テスト |
|---|---|
| OBS-01 | SEC-V3-02 |
| OBS-02 | C-SCENE-01, C-SCENE-02, C-SCENE-16, I-SCENE-01 |
| OBS-03 | C-SCENE-03, I-SCENE-02 |
| OBS-04 | U-SOURCE-01, C-SOURCE-01, SYS-V3-11 |
| OBS-05 | C-LIVE-01, I-LIVE-01, SYS-V3-12 |
| OBS-06 | C-LIVE-02, I-LIVE-02, SYS-V3-13 |
| LIVE-01 | REG-V2-01, SYS-V3-12 |
| LIVE-02 | C-LIVE-03, UI-V3-13 |
| LIVE-03 | C-LIVE-04, I-LIVE-03 |
| LIVE-04 | C-LIVE-05, SYS-V3-14 |
| LIVE-05 | REG-V2-02, SYS-V3-15 |

### 4.5 設定、互換性

| 要件 | テスト |
|---|---|
| CFG-01 | U-CFG-01, I-CFG-01 |
| CFG-02 | U-CFG-03, U-CFG-04, I-CFG-02 |
| CFG-03 | C-CFG-01, REG-V2-03 |
| CFG-04 | C-CFG-03, C-LIVE-11, C-LIVE-12, C-LIVE-13, REG-V2-04, I-CFG-03, I-SCENE-07 |
| CFG-05 | U-CAP-01, C-CAP-01 |
| CFG-06 | C-CAP-02, SYS-V3-16 |
| COMP-01 | SYS-MATRIX-01 |
| COMP-02 | REG-V2-05, SYS-MATRIX-02 |
| COMP-03 | DOC-V3-01, SYS-V3-17 |

### 4.6 安全、性能

| 要件 | テスト |
|---|---|
| SAFE-01 | UI-V3-14, SYS-V3-18 |
| SAFE-02 | C-VID-18, SYS-V3-19 |
| SAFE-03 | REG-V2-06, SYS-V3-15 |
| SAFE-04 | SEC-V3-03 |
| SAFE-05 | SEC-V3-01, SEC-V3-04 |
| SAFE-06 | UI-V3-15, DOC-V3-02 |
| PERF-01 | P-V3-03, SYS-V3-21 |
| PERF-02 | P-V3-04, SYS-V3-22 |
| PERF-03 | P-V3-05, SYS-V3-23 |

## 5. Unit テスト

### 5.1 設定

| ID | 内容 | 期待結果 |
|---|---|---|
| U-CFG-01 | v2 設定を v3 へ移行し `video.enabled=false` | 既存値保持、video 既定値追加、version=3 |
| U-CFG-02 | primary / overlay / microphone の cardinality と role | 不正な組合せを validation error |
| U-CFG-03 | 未知 version 4 | 上書きせず読み込み拒否、backup |
| U-CFG-04 | 壊れた JSON、型不正 | 元ファイルを上書きせず安全な警告 |
| U-CFG-05 | UUID 重複、空 UUID、制御文字 | 拒否 |
| U-CFG-06 | purpose と primary kind の不一致 | 拒否 |
| U-CFG-07 | base scene = wrapper scene | 拒否 |
| U-CFG-08 | scene / source 名 200 文字、制御文字 | 境界内受理、範囲外拒否 |
| U-CFG-09 | v1 から v3 の連鎖移行 | v2 を経由した結果と同じ |
| U-CFG-10 | v2 の画像スロット、OBS 設定、server 設定 | 値が1つも欠落しない |
| U-CFG-11 | `disableRequested=true` の保存と再起動 | 復帰完了まで `enabled=true` を維持 |
| U-CFG-12 | `enabled=false` かつ `disableRequested=true` | 不正状態として読み込み拒否 |
| U-CFG-13 | 画像スロット `sourceUuid=null` / 設定済み | v2 互換、UUID 形式・重複を検証 |

### 5.2 Capability

| ID | 内容 | 期待結果 |
|---|---|---|
| U-CAP-01 | OBS 31 / 33 と必要 request が揃う | supported=true |
| U-CAP-02 | OBS 28 / 30 | video unsupported、v2 supported |
| U-CAP-03 | request 1件不足 | 対応理由コード付き unsupported |
| U-CAP-04 | input UUID 欠落 | unsupported、動画 OBS 変更なし |
| U-CAP-05 | required kind 欠落 | その目的だけ unsupported |
| U-CAP-06 | JPEG screenshot 非対応 | preview 無効、他の準備は影響を明示 |
| U-CAP-07 | `GetGroupSceneItemList`、scene/source UUID 欠落 | video unsupported、v2 は継続 |

### 5.3 状態

| ID | 内容 | 期待結果 |
|---|---|---|
| U-STATE-01 | Probing→Applying→Applied→Prepared の正常遷移 | 各状態を正直に表現 |
| U-STATE-02 | 古い revision の event | 状態を巻き戻さない |
| U-STATE-03 | Applying 中の Busy 要求 | OBS を重複変更しない |
| U-STATE-04 | Failed と previous_preserved=true | 旧映像を維持した表示 |
| U-STATE-05 | rollback 失敗 | Uncertain、開始不可 |
| U-STATE-06 | stream Live 中の映像構成 command | 拒否、mute と stop は許可 |
| U-STATE-07 | purpose/base/primary/overlay/preset 変更 | selectionRevision を増やし preview を失効 |
| U-STATE-08 | prepare 後の自動 preview 成功/失敗 | 成功は revision 一致、失敗は NeedsPreview |
| U-STATE-09 | 配信中の disable request | Disabling、scene/config 変更 0 |

### 5.4 source / audio

| ID | 内容 | 期待結果 |
|---|---|---|
| U-SOURCE-01 | 入力一覧に同名別 UUID がある | 保存 UUID 以外を選ばない |
| U-SOURCE-02 | UUID 入力の名前変更 | UUID で追跡して再利用 |
| U-SOURCE-03 | UUID 入力消失 | 類似名で再作成しない |
| U-SOURCE-04 | settings overlay の許可キー | 許可外 key を OBS へ送らない |
| U-AUD-01 | meter 機能を無効にした v3.0 | `InputVolumeMeters` subscription 0 |
| U-AUD-02 | 同じ target の未ミュート入力を検出 | DuplicateAudioDevice |
| U-AUD-03 | muted の既存入力を検出 | 重複扱いしない |

### 5.5 transform

| ID | 内容 | 期待結果 |
|---|---|---|
| U-TRANS-01 | primary contain 計算 | 比率維持、中央、canvas 内 |
| U-TRANS-02 | overlay 4 隅 + 20% 幅 + 2% 余白 | preset どおり |
| U-TRANS-03 | `boundsType=none` | boundsWidth / boundsHeight を送らない。読み戻しは boundsType のみで判定 |
| U-TRANS-04 | scene item index の上下関係 | comment > image > overlay > primary > base |
| U-TRANS-05 | base scene transform | ユーザー base 内部を変えず wrapper item だけ調整 |

## 6. Contract テスト

### 6.1 映像

| ID | シナリオ | 期待結果 |
|---|---|---|
| C-VID-01 | camera source 作成、設定、読み戻し | UUID 保存、kind 一致、Prepared |
| C-VID-02 | display source 作成、設定、読み戻し | target overlay と再読込一致 |
| C-VID-03 | window source 作成、設定、読み戻し | 対象消失時 NeedsAttention |
| C-VID-04 | display + camera overlay | source 2件、重複なし |
| C-VID-05 | camera-only + overlay 要求 | 拒否 |
| C-VID-06 | preview 要求 | 640 px 以下、JPEG、2 秒 throttle |
| C-VID-07 | Live 中の purpose / source 変更 | OBS request 0、拒否 |
| C-VID-08 | source 消失後 | 自動切替なし、NeedsAttention |
| C-VID-09 | target catalog | 通常ログと snapshot に raw label なし |
| C-VID-10 | settings 書込後 readback 不一致 | 旧設定へ戻し Failed |
| C-VID-11 | microphone 列挙・選択 | Managed UUID と target 一致 |
| C-VID-12 | mute/unmute | Set 1回、readback 成功のみ反映 |
| C-VID-13 | camera embedded audio を無効化・読み戻し | audio disabled を確認 |
| C-VID-14 | Windows game capture 失敗 | GAME_CAPTURE_UNAVAILABLE、fallback なし |
| C-VID-15 | Applying 中に stop / show | stop と show が動画 lock を待たない |
| C-VID-16 | 既存 OBS audio | settings、name、mute を変更しない |
| C-VID-17 | duplicate audio 検出 | base / wrapper scene 合成グラフ内と、どの scene にも属さない global audio を対象に開始不可。別 scene の既存入力は不変で準備継続 |
| C-VID-18 | permission dialog 疑い | NeedsAttention、dialog 操作なし |
| C-VID-19 | target catalog 作成 | role ごとに staged input 1件、prepare で同 UUID を再利用 |
| C-VID-20 | catalog 取消・5 分失効・再起動 | 未採用 staged input だけを UUID 一致で削除 |
| C-VID-21 | 現在 scene を base 候補として列挙 | 現在 scene を印付けるが自動確定しない |
| C-VID-22 | camera embedded audio を無効化できない | EMBEDDED_AUDIO_UNVERIFIED、開始不可 |

### 6.2 scene composition

| ID | シナリオ | 期待結果 |
|---|---|---|
| C-SCENE-01 | wrapper 作成、base 追加 | base は1回、Managed wrapper UUID 保存 |
| C-SCENE-02 | comment / image / overlay / primary / base | 固定順、読み戻し一致 |
| C-SCENE-03 | 同じ名前の user scene / source | 再利用・変更しない |
| C-SCENE-04 | base = wrapper | 拒否、OBS 変更なし |
| C-SCENE-05 | base が wrapper を参照 | cycle 検出、拒否 |
| C-SCENE-06 | base に comment/image が直接存在 | MIGRATION_REQUIRED、同意前変更なし |
| C-SCENE-07 | 移設同意 | base item 外し、wrapper item 作成、transform/enabled 保持 |
| C-SCENE-08 | 移設拒否 | OBS request 0 |
| C-SCENE-09 | 移設途中失敗 | base index、transform、enabled 復元 |
| C-SCENE-10 | 入れ子 scene 内だけに対象 | nested conflict、自動変更なし |
| C-SCENE-11 | 同一 source が base に複数 item | ambiguous、自動変更なし |
| C-SCENE-12 | scene item 順序変更 | managed item だけ並べ替え |
| C-SCENE-13 | source 解決 | UUID 優先、同名別 UUID を拒否 |
| C-SCENE-14 | base scene 未確定で prepare | BASE_SCENE_REQUIRED、OBS request 0 |
| C-SCENE-15 | 対象 source が group 内だけに存在 | BASE_SCENE_NESTED_CONFLICT、group 変更 0 |
| C-SCENE-16 | 画像 source を wrapper へ移設 | 元 item を外し、sourceUuid と sceneName を wrapper 構成へ更新 |
| C-SCENE-17 | 移設後の config save 失敗 | wrapper item 削除、元 item/sceneName/sourceUuid/transform/enabled 復元 |
| C-SCENE-18 | 既存 wrapper を参照する base scene | 自己/循環参照として拒否、OBS 変更 0 |
| C-SCENE-19 | wrapper に旧 primary / 旧 camera の item が残る | desired set 外の wrapper item だけを削除し、source 本体と他 scene の item は不変 |
| C-SOURCE-01 | 保存済み input UUID の名前変更 | 新名前を解決し、同名別 UUID は採用しない |
| C-SOURCE-02 | 保存済み input UUID の消失 | 自動再作成せず SOURCE_MISSING |
| C-SOURCE-03 | source 削除補償 | 今回作成した UUID だけを削除 |
| C-SOURCE-04 | v2 画像 slot の sourceUuid 未設定 | sourceName + kind の一意一致だけ採用し UUID を保存 |
| C-SOURCE-05 | 保存済み画像 sourceUuid と同名別 UUID | 名前へ fallback せず SOURCE_MISSING |

### 6.3 transaction / live

| ID | シナリオ | 期待結果 |
|---|---|---|
| C-PREP-01 | 新規 source + wrapper 成功 | journal commit、Prepared |
| C-PREP-02 | setting 書込失敗 | 新規 source / scene 削除、Failed |
| C-PREP-03 | scene item 作成失敗 | 旧入力設定復元、Failed |
| C-PREP-04 | rollback 失敗 | Uncertain、start 不可 |
| C-PREP-05 | 管理対象外 source | remove / set 0 |
| C-PREP-06 | 正しい選択で prepare | wrapper preview を自動取得し `{snapshot, preview}` を返す |
| C-PREP-07 | 自動 preview 失敗 | NeedsPreview、PREVIEW_FAILED、StartStream 0 |
| C-LIVE-01 | 開始正常 | 元 scene 記録、wrapper 切替、StartStream 1回 |
| C-LIVE-02 | 停止正常・利用者変更なし | 元 scene 復帰 |
| C-LIVE-03 | Prepared でない開始 | StartStream 0 |
| C-LIVE-04 | 接続断中 | StopStream 0、配信維持、Reconnect |
| C-LIVE-05 | OBS 再起動 / source 消失 | start 0、NeedsAttention、OBS 表示 |
| C-LIVE-06 | scene switch 成功後 StartStream 失敗 | 元 scene 復帰 |
| C-LIVE-07 | 利用者が scene 変更 | wrapper へ戻さず NeedsAttention |
| C-LIVE-08 | wrapper へ戻った利用者変更 | 自動復帰しない |
| C-LIVE-09 | 元 scene 消失 | RESTORE_SCENE_FAILED、配信停止は成功 |
| C-LIVE-10 | preview revision が古い | PREVIEW_REQUIRED、StartStream 0 |
| C-LIVE-11 | 配信中に video disable | disableRequested のみ保存、scene/config request 0 |
| C-LIVE-12 | disable 要求後に停止 | comment/image/sceneName を元 v2 構成へ復帰 |
| C-LIVE-13 | v2 構成復帰失敗 | DISABLE_ROLLBACK_FAILED、enabled=false を保存しない |
| C-LIVE-14 | 配信中の画像 slot 作成/binding/fit | IMAGE_COMPOSITION_LOCKED、OBS request 0 |
| C-LIVE-15 | 配信中の既存画像 file 差し替え | 保存 sourceUuid と一致し、wrapper/source/transform 不変、file だけ更新 |

### 6.4 capability / config

| ID | シナリオ | 期待結果 |
|---|---|---|
| C-CAP-01 | OBS 33 必要 request 完備 | video supported |
| C-CAP-02 | OBS 28 | video unsupported、v2 request 維持 |
| C-CAP-03 | reconnect 後 | capability cache 破棄、再 probe |
| C-CFG-01 | `video.enabled=false` | video transport call 0、配信維持 |
| C-CFG-02 | `studio.enabled=false` | WebSocket close、配信 stop 0 |
| C-CFG-03 | v3 構成で配信中に `studio.enabled=false` | WebSocket を閉じず、停止後に復帰を要求 |

## 7. Integration テスト

### 7.1 設定、journal、reconcile

| ID | シナリオ | 期待結果 |
|---|---|---|
| I-CFG-01 | v2 config save→起動 | v3 migration、backup、値保持 |
| I-CFG-02 | config save 失敗 | 旧 config と旧 OBS 設定を維持 |
| I-CFG-03 | Studio 無効→有効 | 既存 v2 復帰、video は自動変更なし |
| I-CFG-04 | disableRequested 保存後にアプリ再起動 | 停止確認後に復帰を再開し、成功まで enabled を false にしない |
| I-VID-01 | preview JPEG 生成 | データ URL は応答だけ、ファイル 0 |
| I-VID-02 | source 作成途中で失敗 | journal と実 OBS から reconcile |
| I-VID-03 | 既存 audio の設定比較 | 既存入力の設定変更 0 |
| I-VID-04 | duplicate audio→mute→retry | 初回停止、解除後 Pass |
| I-APPLY-01 | `applying` journal でプロセス終了 | 新規 Managed だけ cleanup |
| I-APPLY-02 | `verifying` journal で応答喪失 | Uncertain、成功表示なし |
| I-APPLY-03 | committed journal 残存 | Prepared 再構築、重複作成なし |
| I-APPLY-04 | journal 保存失敗 | OBS 変更前に中止 |
| I-APPLY-05 | disk full | 設定/journal を部分保存しない |

### 7.2 scene、live

| ID | シナリオ | 期待結果 |
|---|---|---|
| I-SCENE-01 | base に comment/image がある既存 v2 | 同意後に1回だけ移設 |
| I-SCENE-02 | user scene / source / audio fixture | checksum と設定が不変 |
| I-SCENE-03 | 再起動後の wrapper/item | UUID で再構築、複製なし |
| I-SCENE-04 | scene 名の user rename | UUID で追跡 |
| I-SCENE-05 | base scene 名変更 | UUID で追跡、旧名を推測しない |
| I-SCENE-06 | 画像移設中に設定保存失敗 | OBS と全 sceneName/sourceUuid を旧状態へ戻し Failed |
| I-SCENE-07 | 配信停止後の v2 構成復帰 | 元 scene item、index、transform、enabled、sceneName/sourceUuid が一致 |
| I-SCENE-08 | v3 で新規作成した画像を disable | base scene へ移し、sceneName/sourceUuid と item を一致させる |
| I-LIVE-01 | Start→Stop | scene restore journal と一致 |
| I-LIVE-02 | 配信中 scene change | no auto switch、stop 後の restore 0 |
| I-LIVE-03 | socket close→reconnect | stream status と current scene を再同期 |
| I-LIVE-04 | OBS exit→restart | old epoch 破棄、自動再配信 0 |
| I-LIVE-05 | disableRequested 中の OBS 再起動 | 自動配信 0、再接続後に復帰状態を再照合 |

### 7.3 v2 回帰

| ID | シナリオ | 期待結果 |
|---|---|---|
| REG-V2-01 | v2 配信 prepare/start/stop | 既存期待と同一 |
| REG-V2-02 | v2 正常終了で所有 OBS だけ終了 | user OBS は残る |
| REG-V2-03 | video disabled で v2 comment/image | 接続、表示、差し替えが動作 |
| REG-V2-04 | Studio enabled=false | OBS と配信を止めない |
| REG-V2-05 | OBS 28 / 30 | v2 既存 Must 維持 |
| REG-V2-06 | ユーザー起動 OBS | 無断非表示・終了なし |
| REG-V2-07 | 更新 dialog 疑い | 自動操作なし、OBS 表示 |
| REG-V2-08 | 画像 20 回差し替え | 配信再開始なし |

## 8. Fake WebSocket / protocol

既存 fake obs-websocket を拡張し、次を応答順まで制御する。

- Hello / Identify / Identified
- `GetVersion.availableRequests`
- `GetInputKindList`
- `GetInputDefaultSettings`
- `CreateInput` の UUID 応答
- `GetInputList` の UUID / kind / name
- `GetInputPropertiesListPropertyItems`
- `CreateScene` / `CreateSceneItem` / `SetSceneItemIndex`
- `GetGroupSceneItemList` / `GetSceneItemSource`
- `GetInputSettings` / `SetInputSettings`
- `GetCurrentProgramScene` / `SetCurrentProgramScene`
- `StartStream` / `StopStream` / `GetStreamStatus`
- `GetInputMute` / `SetInputMute`
- `GetSourceScreenshot`
- `CurrentProgramSceneChanged` / `StreamStateChanged` / `ExitStarted`

Contract で注入する異常:

- 応答 timeout
- 応答なし socket close
- 型不一致
- 空 UUID
- 同じ UUID の重複
- request 成功、readback 不一致
- event の順序入れ替わり
- old connection epoch event
- raw target label sentinel
- staged input 作成後に target 未選択で socket close
- 画像移設後の config rename 失敗
- preview revision と selection revision の不一致

## 9. OS System テスト

### 9.1 macOS

| ID | 内容 | 期待結果 |
|---|---|---|
| SYS-V3-01 | OBS 31 / 33、camera-only | camera + mic で準備、配信 |
| SYS-V3-02 | camera 権限拒否 | NeedsAttention、OBS 表示、成功表示なし |
| SYS-V3-03 | display capture | 画面配信、cursor / hide OBS 設定確認 |
| SYS-V3-04 | window capture | window 選択、対象消失で NeedsAttention |
| SYS-V3-05 | screen recording 権限拒否 | 成功表示なし、復旧案内 |
| SYS-V3-06 | display + camera overlay | 4 隅 preset、重なり順 |
| SYS-V3-07 | camera / window 切断 | 自動切替なし |
| SYS-V3-08 | microphone 権限、mute | 音声入力、mute/unmute |
| SYS-V3-09 | camera embedded audio | 二重音声なし |
| SYS-V3-10 | 目的 segmented control | camera / display / window が選べる |
| SYS-V3-11 | source 名変更 | UUID 追跡 |
| SYS-V3-12 | scene switch, stream, stop | start 前 wrapper、停止後元 scene |
| SYS-V3-13 | OBS 上で scene 変更 | NicoFlow が戻さない |
| SYS-V3-14 | OBS 再起動 | 配信停止表示、OBS 表示で復旧 |
| SYS-V3-15 | NicoFlow 終了 | 所有 OBS だけ終了 |
| SYS-V3-16 | OBS 28 / 30 | 動画だけ unsupported、v2 維持 |
| SYS-V3-17 | system / app audio 未管理 | 既存 OBS audio を変更しない |
| SYS-V3-18 | 初回同意前 | camera / screen / mic request 0 |
| SYS-V3-19 | OBS dialog | 自動クリックなし |
| SYS-V3-20 | 長い日本語名、DPI 100/125/150/200 | 重なり・切れ・操作不能なし |
| SYS-V3-21 | 8 GB / 720p30 | 30分配信で許容可能 |
| SYS-V3-22 | hardware H.264 | 標準受け入れで利用 |
| SYS-V3-23 | prepare / preview 時間 | prepare 8 秒、preview 3 秒目標 |
| SYS-V3-24 | 現在 scene を base の既定候補として表示 | 利用者が確認または変更してから準備できる |
| SYS-V3-25 | 配信中の video disable→停止 | 配信を止めず、停止後に v2 構成へ復帰 |
| SYS-V3-26 | wrapper 配信中に画像を 20 回差し替え | scene 再開始なし、wrapper/source/transform 不変 |
| SYS-V3-27 | nested scene / group 内に対象 source | 自動変更せず BASE_SCENE_NESTED_CONFLICT |

### 9.2 Windows 11

Windows は SYS-V3-01〜23 の共通確認に加え、次を実施する。

| ID | 内容 | 期待結果 |
|---|---|---|
| SYS-WIN-01 | OBS 31 / 33、dshow camera | camera + mic 配信 |
| SYS-WIN-02 | monitor capture | 画面配信、HDR / SDR の表示を記録 |
| SYS-WIN-03 | window capture | window 配信、保護対象の失敗を表示 |
| SYS-WIN-04 | game capture 成功 | game 配信、overlay 順序維持 |
| SYS-WIN-05 | game capture 失敗 | 自動 fallback せず代替案内 |
| SYS-WIN-06 | 8 GB / camera + display + mic | 起動、メモリ、drop を記録 |
| SYS-WIN-07 | OS camera privacy 拒否 | 成功表示なし |
| SYS-WIN-08 | OS microphone privacy 拒否 | 成功表示なし |
| SYS-WIN-09 | WASAPI duplicate | 開始不可、既存 audio 不変 |
| SYS-WIN-10 | owned OBSの親子 PID | NicoFlow 終了で所有 OBS だけ終了 |

### 9.3 互換性マトリクス

| ID | OS | OBS | v3 必須 |
|---|---|---|---|
| SYS-MATRIX-01 | macOS 12.5+ または Windows 11 | 31 / 33 | Yes |
| SYS-MATRIX-02 | macOS 12〜12.4 または Windows 10 1809+ | 28 / 30 / 31 / 33 | v2 only |

動画非対応環境では、v3 UI を unsupported とし、v2 Must を維持する。

## 10. UI / accessibility

| ID | シナリオ | 期待結果 |
|---|---|---|
| UI-V3-01 | 既存 Studio 画面 | 動画項目が同じ操作導線へ統合 |
| UI-V3-02 | 標準操作 | scene/source/kind/WebSocket 用語なし |
| UI-V3-03 | 目的選択 | camera / display / window / game を選択 |
| UI-V3-04 | 詳細設定の折りたたみ | 標準経路で映像、mic、preview、prepare |
| UI-V3-05 | video disabled / unsupported | 主要導線に動画項目を出さない |
| UI-V3-06 | Busy / Live / NeedsAttention | stop と OBS 表示が残る |
| UI-V3-07 | 長い日本語名、最小幅、DPI | UI 要素が重ならない |
| UI-V3-08 | 状態遷移 | 取得中、準備中、準備済み、失敗、要確認を表示 |
| UI-V3-09 | camera overlay | 追加、削除、4 隅 preset |
| UI-V3-10 | preview 未取得 / 取得済み | 準備前に確認を促す |
| UI-V3-11 | Live 中 | 映像変更 disabled、mute と stop 有効 |
| UI-V3-12 | mac system audio / Windows app audio | v3 対象外を OBS 表示導線で案内 |
| UI-V3-13 | 未準備 start | 理由を表示し start を送らない |
| UI-V3-14 | consent 前 / target 選択前 | camera / screen / mic 取得を開始しない |
| UI-V3-15 | TOS 同意 | 同意版、取得対象、プライバシーを表示 |
| UI-V3-16 | keyboard only | purpose、dropdown、preview、prepare、mute、stop |
| UI-V3-17 | screen reader name | 状態と操作名が読み上げられる |
| UI-V3-18 | reducer 逆順 event | preview 以外の video state を巻き戻さない |
| UI-V3-19 | base scene 初回候補 | 現在 scene を既定表示し、未確認のまま開始できない |
| UI-V3-20 | 古い preview / NeedsPreview | 開始ボタンが無効で、preview 更新を案内 |
| UI-V3-21 | Live 中の disable request | Disabling と表示し、stop と OBS 表示を残す |
| UI-V3-22 | Live 中の画像操作 | slot 作成/binding/fit を無効、既存画像差し替えは有効 |

## 11. 障害注入

| ID | 障害 | 期待結果 |
|---|---|---|
| F-V3-01 | WebSocket 切断 | Reconnecting、stop 0、OBS 表示 |
| F-V3-02 | WebSocket 認証要求 | NeedsAttention、password 読み取り 0 |
| F-V3-03 | OBS 終了 / 再起動 | 状態再構築、自動再配信 0 |
| F-V3-04 | input UUID 消失 | 自動再作成・名前流用なし |
| F-V3-05 | scene item 削除 | Uncertain / NeedsAttention、stop 可 |
| F-V3-06 | camera 切断 | 対象だけ Failed、他 UI 維持 |
| F-V3-07 | display / window 消失 | fallback なし、OBS 表示 |
| F-V3-08 | game capture 失敗 | 成功表示なし、代替案内 |
| F-V3-09 | permission 拒否 | NeedsAttention、dialog 自動操作なし |
| F-V3-10 | settings write 失敗 | 旧設定復帰、Failed |
| F-V3-11 | readback 不一致 | 旧設定復帰、Prepared にしない |
| F-V3-12 | rollback 失敗 | Uncertain、start 不可 |
| F-V3-13 | config / journal write 失敗 | OBS 変更前中止、成功表示なし |
| F-V3-14 | disk full | 部分ファイルを残さない |
| F-V3-15 | base 移設中のプロセス終了 | 新規 Managed だけ reconcile |
| F-V3-16 | 配信中の利用者 scene 変更 | 自動戻しなし |
| F-V3-17 | 元 scene 消失 | stop 成功、restore 失敗を別表示 |
| F-V3-18 | Studio disabled | WebSocket close、配信維持 |
| F-V3-19 | video disabled | 配信と現在映像を維持 |
| F-V3-20 | prepare 中の preview capture 失敗 | NeedsPreview、開始不可、成功表示なし |
| F-V3-21 | 画像移設後の config save 失敗 | OBS item と sceneName を旧値へ復元 |
| F-V3-22 | 停止後の v2 構成復帰失敗 | Uncertain/NeedsAttention、enabled=false を保存しない |

## 12. 性能

| ID | 条件 | 合格基準 |
|---|---|---|
| P-V3-01 | preview 連打 | backend が 2 秒未満の再取得を行わない |
| P-V3-02 | 10 分通常操作 | volume meter request / event 0 |
| P-V3-03 | Windows 11 8 GB、720p30、camera+display+mic | 30分で継続 drop 増加なし |
| P-V3-04 | 1080p30 hardware H.264 | 標準受け入れ対象 |
| P-V3-05 | OBS 応答済み prepare | 8 秒以内を目標 |
| P-V3-06 | preview 1枚 | 3 秒以内を目標 |
| P-V3-07 | scene item verify | 制御 RPC を過度に連続送信しない |

性能 Fail は平均値だけで隠さず、p50 / p95 / max、drop、メモリを記録する。

## 13. セキュリティ

| ID | 内容 | 期待結果 |
|---|---|---|
| SEC-V3-01 | window / app / device 名 sentinel | 通常ログ、診断、commit、snapshot に漏れない |
| SEC-V3-02 | `libobs` / embed / encoder | dependency と設計に存在しない |
| SEC-V3-03 | stream key / WS password / token sentinel | 取得、保存、表示、ログなし |
| SEC-V3-04 | path / screenshot sentinel | config、journal、log、history に保存しない |
| SEC-V3-05 | error envelope | raw OBS response と対象名を含まない |
| SEC-V3-06 | target settings IPC | 任意 JSON を OBS へ転送できない |
| SEC-V3-07 | catalog ID 改ざん / 失効 | 範囲外 target を設定できない |
| SEC-V3-08 | preview 応答 | UI メモリだけで、履歴・診断に残らない |

sentinel:

```text
stream-key-sentinel
ws-password-sentinel
overlay-token-sentinel
window-title-sentinel
app-name-sentinel
device-name-sentinel
full-path-sentinel
screenshot-sentinel
```

検査対象:

- config v3
- video journal
- `studio://state`
- error envelope
- tracing log
- diagnostics
- preview cache
- docs / commit

## 14. 文書、署名、配布

| ID | 内容 | 期待結果 |
|---|---|---|
| DOC-V3-01 | OBS.md / LIVE_SETUP / TROUBLESHOOTING | 目的別手順、対象外音声、OBS 表示を記載 |
| DOC-V3-02 | TOS / privacy | camera / screen / mic 取得の明示同意 |
| DOC-V3-03 | rollback | `video.enabled=false` と `studio.enabled=false` を区別 |
| PKG-V3-01 | macOS app / dmg | build、起動、署名状態を記録 |
| PKG-V3-02 | Windows installer | build、SmartScreen、起動を記録 |
| PKG-V3-03 | updater / rollback | v2 へ戻す経路を確認 |

署名・公証・配布の詳細は既存 [署名文書](SIGNING.md) と
[更新文書](UPDATER.md) に従う。資格情報がない場合は Blocked とする。

## 15. 限定公開配信受け入れ

実施前に、目的、公開範囲、時間、視聴者、画像差し替え、mute、OBS 再起動の
可能性を説明して承認を得る。

### 15.1 カメラ経路

- [ ] 30 分以上配信する。
- [ ] 視聴者側で camera と microphone を確認する。
- [ ] mute / unmute を複数回確認する。
- [ ] 画像差し替えを 20 回以上行う。
- [ ] 配信中のコメント表示を確認する。
- [ ] stream 再開始なしで画像が変わる。
- [ ] 配信停止、映像切れ、恒常的な A/V ずれがない。
- [ ] 継続的な drop 増加がない。
- [ ] 停止後に元 scene へ戻る。

### 15.2 画面 / ゲーム経路

- [x] 30 分以上配信する。
- [x] primary 画面と optional camera overlay を確認する。
- [ ] 視聴者側で映像、mic、既存 game / desktop audio を確認する。
- [ ] 音声二重化がない。
- [x] 画像差し替えを 20 回以上行う。
- [ ] 管理対象外 audio / scene が不変である。
- [x] 停止後に元 scene へ戻る。

### 15.3 配信中エラー

- [ ] 利用者 scene 変更時に NicoFlow が戻さない。
- [ ] OBS 表示が常に使える。
- [ ] 接続断で配信を止めない。
- [ ] OBS 再起動時に自動再配信しない。
- [ ] 状態が Failed / Uncertain / NeedsAttention に正直に変わる。

### 15.4 記録

- 配信日時、公開範囲、時間
- macOS / Windows、OS、OBS、NicoFlow version
- 入力機器、対象ウィンドウは秘密情報を除いた識別子で記録
- bitrate、fps、drop、メモリ
- 画像差し替え回数、mute 回数
- 視聴者側確認者と結果
- 発生した事象、時刻、復旧
- screenshot を残す場合はユーザー承認と秘密情報マスキング

## 16. 既存品質チェック

次は各 Phase と最終判定で実行する。

```sh
cd src-tauri
cargo fmt --all --check
cargo check --all-targets
cargo test
cargo clippy --all-targets -- -D warnings
cd ..
node --test overlay/*.test.js scripts/*.test.mjs web/*.test.mjs
node scripts/verify-docs.mjs
node scripts/verify-docs.mjs "$HOME/Library/Application Support/NicoFlow"
git diff --check
```

追加:

- Markdown relative link check
- requirement ID duplicate check
- all requirement ID traceability check
- secret sentinel scan
- `git diff --stat` と未追跡ファイル確認
- ユーザーの明示依頼がない場合、commit / push がないこと

## 17. 2026-12-12 Phase 0 実機結果

### 17.1 環境

| 項目 | 実測値 |
|---|---|
| OS | macOS 27.0.1 arm64 |
| OBS | 33.0.3 |
| obs-websocket | 5.7.6 |
| RPC | 1 |
| Canvas | 1728 x 1117 |
| 配信状態 | 全試験の前後とも停止 |
| 録画・画像保存 | なし |
| 使用scene | `NicoFlow Phase0 Video` 接頭辞の専用sceneのみ |
| 実行資材 | `src-tauri/examples/obs_video_phase0_spike.rs` |

### 17.2 Pass / Partial

| ID | 結果 | 確認内容 |
|---|---|---|
| P0-CAP-01 | Pass | `GetVersion.availableRequests` に必要28 requestがあり、JPEGをサポートした |
| P0-UUID-01 | Pass | scene / input UUIDを取得でき、名前変更後もUUIDで解決できた |
| P0-SCENE-01 | Pass | base sceneのnested配置、contain中央配置、`boundsType=none`の読み戻し |
| P0-PREVIEW-01 | Pass | wrapperをprogram sceneにした1.5秒後の640x360 JPEG取得、白fixtureの平均輝度255 |
| P0-SCENE-02 | Pass | program scene切替後に元sceneへ復帰し、読み戻したprogram scene UUIDが一致 |
| P0-CLEANUP-01 | Pass | 作成したscene / inputをUUID一覧で照合し、最大1秒の再読みで完全削除を確認 |
| P0-CAM-01 | Partial | `macos-avcapture` のkind、既定設定、`device`候補2件、rename、mute読み戻し |
| P0-SCREEN-01 | Partial | `screen_capture` のkind、既定設定、`hide_obs=true`、mute読み戻し |
| P0-MIC-01 | Partial | `coreaudio_input_capture` のkind、`device_id`候補2件、mute読み戻し |

### 17.3 Fail / Blocked / Not Run

| ID | 判定 | 理由と再開条件 |
|---|---|---|
| P0-CAM-02 | Blocked | 候補2件とも設定読み戻し後のJPEG平均輝度が0。OS権限と実デバイス供給をOBS UIで確認し、非黒frameを再試験する |
| P0-SCREEN-02 | Fail | screen target property列挙でobs-websocketが2回クラッシュした。診断レポートは`OBS-2026-12-12-105409.ips`と`OBS-2026-12-12-105758.ips`。同じproperty APIを再実行しない |
| P0-SCREEN-03 | Blocked | 既定targetのscreenもJPEG平均輝度0。安全なOS側target識別子adapterまたは利用者確認経路を設計する |
| P0-UUID-02 | Not Run | inputを作成した状態のOBS再起動後UUID安定性。`run core`後の`--after-restart`だけではinput UUIDを検証できない |
| P0-GROUP-01 | Not Run | OBSにgroupがなく`GetGroupSceneItemList`の実応答を確認できなかった |
| P0-CYCLE-01 | Not Run | wrapperからbaseへの読み取りは確認したが、循環参照を実際に作成した拒否試験は未実施 |
| P0-AUDIO-01 | Not Run | microphoneの実音声、A/V同期、権限拒否時の応答は未実施 |
| P0-WIN-01 | Blocked | Windows 11、OBS 31 / 33、Windows固有capture kindの実機試験は未実施 |
| P0-LIVE-01 | Blocked | 限定公開配信、30分継続、8 GB負荷、OBS 28 / 30のv2回帰は未実施 |

### 17.4 Phase 0 判定

Phase 0 は **Partial Pass / Incomplete** であり、Go 条件を満たしていない。
scene構成と合成プレビューの基盤は成立したが、macOSでカメラと画面の実映像経路が
成立せず、Windows / OBS 31も未検証である。したがって Phase 1 の動画実装へは進まない。

再開条件:

1. macOS cameraのOS権限と実デバイスを利用者が確認し、非黒frameを取得できる。
2. screen targetをOBSの危険なproperty APIなしで選択できる見込みを立てるか、
   利用者がOBS UIで対象を確定する代替経路を設計する。
3. input UUIDの再起動後安定性、実音声、cycle拒否を追加試験する。
4. Windows 11のMust経路と、OBS 31 / 33の差分を実測する。
5. Phase 0のGo判定を更新するまで、Phase 1以降を完了扱いにしない。

上記は Phase 0時点の履歴である。その後の実装・受け入れ状況は 17.5 に記録する。

### 17.5 2026-12-12 第3版実装・macOS受け入れ

環境は macOS 27.0.1 arm64、OBS 33.0.3、obs-websocket 5.7.6。隔離設定を
`NICOFLOW_CONFIG_PATH` と `NICOFLOW_STUDIO_DATA_ROOT` で指定し、ユーザー起動OBS
`PID 7622` を対象にテスト用sceneだけで確認した。

| ID | 判定 | 確認内容 |
|---|---|---|
| V3-AUTO-RUST-01 | Pass | `cargo fmt --all --check`、`cargo check --all-targets`、`cargo test` 247件、`cargo clippy --all-targets -- -D warnings` |
| V3-AUTO-NODE-01 | Pass | overlay / scripts / web の Node テスト 86件 |
| V3-AUTO-DOCS-01 | Pass | Markdown 31件の相対リンクと secret sentinel、`git diff --check` |
| V3-BUILD-MAC-01 | Pass | `cargo tauri build --debug --bundles app` でmacOS appを生成 |
| V3-UI-VIDEO-01 | Pass | 映像、カメラ、マイクの選択変更で関連ボタンが再評価される契約テスト。マイク追加の実機操作 |
| V3-UI-VIDEO-PREVIEW-PAINT-01 | Pass | 更新ボタンとpreview画像のID重複を解消し、受け入れ設定の再prepare後に実JPEGが専用`img`へ表示されることを目視確認。全HTML IDの一意性、取得先、配信中も最後の確認済みpreviewが有効なことを固定する回帰テストがPass |
| V3-UI-SCENE-SELECTION-01 | Pass | 土台シーンを`NicoFlow Setup - 37D174`から`NicoFlow Setup - 08BCE1`へ変更し、2.6秒後の定期再描画でも選択が保持されることを確認。「構成を反映」後、設定のbase scene UUIDと表示が`08BCE1`へ更新された。修正前は再描画が保存済みシーンへ戻し、Applyが旧シーンを再利用していた |
| V3-UI-STALE-SCENE-01 | Pass | `2026-12-12T20:32+0900`頃、修正版で土台シーン候補の更新から5分以上経過後に古い選択IDで「構成を反映」を実行した。汎用エラーではなく「シーン一覧を更新しました。土台にするシーンを選び直してください」が表示され、候補が自動更新されて再選択状態へ戻ることを目視確認した。配信は`待機中`、`00:00:00`のまま |
| V3-UI-IDLE-IMAGE-ADD-01 | Pass | 配信停止中かつ映像prepare済みの状態で画像slotを追加。`IMAGE_COMPOSITION_LOCKED`にならず追加でき、直後に旧previewが失効して「プレビュー更新待ち」へ遷移。再prepare後に非黒の実デスクトップpreviewが復帰した |
| V3-UI-KEYBOARD-01 | Pass | Tabだけで管理マイクのミュートへフォーカスし、Spaceで`false → true → false`を操作。OBS読み戻しも一致 |
| V3-UI-NARROW-01 | Pass | 約840px幅で長い日本語ラベル、主要dropdown、button、preview枠の重なり・見切れがないことをスクリーンショットで確認 |
| V3-UI-WIDTH-720-01 | Pass（CSS幅） | WebView相当の静的UIをCSS viewport 720×900pxで表示し、`innerWidth=720`、`max-width:760px`適用、文書幅705pxで横スクロールなしを確認。非表示要素と`sr-only`を除いた可視操作要素の重なり0件、可視ボタン23件の文字見切れ0件。Studioと全映像設定を展開して確認した。CSS幅だけの確認でありDPI倍率の代替ではない |
| V3-UI-DPI-01 | Blocked | 最小幅720pxちょうどとDPI 100 / 125 / 150 / 200%の全組合せは、OS表示設定を変更せず未実施 |
| V3-MAC-WINDOW-VISUAL-01 | Pass | OBS UIで「画面キャプチャ」を「ウィンドウキャプチャ」へ切り替え、NicoFlow窓の実映像を目視 |
| V3-MAC-WINDOW-SOURCE-01 | Pass | OBS UIで確定した対象をmanaged sourceとして採用し、設定にUUID、kind、role、ownershipを保存 |
| V3-MAC-WINDOW-PREPARE-FIX-01 | Pass | macOS window/displayを一律unsafeにしていた原因を修正。候補列挙0件の回帰テストとprepare成功テストがPass |
| V3-MAC-WINDOW-PREPARE-RUNTIME-01 | Pass | 修正版NicoFlowから画面ではなくウィンドウ目的でprepareし、wrapper preview 25,050 bytes、平均輝度167.794、非黒率0.986940。primary preview 27,085 bytes、平均輝度163.074、非黒率0.999613 |
| V3-SCENE-STALE-CLEANUP-01 | Pass | wrapper直下を7件からbase、current primary、commentの3件へ整理。旧display/camera sourceは別sceneに残り、他scene itemは不変。回帰テストもPass |
| V3-NICOFLOW-RESTART-01 | Pass | NicoFlowだけを終了・再起動。OBS PID 7622は継続し、wrapper UUID `795515da-af5e-4ad2-89cc-0d73ad1634bf`、primary UUID `f9456c5c-4368-44e9-891e-ddb0c4a34d5c`、wrapper 3件を重複なく再照合。再prepareのpreviewも非黒 |
| V3-RUNTIME-STUDIO-DISABLE-01 | Pass | Studioだけをオフにしてもユーザー起動OBSは残り、配信時間00:00:00のまま。再度オンで接続復帰 |
| V3-RUNTIME-VIDEO-DISABLE-01 | Pass | 配信停止中に動画だけをオフするとOBS接続を維持し、v2の配信開始導線へ復帰。再度オンでv3選択を維持 |
| V3-MAC-CAMERA-01 | Pass | 既存の管理カメラsourceをOBSの検証sceneへ一時追加すると実映像が非黒で描画された。その後NicoFlowでカメラ目的の候補取得、管理source採用、prepareを実行し、専用previewに非黒の実映像が表示された。以前の黒frameはOS権限やデバイス供給ではなく、候補取得・検証経路の問題だった |
| V3-LIVE-PREVIEW-VISIBLE-01 | Pass | `2026-12-12T20:10:35+0900`頃にカメラ経路の限定公開配信を開始し、NicoFlowが`配信中`へ遷移した後も、映像プレビューに最後に確認したカメラ実映像が残り、無地の黒枠へ戻らないことを目視確認した。更新ボタンと画像要素のID分離後、配信中の実フレームで再確認した |
| V3-LIVE-PREVIEW-BLACK-REJECT-01 | Pass | 管理対象の映像を一時的に非表示にして全面黒のJPEGを注入すると、`VIDEO_PREVIEW_BLACK`、`OBS の確認が必要`へ遷移し、配信開始を無効化した。映像を戻してプレビュー更新すると非黒frameと開始可能状態が復旧した。修正版実機で再prepare、非黒プレビュー、限定公開配信中のプレビュー保持、停止、`00:00:00`、元scene復帰を確認 |
| V3-VIDEO-FAILURE-STATE-01 | Pass（automated） | fake transportで管理対象source消失、source kind不一致、`CAPTURE_PERMISSION_REQUIRED`を注入し、いずれも`NeedsAttention`、開始不可、非秘密の復旧メッセージになることを確認。UI契約テストで失敗状態でも`OBS を表示`が有効かつ配信開始不可となることを確認。実OS権限ダイアログの拒否操作は未実施 |
| V3-DISPLAY-WINDOW-FAILURE-AUTOMATED-01 | Pass（automated） | display / windowの両目的でprimary source消失と`CAPTURE_PERMISSION_REQUIRED`をfake transportへ注入。いずれも`NeedsAttention`、composition未作成、preview未確認、program scene不変、`VIDEO_NOT_PREPARED`で開始不可となることを確認 |
| V3-PREPARE-PREFLIGHT-AUTOMATED-01 | Pass（automated） | prepare後のprimary source消失とwrapper item消失をfake transportへ注入。開始直前`verify_prepared`失敗時に`NeedsAttention`、`Failed` operation、preview失効、safe message、program scene不変、開始不可となることを確認。修正前はsnapshotが`Prepared`のまま残り得た |
| V3-GROUP-NESTED-AUTOMATED-01 | Pass（automated） | fake transportで2段階のOBS groupを作成。group内の画像を検出して`BASE_SCENE_NESTED_CONFLICT / NeedsAttention`、wrapper未作成、base/group不変、開始不可を確認。さらにnested groupからwrapper sceneを参照する構成を`BASE_SCENE_CYCLE / Failed`として拒否し、wrapper/base不変、開始不可を確認。実OBSのgroup応答は未確認のためP0-GROUP-01 / P0-CYCLE-01のNot Runは維持 |
| V3-SCENE-CHANGE-AUTOMATED-01 | Pass（automated） | start preflight後に利用者がbase sceneへ変更したイベントを注入し、NicoFlowがsceneを書き戻さず`NeedsAttention`と「自動では戻しません」を表示することを確認。停止後cleanupでも利用者sceneを維持した。実配信中の手動変更試験は未実施 |
| V3-STAGE-CLEANUP-AUTOMATED-01 | Pass（automated） | 未採用staged inputを5分失効相当にし、次回stagingで旧UUIDが削除されることを確認。selection journal reconcileでも未採用入力だけが削除され、設定へ採用済みのUUIDはjournalのadopted記録に依存せず保持されることを確認した。削除API失敗時はUUIDをjournalへ残し、次回reconcileで再試行して削除できることも確認。実プロセス終了後のOBS残存入力試験は未実施 |
| V3-PREVIEW-ROLLBACK-AUTOMATED-01 | Pass（automated） | preview capture失敗を注入し、`VIDEO_PREVIEW_FAILED / NeedsPreview`、作成wrapperのrollback、config wrapper未保存、開始不可を確認。失敗解除後の再prepareも成功した。rollback APIも失敗させると`PREPARE_ROLLBACK_FAILED / Uncertain`となり、apply/composition journalを保持して開始不可になることを確認。古いpreview revisionでは現在sceneを切り替えず`PREVIEW_REQUIRED`で開始を拒否した |
| V3-TARGET-SETTINGS-AUTOMATED-01 | Pass（automated） | target選択時の設定書き込みAPI失敗では管理sourceを採用せず、設定を確定しないことを確認。書き込み成功後の読み戻し不一致では旧設定へ戻し、`SOURCE_SETTINGS_UNVERIFIED`で採用を拒否することを確認。target raw値やdevice名はsnapshotへ出さない |
| V3-MAC-DISPLAY-01 | Pass | OBS UIで物理ディスプレイを選択して実映像を確認し、NicoFlowの「OBS 設定を確認」、prepare、専用previewでも非黒frameを確認した。危険な`screen_capture` property列挙は再実行していない |
| V3-MAC-AUDIO-SIGNAL-01 | Pass | macOSのOBSマイク権限は有効。管理マイクへ発話し、`InputVolumeMeters`でピーク `-36.04 dB` を取得。同時に同じdeviceを使用する既存global audioも同一ピークを示した |
| V3-MAC-AUDIO-01 | Pass | 管理マイクの実入力ピーク `-11.16 dB` を確認。配信を止めずmute/unmuteを2回行い、`true`/`false`の読み戻しが各回一致。解除後も配信継続 |
| V3-MAC-AUDIO-DUP-FIX-01 | Pass | 同一targetの未ミュート入力がscene未所属ならglobal audioとして拒否し、別の非アクティブsceneにあるだけなら許可する回帰テストがPass。重複入力をmuteし、`muted=true`、管理マイクは`muted=false`をOBS音声ミキサーとAPIで確認 |
| V3-MAC-AV-SYNC-01 | Blocked | OBSのframe時刻と管理マイクの実レベルは確認したが、A/V同期と視聴者側実音声は未証明。`2026-12-12T21:58+0900`頃から約4分22秒の限定公開で独立視聴者録画を試したが、QuickTime全画面が別Spaceになり白フラッシュ試験映像を掴めなかった。同日夜間は実音声出力試験を行わない方針となったため、二重音声・映像と1 kHzビープの到達差は未測定 |
| V3-OBS-RESTART-01 | Pass | 配信停止を確認後、所有OBS PID `49883`を`2026-12-12T18:19:52+0900`に正常終了。「OBSを表示」で再起動し、PID `52246`への接続復旧後にwrapperとprimary UUIDが安定し、wrapper 3件、base/primaryのBOUNDS_NONE・中央Contain、非黒previewを再確認。配信は`outputActive=false`のまま |
| V3-OBS-RESTART-WINDOW-01 | Pass | 受入設定でNicoFlowを再起動すると所有OBS PID `67880`が起動した。再起動直後のwindow screenshot `702`を再現し、OBS UIで対象を選び直した後、wrapper/primary preview平均輝度`168.756`/`163.990`、非黒率`0.986985`/`0.999818`、contain中央を再確認 |
| V3-RUNTIME-ROLLBACK-01 | Pass | `video.enabled=false`、`studio.enabled=false`を実機操作。配信は`outputActive=false`のまま、OBS PID 7622は継続し、NicoFlow終了後もOBSが残ることを確認 |
| V3-LIVE-30MIN-01 | Pass | `2026-12-12T19:16:23+0900`頃に限定公開を開始し、`19:46前後`にNicoFlowの`配信終了`で停止。有効サンプル61件、配信継続30分24秒、error 0、再接続0、`wrapperActive`欠落0、最大輻輳`0.0476`、累積skip`461 / 54,955`。skipは5回の段階増加後、長区間で横ばい |
| V3-LIVE-STOP-01 | Pass | 停止後`outputActive=false`、元program sceneへ復帰、停止後monitorで`wrapperActive=false`。NicoFlowは`00:00:00`、`待機中`、`元のシーンへ戻しました`を表示 |
| V3-LIVE-PREVIEW-SCREEN-01 | Pass | `2026-12-12 20:24 JST`頃、画面経路の限定公開配信を開始し、NicoFlowが`配信中`へ遷移した後も、映像プレビューに最後に確認した非黒のデスクトップ実映像が静止フレームとして残ることを目視確認した。その後`配信終了`で停止し、`待機中`、`00:00:00`、元scene復帰を確認した |
| V3-LIVE-IMAGE-20-01 | Pass | `2026-12-12T20:51+0900`頃の最終候補で、異なる20枚を配信停止・再開始なしで順に適用。各適用後も`配信中`、`準備済み / プレビュー確認済み`、drop 0を維持し、画像適用直後にpreview枠が黒くならなかった。Rustの`twenty_live_swaps_never_restart_or_stop_the_stream`もPass |
| V3-LIVE-IMAGE-PREVIEW-RETAIN-01 | Pass | 画像設定保存時の`sync_config()`が映像選択の変更有無を区別せず、`Prepared`を`Ready`へ戻していた。修正後は配信中に画像を適用しても`準備済み / プレビュー確認済み`が維持され、最後の非黒previewが表示されたままであることを20回の差し替え中に確認 |
| V3-LIVE-30MIN-POST-FIX-01 | Pass | `2026-12-12T20:52:03+0900`開始、`21:23:02+0900`停止の最終候補で画面経路を30分59秒継続。有効サンプル58件、error 0、再接続0、最大輻輳0、skip 12 / 55,847。画像20回適用後も`配信中`、`準備済み / プレビュー確認済み`、非黒previewを維持し、最終サンプルは`streamActive=false` |
| V3-LIVE-VIEWER-01 | Pass | Chromeの未認証Incognitoから限定公開URLを開き、限定公開表示、非黒の実映像、進行するライブ時計、コメント、音量UI（100%・ミュート解除）、視聴者数を確認。配信を再開始せず緑から赤へ画像を差し替えると、独立視聴者側も約1秒で追従した。実音声波形と録画によるA/V同期は未確認のため`V3-MAC-AV-SYNC-01`のBlockedを維持する |
| V3-OBS-RESTART-FINAL-01 | Pass | 配信停止と`streamActive=false`を確認後、所有OBS PID `81874`を終了し、「OBS を表示」でPID `87191`として再起動。約5秒でWebSocket再接続し、base/wrapper/primary/microphone UUIDは再起動前後で一致。再prepare後にwrapper item照合が成功し、非黒previewを確認。配信は自動再開していない |
| V3-NICOFLOW-OWNED-EXIT-01 | Pass | `Cmd+Q`でNicoFlow PID `67595`を通常終了し、所有OBS PID `67616`も連動終了。SIGTERMでTauri exit eventを経由しない補助操作は別扱いとし、製品の通常終了判定に使わない |
| V3-NICOFLOW-EXIT-RESTART-FINAL-01 | Pass | 配信停止中に`Cmd+Q`でNicoFlow PID `81851`を通常終了し、所有OBS PID `87191`だけが連動終了。同じ隔離設定で最終候補を再起動するとNicoFlow PID `87622`、所有OBS PID `87634`で接続復旧し、UUID一致、待機中`00:00:00`、再prepare後の非黒previewを確認。配信は自動再開していない |
| V3-MAC-2026-12-13-OWNED-OBS-01 | Pass | 修正後releaseでNicoFlow PID `3231`から所有OBSを起動し、管理setup sceneと接続、非表示、`OBS を表示`を確認。修正前候補のNicoFlow PID `1598` / OBS PID `1611`も通常`Cmd+Q`で連動終了した |
| V3-MAC-LATEST-RELEASE-01 | Pass | 最終DMGの内包appサイズ・SHA-256とrelease binaryの一致を確認して実配信に使用。NicoFlow PID `30254` / OBS PID `30264`を`Quit NicoFlow`で終了し、プロセス残存0、元scene復帰、DMGデタッチを確認 |
| V3-MAC-STAGED-KIND-01 | Pass（automated + runtime journal） | 画面/ウィンドウからカメラへのpurpose変更時、期限内の未採用`screen_capture` staged inputをkind確認なしで再利用していた。staged kind一致を必須化し、不一致時に旧sourceを削除する回帰testを追加。追加監査で設定参照が消えた採用済みsourceも残り得たため、cleanupを設定参照判定へ統一し、削除とjournal再調整の回帰test 2件も追加。journalはprimary `macos-avcapture`、microphone `coreaudio_input_capture`となり、旧source残存なし |
| V3-MAC-OBS-RESTART-2026-12-13-01 | Pass | 配信停止中の所有OBSをOBSメニューから終了し、NicoFlowが`再接続中`と`OBS を表示`を表示。再表示でOBS PID `3589`が起動し、`NicoFlow Setup - 618FE5`へ再接続。wrapper `NicoFlow Studio - 89B1E3`は1件、wrapper itemはbase/window/image/commentの4件で重複なし。配信は待機中`00:00:00`のまま |
| V3-MAC-DISABLE-2026-12-13-01 | Pass | 配信停止中にvideo offでOBS接続を維持し、composition journal消去、画像・コメントをbase sceneへ復帰。続くStudio offでもOBS PID `3589`と`00:00:00`を維持し、OBSは`配信開始`のまま |
| V3-MAC-BUILD-2026-12-13-02 | Pass（unsigned） | `timestampUsec`修正後のrelease app 24,905,712 bytes / SHA-256 `5f1bc676498dedb47acb446595577bd529e09ffed004f7b999322f3ed4aa401b`、DMG 7,306,932 bytes / SHA-256 `8003892a988fcc4bd9e774eb5dad9eca5d115e1c8cfec0d71d621758b8ab9878`、DMG VALID。DMG内包appのサイズ・SHA-256一致。ad-hocで`codesign --verify`と`spctl`はFail |
| V3-MAC-DISPLAY-RECHECK-2026-12-13-01 | Pass | OBS UIで画面sourceを作成・選択してNicoFlowへ採用し、prepare、`準備済み / プレビュー確認済み`、画像・コメント込みの非黒合成previewを確認。動画off後に再度onへ戻して継続できることも確認 |
| V3-MAC-WINDOW-RECHECK-2026-12-13-01 | Pass | 同じsourceを`ウィンドウキャプチャ`へ変更し、target「ターミナル」でprepare、非黒previewを確認。NicoFlow PID `5621`、OBS PID `5636`、primary UUID `3189d432-7dc8-44ba-83cd-2055d374e09c`、wrapper 1件 / item 4件で重複なし |
| V3-MAC-CURRENT-CAMERA-AUDIO-01 | Blocked | 今回のmacOSで`system_profiler`がcamera該当なし、audio input 0件。実camera preview、camera overlay、実mic mute、二重音声、A-Vは今回未再試験 |
| V3-MAC-CURRENT-LIVE-01 | Partial Pass | 限定公開を30分25秒、約6,171 kbps、drop 0で実施。配信中の画像差し替え20回でstream再開始・停止なし。停止1回は失敗通知なし、待機中`00:00:00`、OBS`配信開始`、元scene復帰。YouTube Studioは`オフライン / ストリームが終了しました`。独立視聴とNicoFlowの限定公開コメント受信はBlocked |
| V3-MAC-STOP-12SEC-RUNTIME-01 | Pass | 限定公開配信の停止1回で失敗通知なし、待機中`00:00:00`、OBS`配信開始`、元scene復帰を12秒以内に確認 |
| V3-MAC-LIMITED-CHAT-STUDIO-01 | Partial Pass | YouTube Studioへ`NicoFlow 配信テスト 2026-12-13`を投稿し、Studioチャットとチャット合計3件への反映を確認。今回の限定公開枠はログアウト視聴者とNicoFlowの未認証HTTP取得へ`この動画は再生できません`を返したため、NicoFlowの受信はBlocked |
| V3-MAC-LOGIN-ERROR-2026-12-13-01 | Pass | 限定公開のアクセス拒否が`LoginRequired`となり、`この配信のチャットを読み取れません。`を表示。`コメント取得の形式を解析できませんでした`へ誤分類されないことを実機と回帰testで確認 |
| V3-MAC-PUBLIC-CHAT-BACKFILL-01 | Pass | チャット有効な公開YouTube Liveへ接続し、初期応答の既存コメントを直ちに受信。初期修正版は`受信64 / 送信14 / フィルタ50`で連投抑制が履歴へ誤適用されたが、`timestampUsec`修正後は`受信64 / 送信53 / フィルタ11`となった。修正前は初期actionを捨て、次のpollまで0件だった |
| V3-MAC-INDEPENDENT-VIEWER-01 | Blocked | 今回の限定公開枠はログアウト視聴者へアクセス拒否を返した。独立視聴者の映像・音声・コメント確認は未実施 |
| V3-MAC-LIMITED-LIVE-FINAL-01 | Partial Pass | 最終DMGで`NicoFlow 30分コメントテスト 2026-12-13`（`UEGDurnfCAk`）を30分18秒配信。約6,171 kbps、drop 0、再接続0、YouTube品質`非常に良い`。画像差し替え2回でタイマー初期化・stream再開始なし。停止後NicoFlow`待機中 / 00:00:00`、OBS`配信開始 / 00:00:00`、元scene`NicoFlow Setup - 04D2BE`、Studio`データなし`とencoder切断を確認。実音声/A-VがBlockedのためPartial Pass |
| V3-MAC-LIMITED-CHAT-FINAL-01 | Pass | 限定公開チャットへ`MM`（`@GL-Kageyama`）を投稿し、NicoFlowで`受信1 / 送信1 / フィルタ0 / OBS表示1`、初回表示遅延6.5秒を確認 |
| V3-MAC-INDEPENDENT-VIEWER-FINAL-01 | Pass（映像・ライブ・チャット） | ログアウトした独立ブラウザで限定公開バッジ、進行中の映像、ライブ時計、チャットパネル、`MM`（`@GL-Kageyama`）を確認。実音声/A-Vは`V3-MAC-AV-SYNC-01`のBlockedを維持 |
| V3-MAC-LIVE-AV-FINAL-01 | Blocked | 最終配信時のmacOSに利用可能な音声入力がなく、制御した実発話、二重音声、独立視聴者側の実音声、A/V同期を確認できなかった |
| V3-WIN-01 | Partial Pass / Incomplete | Windows 11 22631 / OBS 33.0.3でadapter catalog、画面・ウィンドウ、WASAPI mute、prepare、preview、画像、OBS再起動、動画・Studio無効化をPass。限定公開配信は初回18分33秒で実コメント19件・画像差し替え20回を確認。修正版は新規枠で32分00秒、720p / 6 Mbps、`Excellent`、drop 0、独立視聴720p、失敗通知なしの停止、元scene復帰をPass。物理カメラ、ゲーム実映像、実発話/A-V同期、OBS 31、8 GB、正常終了連動はBlocked。詳細は`WINDOWS_11_V3_ACCEPTANCE.md` |

observed failure:

| ID | 原因 | 修正 |
|---|---|---|
| V3-FAIL-01 | macOSのwindow/displayもtarget catalog unsafeとしてprepare全体を拒否していた | 候補列挙だけを禁止し、OBS UIで確定済みmanaged sourceのprepareは許可。`macos_screen_prepare_uses_source_confirmed_in_obs_ui`を追加 |
| V3-FAIL-02 | 既存wrapperの整理がorphan一覧と移設対象だけを対象にしていたため、以前のprimary/camera itemが残り、後段映像を覆う可能性があった | wrapperをNicoFlow専用管理sceneと明記し、desired set外の直下itemだけを削除。source本体と他sceneは変更しない回帰テストを追加 |
| V3-FAIL-03 | 重複音声判定がbase scene内だけだったため、scene未所属で常時合成される既存global audioを見逃し、同じ物理マイクを管理マイクと二重取得した | scene未所属の同一device入力をglobal audioとして拒否。別の非アクティブsceneだけにある入力を誤検知しない回帰テストを追加し、修正版実機で`DUPLICATE_AUDIO_DEVICE`を確認 |
| V3-FAIL-04 | 配信開始preflightとcached previewが`RuntimeState` mutexを保持したまま同じmutexを再取得し、自己デッドロックした | 値をスコープ付きで1回だけ取得する実装へ修正。`start_preflight_reads_preview_epoch_without_relocking_state`と`cached_preview_reads_last_frame_without_relocking_state`を追加。修正版実機で`StartStream`到達を確認 |
| V3-FAIL-05 | 選択マイクがbase scene外にある場合、wrapperへ配置されず配信音声が無音になった | 選択マイクがbaseの合成グラフにない場合だけ音声専用itemをwrapperへ1件追加。base内に既にある場合は重複追加しない回帰テスト2件を追加し、修正版実機で実レベルを確認 |
| V3-FAIL-06 | macOSでOBS実行ファイルを直接起動するとTCC帰属がOBSアプリと一致せず、音声・画面収録権限が正しく扱われなかった | `/usr/bin/open -n OBS.app --args ...`へ変更。LaunchServices起動でparent PID 1になる所有OBSを、child handleなしで稼働確認・通常終了・強制終了できるようにした |
| V3-FAIL-07 | macOSでOBS再起動後、window captureの保存済み識別子が失効し`GetSourceScreenshot: 702`になった | Managed sourceを再作成せず、OBS UIで対象を再選択する安全経路を文書化。危険なproperty列挙APIは再実行せず、再選択後の再prepareで非黒previewを確認 |
| V3-FAIL-08 | preview更新ボタンとJPEG表示用`img`が同じHTML IDを持ち、JSが画像ではなくボタンを参照したため、backendが非黒previewを返しても画面には黒い枠だけが残った。配信開始時にも同じ描画経路を通るため、配信中だけ黒く見える再現になった | 画像IDを`studio-video-preview-image`へ分離し、JSの取得先を修正。全HTML IDの一意性とbutton/imageそれぞれの参照先を検証するNode回帰テストを追加し、修正版実機でprepare後と配信中の両方で非黒の合成結果を目視確認 |
| V3-FAIL-09 | 土台シーン候補の5分失効後、古いselection IDのまま「構成を反映」すると、汎用エラーだけで再取得方法が分からず最初の画面構成反映が失敗した | `VIDEO_TARGET_CATALOG_EXPIRED`を構造化エラーコードで判定し、シーン一覧を自動更新して「土台にするシーンを選び直してください」と明示する処理を追加。成功時だけ選択変更を確定する契約テストを追加 |
| V3-FAIL-10 | 配信停止中でも映像compositionが`prepared`なら画像slot追加を`IMAGE_COMPOSITION_LOCKED`で拒否していた。画像設定は配信中だけロックすべきだった | ロック判定をStream operator stateが`starting / live / stopping / unknown`の間だけに限定。slot作成、binding、fit変更は`invalidate_image_composition()`でpreparedとpreview適格性を失効させ、再prepareを要求する回帰テスト3件を追加 |
| V3-FAIL-11 | 画像import/applyで設定が更新されるたびに`VideoController::sync_config()`が映像選択の変更有無を区別せず、`Prepared`を`Ready`へ戻していた。配信中に画像を差し替えるとpreview表示が消え、ユーザーには黒い枠として見えた | 映像選択が同じ場合は`Prepared / NeedsPreview / NeedsAttention`を保持し、選択が実際に変わった場合だけselection revisionを進め、compositionとpreviewを失効させるよう修正。保持・失効の回帰テスト2件を追加し、最終候補の配信で20回差し替え中にpreview保持を確認 |
| V3-FAIL-12 | 土台シーンドロップダウンの定期再描画が、操作途中のselection IDより保存済みbase sceneを優先したため、利用者が選んだシーンがApply前に戻ることがあった | カタログ内に現在のselection IDが残っている間はその選択を優先し、カタログ更新でIDが失効した場合だけ保存済みラベルへ戻すよう修正。再描画後の選択保持contract testを追加 |
| V3-FAIL-13 | preview取得がJPEGの形式だけを確認し、全面黒frameも`Fresh / プレビュー確認済み`として開始を通していた。対象sourceの非表示を見逃し、ユーザーには配信可否が分からない黒枠だけが残った | JPEGを復号して非黒画素率を検証し、全面黒を`VIDEO_PREVIEW_BLACK / NeedsAttention / StartStream 0`へ落とす実装を追加。preview更新拒否とprepare時拒否、開始遮断の回帰テスト2件を追加し、修正版実機で黒frame注入、開始無効、対象復旧後の非黒preview復帰を確認 |
| V3-FAIL-14 | `VideoController::prepare`がsource消失、source kind不一致、権限要求を一律`Failed`にし、設計上の`NeedsAttention`や復旧導線と食い違っていた | 構造化エラーコードから状態を決める関数を追加し、`SOURCE_MISSING`、`SOURCE_KIND_MISMATCH`、`CAPTURE_PERMISSION_REQUIRED`などを`NeedsAttention`へ分類。fake transportによる3経路と、開始不可・`OBS を表示`維持の回帰テストを追加 |
| V3-FAIL-15 | group内の探索が、group直下のscene参照だけを再帰し、nested groupの`isGroup`を再帰対象にしていなかった。2段階目のgroup内にある移設対象やwrapper参照を見落とす可能性があった | scene graphとmigration探索の両方にgroup専用の再帰処理を追加。2段階group内の画像検出、wrapper循環拒否、OBS変更0件、開始不可の回帰テスト2件を追加。実OBSでのgroup応答試験は未実施 |
| V3-FAIL-16 | staged inputの期限切れ・消失時にcatalog entryだけを置き換え、未採用の旧inputをOBSへ残していた。再選択を繰り返すと管理外の一時sourceが蓄積する可能性があった | 期限切れ時とjournal reconcile時に、未採用inputだけを保存UUIDと一致させて削除するよう修正。失効時削除とjournal空化の回帰テスト2件を追加。採用済みsourceは削除対象外 |
| V3-FAIL-17 | selection journal reconcileが削除API失敗を無視してjournalを空にしていたため、OBS切断中の未採用inputを次回起動で再回収できなかった | 削除またはOBS照会に失敗したentryだけをjournalへ残し、接続復旧後のreconcileでUUID一致削除を再試行するよう修正。失敗保持と再試行成功の回帰テストを追加 |
| V3-FAIL-18 | preview取得失敗後のrollbackも失敗した場合、`apply/composition` journalを消してから`PREPARE_ROLLBACK_FAILED`を返していたため、再起動時の復旧材料を失う可能性があった | rollback成功時だけjournalを消去し、失敗時は両journalを保持して`Uncertain`、開始不可にするよう修正。OBS切断を模したrollback失敗の回帰テストを追加 |
| V3-FAIL-19 | selection journal reconcileが「adopted=trueかつ設定済み」の両方を要求していたため、設定保存後のadopted記録失敗時に管理sourceを削除し得た | 設定に存在するUUIDはadopted記録に依存せず保持し、両方とも未確定の入力だけをcleanup対象にするよう修正。設定済みUUID保持の回帰テストを追加 |
| V3-FAIL-20 | target選択の設定書き込み失敗と読み戻し不一致に対する障害注入テストがなく、採用済み扱いや設定残留の可能性を自動検証できていなかった | fake transportへ書き込み失敗と次回書き込み無視を注入可能にし、失敗時はsource未採用、読み戻し不一致時は旧設定復元となる回帰テスト2件を追加 |
| V3-FAIL-21 | Windows限定公開配信を1080p / 10 Mbpsで開始すると、OBSのdropが0でもYouTube Studioが受信映像不足の警告を出し、配信品質が一時`Poor`になった | OBS出力を`1280x720 / 30fps / 6,000 kbps`へ変更。修正版の新規限定公開枠で32分00秒、`Excellent`、映像不足0、drop 0を確認 |
| V3-FAIL-22 | Windows配信停止時、OBSの`outputActive=false`反映が4秒を超え、NicoFlowが停止失敗を表示したが、その後にOBSとYouTubeは停止済みになった | 停止確認待機を12秒へ延ばし、遅延停止を再現するfake transport回帰テストを追加。修正版で停止1回、失敗通知なし、5秒以内に待機・00:00:00・元scene復帰を確認 |
| V3-FAIL-23 | purposeを画面・ウィンドウからカメラへ変えた際、期限内の未採用`screen_capture` staged inputをkind確認なしで再利用し、カメラtarget探索へ渡す可能性があった | `ensure_staged`はstaged kindとadapter kindが一致する場合だけ再利用し、設定から未参照の旧inputを削除してから正しいkindを作るよう修正。`staged_input_kind_mismatch_is_replaced_without_leaking_old_input`を追加し、実機journalで確認 |
| V3-FAIL-24 | purpose変更で採用済みstaged inputの設定参照が消えても、`adopted=true`を根拠にcleanupとjournal reconcileから除外していたため、OBSに管理外sourceが残り得た | cleanupをadopted flagではなく`primary / camera_overlay / microphone`の現在設定参照で判定。設定から未参照なら採用済みでも削除し、`save_selection_journal(false)`は未参照entryを保持してreconcileで再試行する。`adopted_staged_input_is_removed_after_configuration_reference_is_cleared`と`adopted_unconfigured_staged_input_remains_journaled_for_reconcile`を追加し、Rust回帰で確認 |
| V3-FAIL-25 | prepare後の開始直前preflightで`verify_prepared`が失敗してもsnapshotを`Prepared`のまま返し、古いpreview revisionや開始可能状態を残す余地があった | 失敗時はerror codeに対応するphase、`Failed` operation、`previewed_revision=None`、失敗preview、safe messageへ遷移して元errorを返すよう修正。prepare後source消失とwrapper item消失の回帰test 2件を追加し、`NeedsAttention`、program scene不変、開始不可を確認 |
| V3-FAIL-26 | 固定していた`Chrome/142` User-AgentをYouTubeが古いブラウザとして拒否し、NicoFlowがエラーHTMLを`コメント取得の形式を解析できませんでした`と誤表示した。更新後も限定公開枠が未認証クライアントへ返すアクセスエラーHTMLはParseと区別できなかった | User-Agentを確認時の`Chrome/159`へ更新し、`チャットをご利用いただけません`、`この動画は再生できません`、`Something went wrong`をアクセスエラーとして`LoginRequired`へ分類。helperと実HTTP fakeの回帰test 2件を追加。チャット有効な公開YouTube Liveで実1 pollがPassし、今回の限定公開枠は未認証取得不可としてBlockedを維持 |
| V3-FAIL-27 | YouTubeの初期チャット応答には既存コメントが含まれていたが、旧実装は継続トークンだけを保存して初期actionを捨てていたため、接続直後のカウンターが0件のままだった | 初回resolve時だけ初期actionを送信し、再接続時は同じbacklogを再送しないよう修正。初期actionをrun経由で受信する回帰testを追加し、実機で接続直後の受信を確認 |
| V3-FAIL-28 | 初期actionの`received_at`がすべて解析時刻になり、履歴の同一ユーザーへ24秒の連投抑制が一斉適用された。実機は`受信64 / 送信14 / フィルタ50`となり、受信したコメントの大半が履歴時刻と無関係に落ちた | `timestampUsec`のstring / numberをmsへ変換して`received_at`へ設定し、欠落時だけ現在時刻へfallback。両形式の回帰test 2件を追加。同じ公開Liveで`受信64 / 送信53 / フィルタ11`を確認 |

この時点では、camera / display / windowのprepare、preview、wrapper reconcile、
NicoFlow / OBS再起動、管理マイクの実入力とmute、所有OBSの連動終了、
限定公開30分超、配信停止後の元scene復帰、無効化がPassした。独立した視聴者側でも
限定公開映像、ライブ進行、コメント、配信中の画像差し替えを確認したが、実音声波形と
録画によるA/V同期、実OS権限拒否・実OBS対象消失の一部はBlockedまたは未実施である。画像20回の実差し替えは
最終候補でPassした。WindowsのDeferredはmacOSのFailへ読み替えない。

2026-12-13のmacOS再検証では、所有OBS復旧、OBS再起動、wrapper重複防止、
video / Studio無効化、staged input kind修正、display / window再選択と非黒previewを
Passした。先行限定公開配信は30分25秒、約6,171 kbps、drop 0、画像差し替え20回で継続し、
停止12秒待機、待機中`00:00:00`、OBS`配信開始`、元scene復帰、
Studio`オフライン / ストリームが終了しました`もPassした。公開Liveでは初期コメント
`受信64 / 送信53 / フィルタ11`を確認した。最終DMGでは別の限定公開枠を30分18秒配信し、
約6,171 kbps、drop 0、再接続0、画像差し替え2回で継続した。`MM`の受信と
ログアウト視聴者での映像・ライブ・チャット表示もPassした。一方、今回の実行環境は
camera / audio入力0件で、実camera preview、実音声・A-VがBlockedである。

## 18. 受け入れ記録テンプレート

```text
判定:
実施日時:
実施者:
基準 commit / 検証 HEAD:
OS:
OBS:
NicoFlow:
WebView:
入力機器 / 対象:
事前承認:
実行コマンド:
結果:
証跡:
秘密情報確認:
Fail / Blocked:
再開条件:
```

Blocked には必ず次を書く。

- 未検証理由
- 必要機材、権限、配信枠、資格情報
- 実施済み項目との区別
- 再開条件
- v2 または他目的への影響

## 19. リリース判定

Pass:

- 全 Must 自動テストが Pass
- v2 回帰が Pass
- macOS / Windows の Must 実機経路が Pass
- 30 分以上の限定公開配信が Pass
- secret sentinel が Pass
- rollback / disable が Pass

Partial Pass:

- 対象 OS または目的に Blocked がある
- その範囲を UI で unsupported / 未対応と明示
- v2 と成立した動画経路は Pass

Fail:

- 管理対象外 source / scene / audio を変更
- 秘密情報を取得・保存・表示
- 配信停止または継続 drop を説明できない
- rollback 失敗を成功表示
- v2 Must が Fail

現時点の判定は **Partial Pass / Incomplete** である。Phase 1〜3の実装と
自動テスト、macOSのdisplay / window再検証、非黒preview、OBS / NicoFlow再起動、
所有OBS連動終了、先行限定公開30分25秒、drop 0、画像20回差し替え、停止12秒待機、
元scene復帰、無効化は今回Passした。過去macOS実機ではcamera、実音声、
独立視聴もPassしているが、今回の環境はcamera / audio入力0件のため再検証へ
読み替えない。先行限定公開枠の未認証アクセス制限は履歴として残すが、最終30分18秒枠で
NicoFlowの限定公開コメント受信とログアウト映像・チャット視聴をPassした。
公開Liveで初期コメント取り込みもPassした。
実音声波形と録画によるA/V同期、実OS権限拒否・実OBS対象消失の一部にも
Blockedまたは未実施があり、第3版全体はリリース可能と判定しない。
Windows 11 / OBS 33.0.3は画面・ウィンドウ、catalog、
mute、preview、画像差し替え、OBS再起動、動画無効化、Studio無効化がPassした。
限定公開配信は初回に18分33秒、独立視聴、コメント19件、音声送信、画像差し替え20回を
確認し、初回1080p / 10 Mbpsの品質警告、停止確認の4秒超過を検出した。
停止待機と720p / 6 Mbpsを修正したrelease appの新規配信枠で32分00秒、`Excellent`、
drop 0、独立視聴720p、失敗通知なしの停止、元scene復帰を再確認した。
物理カメラ、実ゲーム映像、制御された実音声とA/V同期、OBS 31、8 GB性能、
正常終了連動はBlockedのPartial Passである。macOSの受入結果とは分離する。

2026-12-13のmacOS再検証は、Rust 267件、Node 86件、未署名app / DMG、
所有OBS復旧、OBS再起動、wrapper重複防止、video / Studio無効化、
staged input kind修正と未参照source cleanup、display / window再選択と非黒previewを
Passした。先行限定公開配信は30分25秒、drop 0、画像差し替え20回、停止12秒待機、
元scene復帰、Studioの`オフライン / ストリームが終了しました`をPassした。
コメントアクセス分類、初期コメント取り込み、`timestampUsec`による履歴時刻を修正し、
公開Liveで`受信64 / 送信53 / フィルタ11`を確認した。
最終DMGでは限定公開配信を30分18秒継続し、約6,171 kbps、drop 0、再接続0、
画像差し替え2回、実コメント`MM`の受信、ログアウト視聴者での映像・チャット表示、
停止後の元scene復帰とencoder切断をPassした。今回の環境はcamera / audio入力0件で、
実camera preview・実音声・A-VがBlockedのため、macOS受け入れは
**In Progress / Incomplete** と判定する。

## 20. 次に行う作業

1. camera / audio入力を用意し、今回Blockedの実camera preview、実音声、A-Vを再試験する。
2. fake transportで確認済みのcamera / display / window対象消失・権限要求以外に、
   実OS権限ダイアログの拒否と実OBSでの管理対象削除を安全に再現し、
   NeedsAttentionと`OBS を表示`による復旧を確認する。
3. 音声出力が可能な時間帯に、独立した視聴者側録画で映像、実音声、A/V同期、二重音声を確認する。通常ウインドウの試験映像を使い、全画面で別Spaceへ移動させない。
4. Windows 11 / OBS 31 / 33 / 8 GB負荷をDeferred項目として実施する。
