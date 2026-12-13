# NicoFlow 第3版 Windows 11 実機受け入れ記録

| 項目 | 内容 |
|---|---|
| 実施日 | 2026-12-13 |
| 判定 | Partial Pass / Incomplete |
| OS | Windows 11 Home 22631 x64 |
| WebView2 | 159.0.4402.55 |
| ハードウェア | NEC PC-VKT16XZG2、物理メモリ 15.90 GB |
| OBS | OBS Studio 33.0.3、obs-websocket 5.7.6、RPC 1 |
| 開始 HEAD | `e44cf589fbca92d6560dc3dfbb415bba76dfbbea73839be8c2db12dea36d6de1` |
| 開始状態 | `codex/obs-video-streaming-v3...origin/codex/obs-video-streaming-v3`、クリーン |
| 検証状態 | 開始 HEAD 上へ未コミット修正を適用した作業ツリー |
| 実配信 | 限定公開を2回、18分33秒と32分00秒実施。後者で720p30 / 6 Mbps、独立視聴、停止・復帰を再確認 |

## 1. 判定要約

Windows 11 / OBS 33.0.3 の画面・ウィンドウ・画像・コメント・WASAPI マイク経路は
実機で Pass した。OBS 再起動後の UUID と wrapper item の再照合、動画無効化後の
v2 構成復帰、Studio 無効化時に OBS と配信を止めない経路も Pass した。

次は未実施または未検証であり、Pass とは扱わない。

- 物理カメラが接続されていないため、Windows camera の実映像と camera overlay は
  Blocked。
- ゲームキャプチャ可能なゲームが無いため、Windows game capture の実映像は
  Blocked。黒画面時の成功捏造防止は自動テストと実 OBS で確認した。
- WASAPI マイクの候補列挙、mute / unmute読み戻し、配信音声の非ゼロbitrateは
  確認した。制御された発話、二重音声、独立視聴者による聴取とA/V同期は Blocked。
- 限定公開配信、独立視聴、実コメント、画像差し替え、30分超の安定性はPass。
  初回1080p / 10 Mbpsの品質警告は、720p / 6 Mbpsの再配信で映像エラーなく解消した。
- 8 GB 環境とOBS 31は Blocked。
- コメント、NG、スーパーチャット、リプレイ、診断の実配信回帰、DPI
  100/125/150/200%、最小幅、キーボード全導線は未実施。
- 配信開始は Pass。NicoFlow 正常終了と所有 OBS 連動終了は実行承認待ちのため Blocked。

## 2. 開始時監査

```text
git status --short --branch
## codex/obs-video-streaming-v3...origin/codex/obs-video-streaming-v3

git rev-parse HEAD
e44cf589fbca92d6560dc3dfbb415bba76dfbbea73839be8c2db12dea36d6de1

git log --oneline -5
e44cf58 fix(studio): harden OBS video lifecycle recovery
653cb78 feat(studio): complete macOS OBS video streaming v3
9af4cbf docs: add Windows 11 beginner guide PDF
724839b docs: recommend 30 fps for Windows OBS
a434650 docs: align current Windows artifact hashes
```

開始時点で未コミット変更、未追跡ファイル、既存差分はなかった。

## 3. Windows 固有 adapter

| 項目 | kind | target property | 実機結果 |
|---|---|---|---|
| Camera | `dshow_input` | `video_device_id` | Pass（kind / catalog / mute）。物理候補0件のため実映像は Blocked |
| Display | `monitor_capture` | `monitor_id` | Pass |
| Window | `window_capture` | `window` | Pass |
| Game | `game_capture` | `window` | kind / catalog / 黒画面拒否 Pass。実ゲーム映像は Blocked |
| Camera overlay | `dshow_input` | `video_device_id` | adapter Pass。実映像は物理カメラ未接続で Blocked |
| Microphone | `wasapi_input_capture` | `device_id` | catalog / mute / unmute Pass。実音声は Blocked |

OBS 33.0.3 の `GetVersion.availableRequests` は必要28 requestをすべて含み、JPEGも
サポートした。

Windows `dshow_input` には macOS camera の `enable_audio` が無い。Managed cameraの
埋め込み音声は source mute と `GetInputMute` 読み戻しで無効化するよう修正した。
`game_capture` はOBS既定の `any_fullscreen` ではなく `capture_mode=window` を明示し、
`capture_audio=false` を設定するよう修正した。

## 4. Phase 0 実機スパイク

### 4.1 Display

- `monitor_capture` target候補: 3件、有効候補2件。
- `monitor_id` 設定後、読み戻し一致。
- 640x360 JPEG成功。
- 平均輝度 124.25、非黒画素あり、輝度範囲 253。
- wrapper program scene切り替え後の取得と元scene復帰 Pass。

### 4.2 Window

- `window_capture` target候補: 3件、有効候補2件。
- `window` 設定後、読み戻し一致。
- 640x360 JPEG成功。
- 平均輝度 35.85、非黒画素あり、輝度範囲 234。

### 4.3 Game

- `game_capture` を `capture_mode=window` で作成。
- target候補: 4件。
- 候補適用後、読み戻し一致。
- この環境の候補はゲームフック対象ではなく、実スクリーンショットは全面黒だった。
- NicoFlowは黒画面を成功扱いせず `GAME_CAPTURE_UNAVAILABLE`、NeedsAttention、
  StartStream不可とする。自動テストで確認済み。

### 4.4 Camera

- `dshow_input` kind作成成功。
- `video_device_id` property取得成功。
- 有効target候補は0件で、物理カメラ未接続と判断した。
- 埋め込み音声用の `enable_audio` はOBS 33.0.3のWindows cameraに存在しないことを
  実機で確認した。

### 4.5 Microphone

- `wasapi_input_capture` kind作成成功。
- `device_id` target候補: 2件、両方有効。
- `SetInputMute` / `GetInputMute` の true / false 読み戻し成功。

### 4.6 OBS再起動

- 配信停止を確認してOBSを通常終了し、再度起動した。
- 再起動後もscene UUID、wrapper内base scene参照UUID、Managed input UUIDが一致。
- 最終再起動はOBS PID `5500` を通常終了し、Studio再有効化で所有OBS PID `6348` を
  起動した。
- 再起動後もscene UUID、Managed input UUID、wrapper itemは一致し重複しなかった。

## 5. NicoFlow実機UI

開始HEADから追加で次の不具合を検出し、修正した。

1. 移設元scene itemを外してからwrapper itemを作ると、OBS 33.0.3で
   `CreateSceneItem` が `ResourceNotFound (600)` になった。
2. 移設後にwrapper item一覧を再取得せず、同じ画像を二重追加して
   `AMBIGUOUS_BASE_SCENE_ITEM` になった。
3. 移設失敗後のrollbackでwrapper sceneを先に削除し、画像入力の最後の参照を
   失っていた。
4. OBS再接続後の既存コメント同期が現在の土台sceneへ追加し、wrapper側と
   二重配置していた。
5. 動画無効化時、再起動後のcomposition journalが空だと画像・コメントを
   土台sceneへ戻さなかった。

修正内容:

- 移設は「wrapper item作成 → transform設定 → 元item削除」の順へ変更。
- 移設後のwrapper item一覧を必ず再取得。
- rollbackは「元item復元 → wrapper item削除 → 作成wrapper削除」の順へ変更。
- 動画有効時、既存コメント同期先を保存済みwrapper sceneへ固定。
- composition journalが無い場合も、設定名・UUID・kindから画像とコメントを
  一意に特定し、土台sceneへ戻す。
- source作成先行により、最後の参照消失による入力削除を防止。

実機Pass:

- Display + WASAPI microphone + 既存画像 + 既存コメントのprepare。
- `準備済み / プレビュー確認済み`、非黒画面プレビュー。
- wrapper item順序: base、primary、image、comment、audio-only microphone。
- 画像履歴差し替え後もprepared状態を維持。
- microphone mute `true`、unmute `false` のOBS読み戻し一致。
- `OBS を表示` でOBS前面復旧。約12秒以内に再接続し、再起動後は
  `プレビュー更新待ち` として自動配信再開を防止。
- 再起動後もManaged input UUIDとwrapper itemが重複せず一致。
- `動画配信=false` で画像・コメントを土台sceneへ戻し、OBSを停止しない。
- `OBS Hidden Studio=false` で接続だけを閉じ、OBSプロセスを維持。

### 5.1 限定公開の実配信

2026-12-13 06:39〜06:58 JSTごろ、既存の限定公開枠を使ってOBS配信を実施した。
ストリームキー、WebSocket password、token、raw target、device / window名は取得・
保存・表示していない。

初回設定は `1920x1080 / 30fps / QuickSync H.264 / 10,000 kbps` だった。

- NicoFlow実配信時間: 18分33秒。
- OBS表示: `配信中`、drop 0、約10.1 Mbps。
- YouTube Studio: `LIVE`、同時視聴者最大2、チャット19件、終了後
  `Offline / Stream Finished`。
- 独立した視聴ページ: 再生中、ミュート解除、音量30%、初期1280x720。
- 実コメント: NicoFlowで受信14件・送信14件・キュー0・ローカルdrop 0。
  テストコメント1件を投稿し、YouTubeチャットとNicoFlowプレビューで受信を確認した。
- 実画像: 配信を止めず履歴操作で20回差し替え、配信セッションとdrop 0を維持した。
- 音声: NicoFlowのmute / unmute、OBSの音量メーター、YouTubeの音声bitrate
  89.89 kbpsを確認した。ミュート中に一時的な `0 kbps` 提案が記録された。
- 終了: NicoFlowで停止後、OBSは配信開始ボタンへ戻り、YouTubeはOffline、
  画像・コメントは元sceneへ復帰した。OBS PID `32340` は維持した。

Failとして検出した点:

- 1080p / 10 Mbpsでは、OBSのdropが0でもYouTube Studioが
  `YouTube is not receiving enough video to maintain smooth streaming` を記録し、
  一時的に `Poor` になった。
- 停止確認の4秒待機を超えてOBSの`outputActive=false`反映が遅れ、
  NicoFlowに一度「配信を停止できませんでした」と表示された。その後OBSと
  YouTubeでは停止済みだった。

修正:

- 停止確認待機を12秒へ延ばし、遅延したOBS停止状態を成功として回収する。
- 遅延停止を再現するfake transportテストを追加した。
- OBS設定を`1280x720 / 30fps / 6,000 kbps`へ下げた。

終了済みYouTubeイベントは同じ枠へ再入信できなかったため、新しい限定公開枠を用意して
修正版を再試験した。

### 5.2 修正版の720p再配信

2026-12-13 07:22〜07:55 JSTごろ、修正版release appと新しい限定公開枠で再配信した。

- 設定: `1280x720 / 30fps / QuickSync H.264 / 6,000 kbps / 音声160 kbps`。
- NicoFlow / YouTube配信時間: 32分00秒。
- OBS: 30.00 FPS、約6.1 Mbps、drop 0、映像生成エラーなし。
- YouTube Studio: `LIVE`、`Excellent`を維持。映像不足エラー0。
  OBSを止める前の最終ヘルスは`Excellent`。
- 独立視聴: 720pを明示選択して1280x720、再生中、ミュート解除、音量30%。
- 音声: OBSの管理マイク、デスクトップ音声、マイクはすべてaudio track 1に割り当てられ、
  OBSメーターも動作した。ただし無音区間ではYouTubeが音声0 kbpsの提案を繰り返した。
  制御された発話と独立視聴者による聴取・A/V同期は未完了。
- 終了: 修正版の`配信終了`を1回押し、失敗通知なしで5秒以内に`待機中`、
  `00:00:00`、`元のシーンへ戻しました`へ遷移した。
- YouTubeは約1分後に`Offline / Stream Finished`、視聴者1、平均視聴32:00。
- OBS PID `18596`は維持し、出力は`配信開始`へ戻った。

YouTubeは6 Mbpsより2,500 kbpsを推奨したが、これは品質警告ではなく帯域提案だった。
映像不足、再接続、drop増加は発生しなかった。

## 6. 自動検証

最終コードで次を実行する。

```text
cd src-tauri
cargo fmt --all --check
cargo check --all-targets
cargo test
cargo clippy --all-targets -- -D warnings
cd ..
node --test overlay/*.test.js scripts/*.test.mjs web/*.test.mjs
node scripts/verify-docs.mjs
git diff --check
```

最終結果:

| 検証 | 結果 |
|---|---|
| `cargo fmt --all --check` | Pass |
| `cargo check --all-targets` | Pass |
| `cargo test` | Pass: 242 passed、0 failed、1 ignored |
| `cargo clippy --all-targets -- -D warnings` | Pass |
| `node --test overlay/*.test.js scripts/*.test.mjs web/*.test.mjs` | Pass: 86 passed |
| `node scripts/verify-docs.mjs` | Pass: 33 Markdown、リンク・secret sentinel 0件 |
| `git diff --check` | Pass |
| Windows x64 build（停止待機修正後） | Pass |
| NSIS build（停止待機修正後） | Pass（`--bundles nsis`） |

生成物:

- `src-tauri/target/release/nicoflow.exe`
  - 21,828,096 bytes
  - SHA-256 `5E75C0BA2A16EE529591E42135491830EA218AAE7BE9E9951196ECAE95AFDC05`
- `src-tauri/target/release/bundle/nsis/NicoFlow_0.1.0_x64-setup.exe`
  - 5,009,635 bytes
  - SHA-256 `5E8A37F7E8B9593C4C02325297ACC36AD4D31768EBCE4A55D17FB0D9BF1390AA`

実機結果と自動テスト結果を混同しない。

通常の`cargo tauri build`はアプリ本体の生成後、既存の`.ico`不足でMSIバンドルだけ
停止した。Windows向け配布対象に合わせ、`cargo tauri build --bundles nsis`で
アプリとNSISを再生成した。

NicoFlowのウィンドウを閉じると仕様どおりタスクトレイへ残った。本セッションでは
通知領域の終了メニューをComputer Useから操作できず、配信とOBS終了後にプロセスを
終了した。ウィンドウの閉じる操作だけではアプリと所有OBSの連動終了を検証できないため、
`WIN-OWNED-EXIT-01`は引き続きBlockedとする。

## 7. Pass / Fail / Blocked / Deferred

| ID | 判定 | 内容 |
|---|---|---|
| WIN-ENV-01 | Pass | Windows 11 22631 x64、OBS 33.0.3、obs-websocket 5.7.6 |
| WIN-API-01 | Pass | 必要28 request、JPEG |
| WIN-DSHOW-01 | Pass（adapter） | `dshow_input` / `video_device_id`、Windows audio mute方式 |
| WIN-CAMERA-01 | Blocked | 物理カメラ候補0件、camera実映像・overlay未実施 |
| WIN-DISPLAY-01 | Pass | monitor catalog、設定読み戻し、非黒preview |
| WIN-WINDOW-01 | Pass | window catalog、設定読み戻し、非黒preview |
| WIN-GAME-01 | Blocked | 実ゲームhook映像の対象なし |
| WIN-GAME-FAIL-01 | Pass | 黒画面を成功扱いせず開始不可 |
| WIN-WASAPI-01 | Pass | device catalog、mute / unmute読み戻し |
| WIN-AUDIO-01 | Partial Pass | mute / unmute、OBSメーター、配信音声89.89 kbps、Track 1割当を確認。無音時0 kbps提案が継続し、実発話・二重音声・視聴者側A/V同期は未検証 |
| WIN-PREP-01 | Pass | 画面 + マイク + 既存画像・コメントのprepare/preview |
| WIN-IMAGE-01 | Pass | prepared状態で画像履歴差し替え |
| WIN-RESTART-01 | Pass | OBS PID 5500→6348、再接続、UUID再照合、重複なし |
| WIN-DISABLE-01 | Pass | 動画無効化後の土台scene復帰、OBS継続 |
| WIN-STUDIO-OFF-01 | Pass | Studio無効化でOBSと配信を停止しない |
| WIN-OWNED-START-01 | Pass | OBS未起動からNicoFlowがOBSを起動し接続 |
| WIN-OWNED-EXIT-01 | Blocked | 実行承認がないためNicoFlow正常終了を未実施 |
| WIN-USER-OBS-01 | Pass（automated/partial） | ユーザー起動OBSをNicoFlow所有として扱わない |
| WIN-LIVE-01 | Pass | 初回18分33秒でコメント19件・画像差し替え20回。修正版の新規限定公開枠で32分00秒、独立視聴720p、drop 0を確認 |
| WIN-LIVE-QUALITY-01 | Pass | 1080p / 10 Mbpsの初回はYouTube品質Poor。720p / 6 Mbpsの再配信は32分間`Excellent`、映像不足0。6 Mbpsは2.5 Mbps推奨より高bitrateという提案のみ |
| WIN-STREAM-STOP-01 | Pass | 修正版で停止1回、失敗通知なし、5秒以内に待機・00:00:00・元scene復帰。その後YouTubeは`Offline / Stream Finished` |
| WIN-PERF-8GB-01 | Blocked | 実機メモリ15.90 GB。8 GB実機なし |
| WIN-OBS31-01 | Blocked | OBS 31未導入 |
| WIN-REGRESSION-UI-01 | Blocked | NG、スパチャ、リプレイ、診断、DPI、全キーボード導線未実施 |

## 8. 再開条件

- Camera: Windows 11から認識される物理カメラを接続し、OBS privacy許可をユーザーが
  確認する。
- Game: `game_capture` でhook可能なゲームを準備する。
- 8 GB: 8 GB Windows 11実機を準備する。
- OBS 31: OBS 31.x x64を隔離環境へ準備する。
- Audio: 制御可能な実発話と録音・独立視聴者による音声聴取・A/V同期を用意する。
- App exit: NicoFlow正常終了と所有OBS連動終了の実行承認を得る。

## 9. リリース判定

Windows 11 / OBS 33.0.3の通常の画面・ウィンドウ経路、安全なロールバック、
限定公開配信、32分の独立視聴、実コメント、画像差し替え、停止後の復帰は成立した。
初回の1080p / 10 Mbps品質警告と4秒停止待機の失敗も、720p / 6 Mbpsと12秒待機へ
修正したrelease appで解消を再確認した。
ただしcamera実映像、game実映像、制御された実発話と視聴者側A/V同期、8 GB性能、
OBS 31、正常終了連動は未完了である。

したがって、第3版全体のリリース可とは判定しない。Windows 11は
**Partial Pass / Incomplete** とし、Blocked項目をPassへ読み替えない。
