# NicoFlow 第3版 OBS 動画配信 実装計画

| 項目 | 内容 |
|---|---|
| 状態 | 実装・自動テスト完了、macOS display / window・30分18秒限定公開配信Partial Pass、限定公開チャット・ログアウト視聴Pass、macOS camera / 実音声Incomplete、Windows 11 / OBS 33画面・限定公開配信Partial Pass、視聴者側A/V同期Blocked |
| 親文書 | [第3版 OBS 動画配信 要件定義](OBS_VIDEO_STREAMING.md) |
| 詳細設計 | [第3版 OBS 動画配信 詳細設計](OBS_VIDEO_STREAMING_DETAILED_DESIGN.md) |
| テスト計画 | [第3版 OBS 動画配信 テスト計画](OBS_VIDEO_STREAMING_TEST_PLAN.md) |
| 既存実装計画 | [OBS Hidden Studio 実装計画](OBS_HIDDEN_STUDIO_IMPLEMENTATION_PLAN.md) |
| Windows受入 | [Windows 11 実機受け入れ記録](WINDOWS_11_V3_ACCEPTANCE.md) |
| 対象ブランチ | `codex/obs-video-streaming-v3` |
| 基準 commit | `9af4cbffe5b2ec31df04b5843d7690a0f04c2ec289e906db818ae95272cd10f1` |
| 最終更新 | 2026-12-13 |

## 1. 目的と進め方

本書は第3版の動画配信 MVP を、実装、テスト、文書、実機受け入れまで
段階的に進めるための作業計画である。

要件の正は [要件定義](OBS_VIDEO_STREAMING.md)、設計判断の正は
[詳細設計](OBS_VIDEO_STREAMING_DETAILED_DESIGN.md) とする。
チェックボックスは、コード変更だけでなく、対応するテストと終了条件を
実際に確認できた場合だけ更新する。

進め方:

1. Phase 0 より前に利用条件・プライバシー表示を更新する。
2. Phase 0 の実機結果を詳細設計へ反映する。
3. Phase 1 で v2 回帰を固定する。
4. Phase 2 で映像ソースと専用シーンを完成させる。
5. Phase 3 でマイク、UI、配信開始を接続する。
6. Phase 4 で障害注入、実機、限定公開配信を受け入れる。
7. 未実施の実機・署名・配信項目は Pass にせず Blocked として残す。

## 2. 現状ベースライン

| 領域 | 基準 commit の状態 | v3 で追加するもの |
|---|---|---|
| 設定 | `CURRENT_VERSION=2`、`StudioConfig.imageSlots` | version 3、`studio.video`、移行 |
| Studio状態 | OBS / Stream / Image snapshot | Video snapshot と reducer |
| OBS制御 | image / transform / stream / 再接続 | shared RPC、video transport |
| コメント | 現在シーンまたは指定シーンへ直接配置 | source と scene item の責務分離 |
| 画像 | 配信中の file 差し替え、履歴、復旧 | 専用シーン移設との共存 |
| UI | 画像、配信、OBS 状態 | 目的、対象、プレビュー、ミュート |
| テスト | v2 Rust / JS / 実機記録 | video contract、composition、OS 実機 |
| OBS互換 | OBS 28 以降で v2 | OBS 31 / 33 で動画、v2 は 28 以降維持 |

未追跡文書:

- `docs/OBS_VIDEO_STREAMING.md`
- `docs/spikes/OBS_VIDEO_STREAMING_SPIKE.md`
- `docs/OBS_VIDEO_STREAMING_DETAILED_DESIGN.md`
- `docs/OBS_VIDEO_STREAMING_IMPLEMENTATION_PLAN.md`
- `docs/OBS_VIDEO_STREAMING_TEST_PLAN.md`

コミットと Push はユーザーの明示依頼まで行わない。

## 3. Phase 一覧

| Phase | 目的 | 主な成果 | 次へ進む条件 |
|---|---|---|---|
| 0 | 実機スパイク | OS / OBS 差分、権限、scene / UUID / preview の実測 | adapter の設計値を確定 |
| 1 | 契約、設定、Capability | v3 移行、型、IPC、reducer、無効時回帰 | v2 回帰と v3 disabled test が Pass |
| 2 | Managed 映像と専用シーン | カメラ、画面、ウィンドウ、ゲーム、overlay、base 選択、移設、rollback、自動 preview | 管理対象外を変えず準備・後始末できる |
| 3 | マイク、UI、配信操作 | mute、目的別 UI、preview gate、開始、停止、v2 構成復帰 | macOS / Windows の通常経路が Pass |
| 4 | 障害、実機、受け入れ | fault injection、30分配信、文書、リリース判定 | Must が Pass、未実施は Blocked |

Phase 0 の承認前に、カメラ、画面、マイク、OBS 再起動を伴う操作を行わない。

2026-12-12のmacOS 27.0.1 / OBS 33.0.3実測では、UUID追跡、nested wrapper、
contain中央配置、program scene中のJPEG合成、管理マイクの実入力と配信中mute、
OBS再起動後のwindow再選択とUUID再照合、UUID cleanup、所有OBSの連動終了がPassした。
カメラは既存の管理sourceをOBS UIで確認した後にNicoFlowで候補取得・採用・prepareし、
非黒の実映像を確認した。以前の黒frameはOS権限ではなく候補取得・検証経路の問題だった。
screen target列挙はOBSをクラッシュさせたため、OBS UIで対象を確定し、NicoFlowが
候補列挙を行わない安全経路を実装した。窓映像はOBS UIで実映像を目視し、修正版
NicoFlowのprepare、wrapper cleanup、NicoFlow再起動後reconcile、限定公開30分超の
配信までPassした。
視聴者側の独立したA/V同期確認とWindows/OBS 31は未完了だが、画像20回の実差し替えは
最終候補でPassした。Phase 0の未実施項目をPassへ読み替えない。

2026-12-13のmacOS再検証では、所有OBSの起動・非表示・`OBS を表示`・通常終了、
停止中OBS再起動後の再接続、wrapper重複防止、video / Studio無効化をPassした。
purpose変更時に旧`screen_capture` staged inputをカメラへ誤再利用する問題を修正し、
kind不一致時の旧source削除に加えて、設定参照が消えた採用済みsourceのcleanupと
journal再調整を追加し、回帰test 3件で固定した。display / windowのsource消失と
権限要求をfake transportで検証する回帰test 2件も追加した。さらに開始直前
`verify_prepared`失敗時にsnapshotが`Prepared`のまま残り得たため、失敗phase、
`Failed` operation、preview失効、safe messageへ遷移するよう修正し、prepare後の
source消失とwrapper item消失を固定する回帰test 2件を追加した。コメント取得では
古いUser-Agentとアクセス拒否HTMLの誤分類を修正し、初期チャット応答の既存コメントを
一度だけ取り込む回帰test 3件を追加した。初回実機では履歴が接続時刻扱いとなり
連投抑制が50件へ誤適用されたため、YouTubeの`timestampUsec`を履歴時刻へ変換する
回帰test 2件を追加した。Rust 267件、Node 86件がPassした。
OBS UIで確定したdisplay sourceと、同じsourceをwindow方式へ変更した経路の双方で
prepare、非黒preview、wrapper item 4件の重複なしをPassした。限定公開配信は30分25秒、
約6,171 kbps、drop 0、画像差し替え20回、停止12秒待機、元scene復帰をPassした。
公開YouTube Liveでは修正後に`受信64 / 送信53 / フィルタ11`を確認した。
今回の実行環境はcamera / audio入力0件で、実camera preview・mute・A-VはBlocked。
限定公開枠は未認証アクセスを拒否したため、NicoFlowの限定公開コメント受信と
独立視聴もBlocked。

最終DMGでは新しい限定公開枠`UEGDurnfCAk`を30分18秒配信し、約6,171 kbps、
drop 0、再接続0、YouTube品質`非常に良い`を確認した。画像差し替え2回でも
stream再開始はなく、実コメント`MM`をNicoFlowが`受信1 / 送信1 / フィルタ0 /
OBS表示1`、初回6.5秒で反映した。ログアウトした独立ブラウザでも限定公開映像、
ライブ時計、チャットパネル、実コメントを確認し、先行枠の限定公開コメントと
独立視聴のBlockedを解消した。停止後は元scene`NicoFlow Setup - 04D2BE`へ復帰し、
NicoFlow PID `30254` / OBS PID `30264`を`Quit NicoFlow`で終了、残存0を確認した。
実音声とA/V同期は音声入力がないためBlockedである。

## 4. Phase 0: 同意文書更新と実機スパイク

### 4.0 事前文書更新

- [x] `docs/TOS.md` にカメラ、画面、ウィンドウ、ゲーム、音声取得の明示同意を追加する。
- [ ] プライバシー表示に、取得開始は利用者操作、通常ログへ対象名を残さないことを追加する。
- [x] Phase 0 の取得試験より前に文書更新とレビューを完了する。
- [x] この文書更新前にカメラ、画面、マイクの取得試験を開始しない。

### 4.1 事前承認

- [x] 使用する macOS 実機、OS version、OBS version を記録する。
- [ ] 使用する Windows 11 実機、OBS version を記録する。
- [x] 使用するカメラ、マイク、画面、ウィンドウ、ゲームを承認する。
- [x] 録画、保存、限定公開配信の有無を承認する。
- [x] OBS 再起動が必要になる可能性を説明する。
- [x] 画面へ表示しない情報と対象外アプリを確認する。

### 4.2 macOS

- [ ] OBS 31 でカメラ input kind、既定設定、target property を確認する。
- [x] OBS 33 でカメラ input kind、既定設定、target property を確認する。
- [ ] カメラの TCC 権限 dialog と拒否後の応答を確認する。
- [ ] `screen_capture` の display / window の識別子と再起動後の安定性を確認する。
- [ ] 画面収録権限拒否時に成功表示されないことを確認する。
- [x] `coreaudio_input_capture` の device target と mute 読み戻しを確認する。
- [ ] マイク権限拒否時に成功表示されないことを確認する。
- [x] OBS 自身を画面キャプチャしない設定が可能か確認する。
- [x] base scene を wrapper scene に入れ子にできることを確認する。
- [x] wrapper scene の `GetSourceScreenshot` が合成結果を返すか確認する。
- [x] scene / input UUID の取得と名前変更追跡を確認する。

### 4.3 Windows 11

- [ ] OBS 31 で `dshow_input` の target と埋め込み音声無効化方法を確認する。
- [ ] OBS 33 で `dshow_input` の target と埋め込み音声無効化方法を確認する。
- [ ] `monitor_capture` の monitor target と HDR / SDR 応答を確認する。
- [ ] `window_capture` の window target と保護対象の応答を確認する。
- [ ] `game_capture` の成功、失敗、window fallback の応答を確認する。
- [ ] `wasapi_input_capture` の device target と mute 読み戻しを確認する。
- [ ] OS のカメラ / マイク privacy 拒否時に成功表示されないことを確認する。
- [ ] scene / input UUID の取得と名前変更追跡を確認する。
- [ ] 8 GB 環境でカメラ + 画面 + マイク + NicoFlow の同時起動を確認する。
- [ ] 1920x1080 / 30 fps / hardware H.264 の基準値を記録する。

### 4.4 共通 API

- [ ] `GetVersion.availableRequests` の必要 request を OBS 31 / 33 で比較する。
- [x] `CreateInput` 応答から input UUID を取得できることを確認する。
- [x] `GetInputList` で UUID、kind、名前を解決できることを確認する。
- [x] `GetInputDefaultSettings` と許可キー overlay の読み戻しを確認する。
- [ ] `GetInputPropertiesListPropertyItems` の target raw value 形式を確認する。
- [ ] staged Managed input を作成し、property list 取得後に prepare で再利用できることを確認する。
- [ ] staged input を未採用のまま取消・再起動した場合に UUID 一致で後始末できることを確認する。
- [x] `CreateScene`、scene item 作成、index 並べ替えを確認する。
- [x] `GetSceneItemSource` で scene item から source UUID を解決できることを確認する。
- [ ] `GetSceneItemList` の `isGroup` と `GetGroupSceneItemList` で group 内を読み取れることを確認する。
- [ ] base scene の循環参照を読み取り専用で検出できるか確認する。
- [x] `GetSourceScreenshot` の JPEG / 640 px / 2 秒間隔を確認する。
- [x] `SetInputMute` 後の `GetInputMute` 読み戻しを確認する。
- [x] OBS 正常再起動後も scene UUID と wrapper 内 base scene 参照 UUID が安定することを確認する。
- [x] OBS 同時に作成した input UUID が再起動後も安定することを、入力を作成した状態で確認する。

### 4.5 終了条件と Go / No-Go

- [x] 詳細設計 18 章の未決事項を実測値で更新する。
- [ ] OS 別 adapter の kind と target property を確定する。
- [x] 現在 program scene を base 候補として返し、利用者選択とは区別できることを確認する。
- [x] Must を満たせない OS / 目的を特定し、Blocked 条件を記録する。
- [x] ユーザー既存 OBS 設定を変更せず、テスト用 scene だけで検証したことを確認する。
- [x] 実配信を行い、限定公開、時間、drop、終了結果を記録する。

Go 条件:

- macOS / Windows の両方で最低1つのカメラ経路が成立する。
- 画面またはウィンドウの最低1経路が成立する。
- Managed input を UUID で追跡できる。
- 専用シーンを安全に構成し、元 scene へ戻せる見込みがある。

No-Go の場合、v3 全体を実装開始せず、成立した目的だけに範囲を縮小する。

## 5. Phase 1: 契約、設定 v3、Capability

### 5.1 設定と型

- [x] `CURRENT_VERSION` を 3 に更新する。
- [x] `VideoConfig`、scene/source ref、purpose、role、preset を追加する。
- [x] `ImageSlotConfig.sourceUuid: Option<String>` を追加し、v2 の未設定を許容する。
- [x] `studio.video.enabled` を初期 false にする。
- [x] `disableRequested` を構成復帰待ちとして追加し、`enabled=false` との不正組合せを拒否する。
- [x] `studio.video` を v2 設定へ安全に追加する移行を実装する。
- [x] v2 raw JSON のバックアップを保存する。
- [x] 未知 version の拒否と上書き禁止を維持する。
- [x] 破損 JSON、型不正、UUID 重複、role/kind 不一致の validation を追加する。
- [x] target raw value、window 名、device 名を設定へ保存しない。

### 5.2 Capability

- [x] `VideoCapabilitySnapshot` と reason code を追加する。
- [x] OBS major version 31 / 33 の video gate を実装する。
- [x] `availableRequests`、input kind、default settings の判定を実装する。
- [x] UUID と screenshot の必要機能を判定する。
- [x] video unsupported でも v2 Studio を継続する。
- [ ] capability の結果を最短 TTL でキャッシュし、再接続で無効化する。

### 5.3 Snapshot、IPC、reducer

- [x] `StudioSnapshot.video` を追加する。
- [x] disabled / unsupported / needs consent / selection / prepare の型を追加する。
- [x] `selectionRevision`、`previewedRevision`、`disableRequested`、`needs_preview`、`disabling` を追加する。
- [x] command ごとの入力検証とエラー envelope を追加する。
- [x] `studio://state` の revision 契約を維持する。
- [x] `web/studio_state.js` に video の初期値と merge を追加する。
- [x] preview data URL と target catalog を永続 reducer へ入れない。
- [x] `video.enabled=false` で video command と OBS 変更を拒否する。

### 5.4 共通 OBS 境界

- [x] 既存 `ObsImageTransport` の外部契約を維持する。
- [x] 共有 RPC / connection の最小内部境界を追加する。
- [x] `ObsVideoTransport` trait と mock を追加する。
- [x] 接続 epoch、events、raw request の重複実装を避ける。
- [x] 画像 transport の既存 unit / contract test をすべて維持する。

### 5.5 終了条件

- [x] v2 config の完全移行 test が Pass する。
- [x] v3 disabled で v2 の起動、コメント、画像、配信操作に差分がない。
- [x] `video.enabled=false` で動画 OBS request が 0 件である。
- [ ] OBS 28 / 30 で v2 が維持され、動画だけ unsupported になる。
- [x] frontend reducer の逆順 revision test が Pass する。

## 6. Phase 2: Managed 映像と専用シーン

### 6.1 Managed source

- [x] OS adapter の kind と target property を実装する。
- [x] 衝突しない Managed source 名を生成する。
- [x] Managed input の作成、UUID 保存、kind 検証を実装する。
- [x] target catalog を要求時だけ取得する。
- [x] `video-selection-intent.json` と staged Managed input の作成・再利用・後始末を実装する。
- [x] catalog 取消、5 分失効、再接続、再起動で未採用 staged input を UUID 一致で cleanup する。
- [x] raw target value を短命 selection ID の内側に保持する。
- [x] 許可設定だけを overlay し、読み戻し検証する。
- [x] 読み戻し不一致時の旧設定復帰を実装する。
- [x] UUID 消失時に類似名を再利用しない。
- [ ] Windows game capture の失敗を fallback せず明示する。

### 6.2 カメラ、画面、ウィンドウ、ゲーム

- [x] macOS camera adapter を実装する。
- [x] macOS display / window adapter を実装する。
- [x] Windows camera adapter を実装する。
- [x] Windows display / window adapter を実装する。
- [x] Windows game adapter を実装する。
- [x] 映像入力の埋め込み音声を既定で使わない。
- [x] 埋め込み音声の無効化と読み戻しができない場合に開始を拒否する。
- [x] primary 1 + camera overlay 1 の cardinality を validation する。
- [x] camera-only で追加 camera overlay を許可しない。
- [x] permission / target missing を `NeedsAttention` にする。

### 6.3 コメント source の分離

- [x] browser source の URL 更新と source 解決を共通 service へ分離する。
- [x] source 作成と scene item 配置を別操作にする。
- [x] v2 の現在シーン配置と visible 切替を維持する。
- [x] wrapper では同じ browser source の scene item を1回だけ作る。
- [x] source を複製しない。

### 6.4 専用シーン

- [x] wrapper UUID/name の作成・解決を実装する。
- [x] `studio_video_list_base_scenes` を追加し、現在 program scene を既定候補として返す。
- [x] 利用者確認前の既定候補を `baseScene` として永続化しない。
- [x] base scene 未確定の prepare を `BASE_SCENE_REQUIRED` で拒否する。
- [x] 既存ユーザー scene を wrapper として再利用しない。
- [x] base scene の循環参照と自己参照を拒否する。
- [x] scene item の上からコメント、画像、camera overlay、primary、base の順序を実装する。
- [x] 順序、transform、enabled を読み戻す。
- [x] wrapper 直下の旧 base / 旧 Managed source item を desired set と照合し、
  source 本体や他 scene を変更せず cleanup する。
- [ ] `GetGroupSceneItemList` を再帰確認し、group 内の管理対象を自動移設しない。
- [x] primary の contain 中央配置を実装する。
- [x] camera overlay の 4 隅 preset を実装する。
- [x] `boundsType=none` で boundsWidth / boundsHeight を送らない。

### 6.5 v2 構成の初回移設

- [x] base / current scene の直接 item を読み取る。
- [x] 入れ子シーン内の対象を再帰検出する。
- [ ] 入れ子 group 内の対象を `GetGroupSceneItemList` で再帰検出する。
- [x] nested conflict と ambiguous item を安全側で拒否する。
- [x] 移設対象を source UUID/正確な設定名だけで照合する。
- [x] v2 画像 slot は sourceName + kind の一意一致から source UUID を解決し、
  同一移設トランザクションで設定へ保存する。
- [x] 保存済み source UUID 消失時に sourceName へ fallback しない。
- [x] 同意前に OBS を変更しない。
- [x] 元 index、transform、enabled を journal へ保存する。
- [x] base から wrapper への item 移設と読み戻しを実装する。
- [x] 影響した全 `ImageSlotConfig.sceneName` と `sourceUuid` を原子的に更新する。
- [x] 設定保存失敗時に OBS item と全 `sceneName` / `sourceUuid` を旧値へ戻す。
- [x] rollback で base の元位置へ戻す。
- [x] 対象ソースを含まない base scene は変更しない。

### 6.6 配信前トランザクション

- [x] `video-apply-intent.json` の原子的保存を実装する。
- [x] 新規作成、設定変更、scene item 作成、順序設定を1トランザクションにする。
- [x] 失敗時に新規 Managed source と wrapper だけを削除する。
- [x] 既存 Managed settings / transform の旧値復帰を実装する。
- [x] rollback 失敗を `Uncertain` とし、開始を拒否する。
- [x] 起動時 reconcile を実装する。
- [x] 管理対象外 scene/source/audio を変更しない contract test を追加する。

### 6.7 プレビュー

- [x] `studio_video_preview` を追加する。
- [x] `studio_video_prepare` の成功時に wrapper preview を自動取得し、
  `VideoPrepareResult { snapshot, preview }` を返す。
- [x] 最大幅 640 px、JPEG、品質 65〜75 を実装する。
- [x] 2 秒 cooldown と配信中拒否を実装する。
- [x] preview を設定、ログ、診断、履歴へ保存しない。
- [x] 目的、target、接続 epoch の変更で古い表示を破棄する。
- [x] selectionRevision と previewedRevision を実装し、古い preview では開始できないようにする。
- [x] JPEG data URL を専用の `img` 要素へ描画し、画像と更新ボタンの ID 重複を
  検出する回帰テストを追加する。

### 6.8 終了条件

- [x] macOS / Windows で display / window の準備が Pass する。
- [ ] camera overlay の追加、削除、preset 変更が Pass する。
- [ ] v2 コメント / 画像が wrapper 上で1回だけ表示される。
- [ ] 初回移設の同意、拒否、rollback、再起動 reconcile が Pass する。
- [x] 管理対象外 source、scene、既存音声が不変である。
- [x] macOS / OBS 33 の window 経路で prepare、非黒 preview、wrapper 再照合が Pass する。

## 7. Phase 3: マイク、UI、配信開始

### 7.1 マイク

- [x] macOS / Windows の Managed microphone adapter を実装する。
- [x] UUID で microphone を追跡する。
- [x] 同一 target の未ミュート音声入力を読み取り専用で検出する。
- [x] 重複検出時に開始を止め、OBS 表示を案内する。
- [x] `SetInputMute`、`GetInputMute` 読み戻しを実装する。
- [x] 配信中 mute / unmute を実装する。
- [x] 音量、track、filter を変更しない。
- [x] v3.0 では volume meter を購読しない。
- [x] 配信中に管理マイクを2回mute/unmuteし、OBS読み戻し一致を実機確認する。

### 7.2 配信 gate と scene 復帰

- [x] video prepared と target readback を開始 gate に追加する。
- [x] `previewedRevision >= selectionRevision` を開始 gate に追加する。
- [x] preview revision 不一致を `PREVIEW_REQUIRED` で拒否する。
- [x] 開始前に wrapper へ切り替え、読み戻す。
- [x] scene 切替成功後の start 失敗で元 scene へ戻す。
- [x] scene 変更 journal を実装する。
- [x] 利用者の scene 変更を検出し、自動で戻さない。
- [x] 未変更の停止時だけ元 scene へ戻す。
- [x] 復帰失敗を stop 成功と混同せず NeedsAttention にする。
- [x] 配信中は映像構成 command を拒否し、mute と画像差し替えだけ許可する。
- [x] 配信中の画像 slot 作成、binding、source 再作成、fit/transform/sceneName 変更を
  `IMAGE_COMPOSITION_LOCKED` で拒否する。
- [x] 準備済みスロットの既存 file 差し替えと旧画像復帰だけは配信中も許可する。

### 7.3 動画無効化と v2 構成復帰

- [x] 配信中の `video.enabled=false` は `disableRequested=true` だけを保存する。
- [x] disable 要求中も配信、wrapper、source、画像 file を変更しない。
- [x] 配信停止後に comment/image scene item を元 scene または base scene へ戻す。
- [x] 影響した `ImageSlotConfig.sceneName` を復帰先へ戻す。
- [x] OBS と設定の両方を読み戻した後だけ `enabled=false` を保存する。
- [x] 復帰失敗を `DISABLE_ROLLBACK_FAILED`、NeedsAttention、OBS 表示にする。
- [x] 再起動時に `disableRequested` の復帰を reconcile する。
- [x] v3 構成の配信中に `studio.enabled=false` を要求された場合、
  WebSocket を閉じず停止後の復帰を要求する。

### 7.4 UI

- [x] purpose、base scene、primary、camera overlay、mic を既存 Studio へ統合する。
- [x] OBS 用語を標準経路から除外する。
- [x] NeedsConsent、NeedsSelection、Applying、Prepared、Failed、Uncertain を表示する。
- [x] NeedsPreview、Disabling と古い preview の開始不可を表示する。
- [x] Busy 中も配信停止と OBS を表示を残す。
- [x] camera overlay の 4 隅 preset を操作できる。
- [x] preview を明示更新できる。
- [x] 長い日本語名を安全に省略し、全文を title / aria-label で確認できる。
- [ ] keyboard だけで目的、dropdown、preview、prepare、mute を操作できる。
- [x] keyboard の Tab / Space だけで管理マイクの mute/unmute を操作できる。
- [ ] 最小幅、DPI 100 / 125 / 150 / 200%、重なりを確認する。
- [ ] 既存コメント、NG、スーパーチャット、リプレイ、診断導線を維持する。

### 7.5 文書

- [x] Phase 0 で更新した `docs/TOS.md` が実装済み同意画面と一致することを確認する。
- [x] `docs/OBS.md` に v3 の初回セットアップを追加する。
- [x] `docs/LIVE_SETUP.md` に目的別の配信手順を追加する。
- [x] `docs/TROUBLESHOOTING.md` に権限、scene 移設、game capture、音声重複を追加する。
- [x] 第2版へのロールバック手順を明記する。

### 7.6 終了条件

- [ ] macOS でカメラ + mic の準備、開始、停止、mute が Pass する。
- [ ] Windows 11 でカメラ + mic の準備、開始、停止、mute が Pass する。
- [x] Windows 11で画面 + micのprepare、限定公開開始、mute / unmute、停止を確認する。
- [x] Windows 11で画面 + camera overlayなしのprepare、preview、限定公開配信を確認する。
- [x] Windows 11で停止後の元scene復帰を確認する。利用者変更時の非復帰は自動testのみ。
- [x] 配信中の映像構成ボタンが無効で、画像差し替えと停止は動作する。
- [ ] 配信中の video disable 要求が scene を変えず、停止後に v2 構成へ戻る。
- [x] preview revision が古い状態で開始できない。
- [x] macOS / OBS 33 / window + mic で prepare、開始、30分超、mute、停止、元scene復帰が Pass する。

## 8. Phase 4: 障害、実機、受け入れ

### 8.1 障害注入

- [ ] WebSocket 切断、無応答、認証要求を注入する。
- [ ] OBS 再起動、input UUID 消失、scene item 削除を注入する。
- [x] camera source 消失、source kind 不一致、display / window source 消失を fake transport へ注入し、`NeedsAttention`、scene不変、開始不可を確認する。game capture失敗の実機注入は未実施。
- [x] `CAPTURE_PERMISSION_REQUIRED`をcamera / display / windowへ fake transport で注入し、`NeedsAttention`、scene不変、開始不可を確認する。実OS権限ダイアログの拒否操作と OBS dialog 疑いの追加実機注入は未実施。
- [x] 2段階のfake OBS groupを注入し、nested group内の移設対象とwrapper循環を再帰検出する。拒否時のOBS変更0件と開始不可を確認した。実OBSのgroup応答は未実施。
- [x] settings 書込失敗、読み戻し不一致、rollback 失敗をfake transportで注入し、未採用、旧設定復元、`PREPARE_ROLLBACK_FAILED / Uncertain`を確認する。
- [x] preview取得後のrollback失敗をfake transportで注入し、`PREPARE_ROLLBACK_FAILED / Uncertain`、apply/composition journal保持、開始不可を確認した。settings書込失敗と読み戻し不一致は未実施。
- [ ] scene 移設後の config save 失敗、画像 `sceneName` 復元失敗を注入する。
- [x] prepareのpreview capture失敗をfake transportへ注入し、wrapper rollback、`VIDEO_PREVIEW_FAILED / NeedsPreview`、開始不可、復旧後の再prepareを確認した。古いpreview revisionでもscene切替前に`PREVIEW_REQUIRED`で開始不可となることを確認した。
- [ ] journal 書込失敗、disk full、config save 失敗を注入する。
- [x] 未採用staged inputの5分失効時cleanupとjournal reconcileをfake transportで注入し、UUID一致削除とjournal空化を確認した。削除失敗時はentryを保持して次回再試行し、設定へ採用済みのUUIDはadopted記録に依存せず保持できることも確認した。実プロセス終了後の残存入力は未試験。
- [ ] 配信中 scene 変更、外部 stream 開始、外部 stream 停止を注入する。
- [ ] 配信中の video disable 要求と停止後の v2 構成復帰失敗を注入する。
- [ ] 各障害で `OBS を表示` が残り、成功を捏造しないことを確認する。

### 8.2 回帰

- [x] v2 の Rust unit / integration test をすべて実行する。
- [x] 既存 JS / reducer / docs test をすべて実行する。
- [x] `studio.enabled=false` のロールバックを実行する。
- [x] `studio.video.enabled=false` で配信を止めないことを実行する。
- [ ] コメント、NG、スーパーチャット、リプレイ、画像履歴、診断を実行する。
- [ ] macOS 12〜12.4、Windows 10、OBS 28 / 30 の既存機能を確認する。

### 8.3 実機マトリクス

- [ ] macOS 12.5 以降 / OBS 31 / camera
- [ ] macOS 12.5 以降 / OBS 33 / camera
- [ ] macOS 12.5 以降 / OBS 31 / display または window
- [x] macOS 12.5 以降 / OBS 33 / display
- [x] macOS 12.5 以降 / OBS 33 / window
- [ ] Windows 11 / OBS 31 / camera
- [ ] Windows 11 / OBS 33 / camera
- [ ] Windows 11 / OBS 31 / display、window、game
- [ ] Windows 11 / OBS 33 / display、window、game
- [ ] Windows 11 8 GB / 720p30
- [ ] Windows 11 8 GB / 1080p30

macOS 27.0.1 / OBS 33.0.3ではcameraとdisplayの実映像、windowとdisplayのprepare、
非黒preview、wrapper cleanup、NicoFlow / OBS再起動後の再選択とreconcile、
管理マイクの実入力とmute、所有OBSの連動終了、video / Studio無効化までPassした。
最終候補でも所有OBSの再起動後約5秒で再接続し、UUIDとwrapper itemを再照合した。
NicoFlow通常終了では所有OBSだけが終了し、同じ隔離設定での再起動後に接続、
再prepare、非黒previewが復旧した。
管理対象映像を一時非表示にした全面黒frameは`VIDEO_PREVIEW_BLACK`で拒否し、
`NeedsAttention`、配信開始0件へ落ちることを自動テストと実機で確認した。
対象復旧後のプレビュー更新で非黒frameと開始可能状態が戻ることも確認した。
独立した視聴者側でも限定公開映像、ライブ進行、コメント、配信中の画像差し替えを
確認した。実音声波形、録画によるA/V同期、一部の障害注入は未完了である。画像20回の
実差し替えは最終候補でPassした。

### 8.4 限定公開配信

- [x] 事前に限定公開、30分、mic mute、画像差し替え、OBS再起動の可能性を承認する。
- [ ] 30 分以上の camera 経路を実施する。
- [x] 30 分以上の画面または game 経路を実施する。
- [x] 30 分以上の macOS window 経路を実施する。
- [x] 配信中に mic mute / unmute を複数回行う。
- [x] 画像差し替えを 20 回以上行う。
- [x] 視聴者側で限定公開映像、ライブ進行、コメント、画像差し替えを確認する。
- [ ] 視聴者側で実音声波形と録画による A/V 同期を確認する。
- [x] 限定公開は30分24秒継続し、輻輳最大0.0476、skip 461 / 54,955、再接続0で、
  継続的なskip増加がないことを確認する。
- [x] 修正後最終候補でも画面経路を30分59秒継続し、輻輳0、skip 12 / 55,847、
  再接続0、停止時`streamActive=false`を確認する。
- [x] 重複入力を mute し、管理マイクだけが非 mute であることを確認する。
- [ ] 独立した視聴者側録画で A/V 同期と実音声を確認する。
- [x] state testで利用者scene変更時にOBSを書き戻さず`NeedsAttention`とし、停止後cleanupでも利用者sceneを維持する。実配信中の手動変更は未実施。
- [x] 停止後の元 scene 復帰を確認する。
- [x] stream key、password、token、window 名、device 名、path が漏れない。

### 8.5 品質チェック

- [x] `cd src-tauri && cargo fmt --all --check`
- [x] `cd src-tauri && cargo check --all-targets`
- [x] `cd src-tauri && cargo test`
- [x] `cd src-tauri && cargo clippy --all-targets -- -D warnings`
- [x] `node --test overlay/*.test.js scripts/*.test.mjs web/*.test.mjs`
- [x] `node scripts/verify-docs.mjs`
- [x] アプリデータを指定した `node scripts/verify-docs.mjs`
- [x] `git diff --check`
- [x] secret sentinel scan
- [x] Markdown relative link check
- [x] macOS app bundle build
- [x] Windows package build（app / NSISを2026-12-13に生成）
- [x] macOS release app / DMGを再生成し、サイズ、SHA-256、DMG checksum、ad-hoc署名状態を記録

### 8.6 終了条件

- [x] 全 Must 要件が Pass、または未実施理由付き Blocked として記録される。
- [x] Blocked を Pass と表現していない。
- [x] 受入記録、テスト計画、実装計画、詳細設計が実装と一致する。
- [x] 実装と設計が異なる箇所に理由、影響、代替案が記録される。
- [x] リリース可否と次に行う作業を日本語で報告する。
- [x] ユーザーの明示依頼なしに commit / push していない。

## 9. 変更対象ファイル

| ファイル / 領域 | 想定変更 |
|---|---|
| `src-tauri/src/config.rs` | version 3、video config、migration、validation |
| `src-tauri/src/studio/types.rs` | Video snapshot、capability、operation、error metadata |
| `src-tauri/src/studio/controller.rs` | video controller 接続、start gate、scene restore |
| `src-tauri/src/studio/video/*` | 新規 video source / scene / transaction 実装 |
| `src-tauri/src/studio/obs_image_transport.rs` | 外部契約維持、必要な共通境界 |
| `src-tauri/src/studio/obws_image_transport.rs` | RPC 共通化、video adapter 接続点 |
| `src-tauri/src/output/obs.rs` | comment source 作成と scene 配置の分離 |
| `src-tauri/src/commands.rs` | video IPC |
| `src-tauri/src/app.rs` | Capability probe、video 初期化、overlay composition |
| `src-tauri/src/state.rs` | 共有 service の組み立て |
| `src-tauri/Cargo.toml` / `Cargo.lock` | 必要な obws feature のみ |
| `web/index.html` | video UI |
| `web/app.js` | command、preview、状態表示 |
| `web/studio_state.js` | video reducer / selector |
| `web/*.test.mjs` | UI reducer test |
| `docs/OBS_VIDEO_STREAMING*.md` | 要件、設計、計画、結果 |
| `docs/TOS.md`, `OBS.md`, `LIVE_SETUP.md`, `TROUBLESHOOTING.md` | 同意、操作、復旧 |

## 10. テスト前に必要な承認

次の操作は、目的と影響を説明して事前承認を得る。

- カメラ、画面、マイクの取得
- OBS の再起動
- 実際の配信開始
- アプリ終了と所有 OBS の連動終了
- OBS scene / source の移設を伴う実機確認

承認なしで行えるのは、mock、unit、contract、設定 fixture、静的検査だけとする。

## 11. リスクと延期条件

| リスク | 対応 | 延期条件 |
|---|---|---|
| OS / OBS で property が異なる | adapter 分離、Phase 0 実測 | 対象 OS の Must 経路が成立しない |
| UUID API が不足 | video を unsupported にする | 代替の安全な追跡がない |
| base scene の入れ子衝突 | 自動変更せず NeedsAttention | 安全な検出・復旧ができない |
| 8 GB で性能不足 | 720p30、manual preview | 30分配信で継続 drop |
| 権限 dialog を自動化できない | OBS を表示 | ユーザー操作で復旧できない |
| v2 回帰 | video disabled gate、既存 test 維持 | v2 Must が1件でも Fail |
| live scene 復帰 | 元 scene journal、利用者変更を尊重 | 元 scene を誤って上書きする |

## 12. リリース判定

リリース可:

- 必須品質チェックが Pass
- macOS / Windows の Must 経路が Pass
- 30 分限定公開配信が Pass
- v2 回帰、無効化、秘密情報検査が Pass

条件付きリリース:

- 対象 OS の一部だけが Blocked
- その OS で v3 動画 UI を明示的に unsupported とし、v2 機能は Pass
- 利用者向け文書に制限と復旧方法を明記

リリース不可:

- 管理対象外 scene / source / audio を変更する
- 秘密情報が漏れる
- 配信停止または継続 drop を説明できない
- rollback 失敗時に成功表示する
- v2 回帰が Fail

現時点は **Partial Pass / Incomplete** である。品質ゲート、macOSのcamera /
display / window経路、管理マイク、OBS/NicoFlow再起動、限定公開30分超はPassした。
独立した視聴者側A/V同期と一部の障害注入が未完了のため、
第3版全体をリリース可とは判定しない。Windows 11 / OBS 33.0.3は画面・ウィンドウ、
mute、preview、OBS再起動、動画無効化、Studio無効化がPassした。限定公開配信は
初回に18分33秒・独立視聴・実コメント・画像差し替え20回を確認し、
初回1080p / 10 Mbpsの品質警告と停止確認4秒超過を検出した。720p / 6 Mbpsと
12秒停止確認へ修正したrelease appの新規配信枠では32分00秒・`Excellent`・drop 0、
独立視聴720p、失敗通知なしの停止、元scene復帰を確認した。
camera/game実映像、制御された実音声とA/V同期、8 GB性能、OBS 31、正常終了連動は
BlockedのPartial Passである。

2026-12-13のmacOS再検証は、staged input kind不一致と設定参照が消えた採用済み
source cleanupの修正、回帰test 3件、display / window障害回帰test 2件、
開始直前preflightのsnapshot遷移修正と回帰test 2件、コメントアクセス分類と
初期コメント取り込みの回帰test 3件、`timestampUsec`変換の回帰test 2件、
Rust 267件、Node 86件、release app / DMG、
所有OBS復旧、OBS再起動、wrapper重複防止、video / Studio無効化、
display / window再選択と非黒previewをPassした。先行限定公開配信は30分25秒、
drop 0、画像差し替え20回、停止12秒待機、元scene復帰をPassした。公開YouTube Liveでは
`受信64 / 送信53 / フィルタ11`を確認した。
最終DMGの限定公開配信は30分18秒、drop 0、再接続0、画像差し替え2回で継続し、
実コメント`MM`の受信とログアウト視聴者での映像・チャット表示をPassした。
停止後は元scene、Studio`データなし`、encoder切断を確認した。
今回の実機は入力可能なcamera / audioが0件で、実camera preview、実音声・A-Vが
Blockedのため、macOS受け入れは**In Progress / Incomplete** とした。

## 13. 次に行う作業

1. camera / audio入力を用意し、今回Blockedの実camera preview、実音声、A-Vを再試験する。
2. fake transportで確認済みのcamera / display / window対象消失・権限要求以外に、
   実OS権限ダイアログの拒否と実OBSでの管理対象削除を安全に再現し、
   NeedsAttentionと`OBS を表示`による復旧を確認する。
3. 独立した視聴者側録画で映像、実音声、A/V同期、二重音声を確認する。
4. Windows物理カメラ、ゲームhook対象、制御可能な実発話とA/V同期、OBS 31、8 GB実機、
   正常終了連動を用意してBlocked項目を再開する。
5. 未commit差分をレビューし、ユーザーの明示依頼後にcommit / pushする。
