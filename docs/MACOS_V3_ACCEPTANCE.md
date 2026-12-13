# NicoFlow 第3版 macOS 実機受け入れ記録

| 項目 | 内容 |
|---|---|
| 実施日 | 2026-12-13 |
| 判定 | In Progress / Incomplete（実配信はPartial Pass） |
| OS | macOS 27.0.1 arm64 |
| OBS | OBS Studio 33.0.3 |
| obs-websocket | OBS 33.0.3 同梱の 5.7.6 を前提に接続確認 |
| 開始 HEAD | `c958ef46be75fdf7b27389f46878d8747c866be8c9bd24745c9fe4cfeb3fea1c` |
| 検証 HEAD | 開始 HEAD + 未commitの `controller.rs` / `innertube.rs` 修正 + 本記録 |
| 実配信 | 限定公開 30分18秒（`UEGDurnfCAk`）。映像・画像差し替え・限定公開チャット・ログアウト視聴はPass、実音声とA/VはBlocked |

## 1. 作業ツリー

開始時と現在のブランチは
`codex/obs-video-streaming-v3...origin/codex/obs-video-streaming-v3`。
commit / push は行っていない。

今回の変更:

- `src-tauri/src/studio/video/controller.rs`
  - staged input の再利用条件へ input kind の一致を追加した。
  - purpose 変更時に設定から未参照の旧 kind source を削除してから正しい kind を作る。
  - cleanup / journal 判定を `adopted` flag ではなく現在の設定参照へ統一した。
  - 開始直前 `verify_prepared` 失敗時のsnapshot遷移を修正し、previewを失効させる。
  - `staged_input_kind_mismatch_is_replaced_without_leaking_old_input` を追加した。
  - `adopted_staged_input_is_removed_after_configuration_reference_is_cleared` を追加した。
  - `adopted_unconfigured_staged_input_remains_journaled_for_reconcile` を追加した。
- `src-tauri/src/studio/video/transport.rs`
  - 回帰試験で既存scene itemを削除できるmock操作を追加した。
- `src-tauri/src/source/innertube.rs`
  - YouTubeが拒否する古いUser-Agentを`Chrome/159`へ更新した。
  - アクセス拒否HTMLを`Parse`ではなく`LoginRequired`へ分類した。
  - 初期チャット応答の既存コメントを一度だけ取り込むよう修正した。
  - アクセスエラー分類2件と初期コメント取り込み1件の回帰testを追加した。
- `src-tauri/src/source/parse.rs`
  - YouTubeの`timestampUsec`を初期チャットの履歴時刻として`received_at`へ設定した。
  - string / number双方の`timestampUsec`を受理し、欠落時だけ現在時刻へfallbackする。
  - 履歴時刻変換の回帰test 2件を追加した。
- `docs/MACOS_V3_ACCEPTANCE.md`
  - 今回の実行結果で更新した。
- `PROGRESS.md`、`STATE.md`、引き継ぎ文書、要件・設計・実装計画・テスト計画
  - 先行結果と最終DMG 30分18秒結果を分離して更新した。

## 2. 検出した不具合と修正

画面・ウィンドウからカメラへ purpose を切り替えた際、未採用の
`screen_capture` staged input が期限内なので再利用され、カメラの target 探索に
誤用される経路があった。`VideoController::ensure_staged` は staged source の
`kind` が現在の adapter と一致する場合だけ再利用し、不一致または期限切れの
未採用 source を削除してから正しい source を作るよう修正した。

修正後の selection journal は、primary が `macos-avcapture`、microphone が
`coreaudio_input_capture` となり、旧 kind の source は残らなかった。

追加監査では、source が採用済みになった後も purpose 変更で設定参照だけが消えると、
cleanup が `adopted=true` を根拠に source を保持し、OBS に管理外 input が残り得た。
`primary / camera_overlay / microphone` の現在設定を正として、設定から未参照なら
採用済みでも削除するよう修正した。`save_selection_journal(false)` も未参照 entry を
journal へ残し、OBS 照会または削除に失敗した場合は次回 reconcile で再試行する。
staged inputの回帰テスト3件に、display / windowの対象消失・権限要求を
fake transportで確認する回帰テスト2件を追加した。さらに開始直前の
`verify_prepared` 失敗時にsnapshotが`Prepared`のまま残り得る不具合を修正し、
prepare後のsource消失とwrapper item消失を確認する回帰テスト2件を追加した。
修正後は失敗phase、`Failed` operation、preview失効、safe messageへ遷移し、
`SOURCE_MISSING`は`NeedsAttention`となって開始を拒否する。

コメント取得では、固定していた`Chrome/142` User-AgentをYouTubeが古いブラウザとして
拒否し、エラーHTMLを`コメント取得の形式を解析できませんでした`と誤表示していた。
User-Agentを`Chrome/159`へ更新し、`チャットをご利用いただけません`、
`この動画は再生できません`、`Something went wrong`を`LoginRequired`として分類した。
さらに、YouTubeの初期チャット応答には既存コメントが含まれるにもかかわらず、
旧実装は継続トークンだけを保存して初期コメントを捨てていた。初回resolve時だけ
初期actionを送信し、再接続時は同じbacklogを再送しないよう修正した。

初期action取り込み後の実機確認では`受信64 / 送信14 / フィルタ50`となり、
履歴コメントの大半が24秒の連投抑制で落ちた。`received_at`がすべて解析時刻に
なっていたため、YouTubeが返す`timestampUsec`をミリ秒へ変換し、履歴本来の時刻で
連投抑制を評価するよう修正した。field欠落時だけ現在時刻へfallbackする。

## 3. 自動検証

| 検証 | 結果 |
|---|---|
| `cargo fmt --all --check` | Pass |
| `cargo check --all-targets` | Pass |
| `cargo test` | Pass: 267 passed、0 failed、0 ignored |
| `cargo clippy --all-targets -- -D warnings` | Pass |
| `node --test overlay/*.test.js scripts/*.test.mjs web/*.test.mjs` | Pass: 86 passed、0 failed |
| `node scripts/verify-docs.mjs` | Pass: 34 Markdown、相対リンクあり、secret sentinel 0件 |
| `git diff --check` | Pass |

Windowsの `242 passed / 1 ignored` や過去のmacOS件数を今回の結果へ流用していない。

## 4. macOSビルド

修正後のソースから release app と DMG を生成した。

- `src-tauri/target/release/bundle/macos/NicoFlow.app/Contents/MacOS/nicoflow`
  - 24,905,712 bytes
  - SHA-256:
    `5f1bc676498dedb47acb446595577bd529e09ffed004f7b999322f3ed4aa401b`
- `src-tauri/target/release/bundle/dmg/NicoFlow_0.1.0_aarch64.dmg`
  - 7,306,932 bytes
  - SHA-256:
    `8003892a988fcc4bd9e774eb5dad9eca5d115e1c8cfec0d71d621758b8ab9878`
  - `hdiutil verify`: VALID

DMGを読み取り専用でマウントし、内包する
`NicoFlow.app/Contents/MacOS/nicoflow`が24,905,712 bytes、SHA-256
`5f1bc676498dedb47acb446595577bd529e09ffed004f7b999322f3ed4aa401b`
であることを確認し、release binaryと一致した。

署名状態:

- arm64、ad-hoc / linker-signed
- TeamIdentifier なし
- `codesign --verify --deep --strict`: Fail
- `spctl -a -vv -t exec`: Fail
- 公証チケットなし

正式署名・公証済みとは扱わない。WindowsのNSIS成果物もmacOS成果物へ流用していない。

## 5. 実機結果

### 5.1 所有OBSの起動・表示・終了

修正前のrelease候補では NicoFlow PID `1598` から OBS PID `1611` が起動し、
obs-websocket 接続、管理setup scene、`OBS を表示` を確認した。通常の `Cmd+Q` で
NicoFlowと所有OBSの双方が終了した。

修正後releaseでは NicoFlow PID `3231` から所有OBSが起動し、管理setup sceneを
作成して接続した。所有OBSをOBSメニューの `Quit OBS` で終了した後、NicoFlowは
`再接続中` と `OBS を表示` を表示した。`OBS を表示` で OBS PID `3589` が起動し、
約数秒で `接続済み / シーン: NicoFlow Setup - 618FE5` へ復旧した。
配信状態は再起動前後とも `待機中 / 00:00:00` で、自動再開しなかった。

再起動後のOBS scene collectionでは `NicoFlow Studio - 89B1E3` が1件だけ存在し、
wrapper itemは次の4件だった。

- `NicoFlow Setup - 819C3D`
- `NicoFlow Window - 12D51A`
- `NicoFlow Image - 画像 1`
- `NicoFlow`

wrapper scene、base scene、画像、コメントの重複作成は確認されなかった。

### 5.2 video / Studio 無効化

配信停止中の `動画配信` を off にすると、NicoFlowは接続済みのまま
`動画配信は無効です。` へ遷移した。composition journal は消去され、画像と
コメントはbase scene `NicoFlow Setup - 819C3D` に戻った。OBSは継続した。

続けて `OBS Hidden Studio` を off にしてもOBS PID `3589` は稼働を継続し、
ストリーム表示は `00:00:00`、OBSの操作ボタンは `配信開始` のままだった。
この確認時点では安全側として `video.enabled=false`、`studio.enabled=false` に戻した。

### 5.3 最新release起動確認

最終DMGから復元したrelease appを2026-12-13に起動し、NicoFlow PID `30254`、
所有OBS PID `30264`で実配信を行った。配信停止後はNicoFlowが
`待機中 / 00:00:00`、OBSが`配信開始 / 00:00:00`へ戻り、元のscene
`NicoFlow Setup - 04D2BE`が復元された。

確認後はNicoFlowメニューの `Quit NicoFlow` で通常終了した。既知PIDの
NicoFlow / OBSプロセスが残っていないことを`ps`と`pgrep`で確認し、検証用DMGも
デタッチした。旧候補のPID `8831`はStudio無効起動だけの履歴であり、今回の最終実配信の
PIDとして扱わない。

### 5.4 display / window 再検証

OBS UIで画面sourceを作成・選択し、NicoFlowへ採用した。display経路は
`準備済み / プレビュー確認済み` まで進み、画像・コメントを含む非黒の合成previewを
確認した。prepared状態から動画をoffにして安全側へ戻し、再度onにして同じ経路を
継続できることも確認した。

続いて同じsourceの方式を `ウィンドウキャプチャ` に変更し、targetに「ターミナル」を
選択した。window経路でも `準備済み / プレビュー確認済み` となり、非黒previewを
確認した。OBS scene collectionのwrapperは `NicoFlow Studio - 89B1E3` が1件だけで、
wrapper itemは4件だった。program sceneはOBS scene JSON上で
`NicoFlow Setup - 618FE5` のままだった。

この時点のNicoFlow PIDは `5621`、所有OBS PIDは `5636`。persisted selectionは
purpose `window`、primary UUID
`3189d432-7dc8-44ba-83cd-2055d374e09c`、kind `window`、
表示名 `NicoFlow Screen - 1F8D6B` だった。window確認後は動画off、Studio offの順に
実行し、OBSとNicoFlowを継続したまま `video.enabled=false`、
`studio.enabled=false` の安全側へ戻した。

確認後、NicoFlowメニューの `Quit NicoFlow` で通常終了した。所有OBSも連動終了し、
`ps` でNicoFlow / OBS本体のプロセス残存がないことを確認した。
これらは最新コメント時刻修正より前の候補のPIDであり、最新releaseの終了確認には
読み替えない。

### 5.5 限定公開配信とコメント

利用者の明示承認を得て、画面 + 画像 + コメントの限定公開配信を先行して`30分25秒`
実施した。
NicoFlowの実測は約`6,171 kbps`、drop `0`で、配信中の画像差し替え`20回`により
streamの再開始・停止は発生しなかった。停止は1回で失敗通知なし、
待機中`00:00:00`、OBSの`配信開始`、元sceneへの復帰を確認した。
YouTube Studioは`オフライン / ストリームが終了しました`となり、配信中は
`ストリームは健全です / 非常に良い`が記録されていた。停止12秒待機は実機でPassした。

YouTube Studioへ`NicoFlow 配信テスト 2026-12-13`を投稿し、Studioのチャットと
チャット合計3件への反映を確認した。一方、今回の限定公開枠はログアウトした視聴者と
NicoFlowの未認証HTTP取得へ`この動画は再生できません`を返した。NicoFlowはログイン、
Cookie、OAuthを使用しないため、この枠のコメント受信と独立視聴はBlockedとする。
表示は`この配信のチャットを読み取れません。`となり、解析失敗へ誤分類されないことを
実機で確認した。

その後、最新DMGから別の限定公開枠
`NicoFlow 30分コメントテスト 2026-12-13`（`UEGDurnfCAk`）を開始し、`30分18秒`
継続した。NicoFlowは約`6,171 kbps`、drop `0`、再接続`0`で、配信中の画像差し替え
`2回`でもタイマー初期化やstream再開始はなかった。YouTube Studioの品質表示は
`非常に良い`だった。

YouTubeへ実際に`MM`を投稿し、作者`@GL-Kageyama`として限定公開チャットに表示された。
NicoFlowはこれを受信し、`受信1 / 送信1 / フィルタ0 / OBS表示1`、初回表示遅延
`6.5秒`となった。ログアウトした独立ブラウザでも限定公開バッジ、進行中の映像、
ライブ時計、チャットパネル、実コメントを確認した。これにより、先行枠でBlockedだった
限定公開映像・チャット取得は解消した。

停止後はNicoFlow`待機中 / 00:00:00`、OBS`配信開始 / 00:00:00`、元のscene
`NicoFlow Setup - 04D2BE`を確認した。YouTube Studioは`データなし`となり、
encoder切断を確認した。実音声とA/V同期は音声入力がないため未確認のままBlockedとする。

コメント取得の機能確認は、チャットが有効な公開YouTube Liveで実施した。初期actionを
取り込む修正直後は`受信64 / 送信14 / フィルタ50`で、履歴がすべて接続時刻として
扱われて連投抑制が誤適用された。`timestampUsec`を履歴時刻へ変換する修正後の
最新releaseでは`受信64 / 送信53 / フィルタ11`となり、既存コメントを本来の時刻差で
評価することを確認した。確認後は`Quit NicoFlow`で終了し、NicoFlow / OBSの
プロセス残存がないことを確認した。

### 5.6 入力候補とBlocked

今回のセッションでは次のコマンドが入力機器を返さなかった。

```text
system_profiler SPCameraDataType -json
system_profiler SPAudioDataType -json
```

そのため、今回の実行では実カメラ、実マイク、mute/unmute、二重音声、
実音声出力、視聴者側A/V同期を再検証できていない。

display / windowは前述の通り今回の実行でPassした。過去のmacOS記録にあるcamera /
microphone / 30分超配信のPassは履歴として維持するが、今回の再検証Passには
読み替えない。

## 6. Pass / Fail / Blocked / Deferred

| ID | 判定 | 内容 |
|---|---|---|
| MAC-ENV-01 | Pass | macOS 27.0.1 arm64、OBS 33.0.3、obs-websocket接続 |
| MAC-AUDIT-01 | Pass（コード） | Windows固有adapter差分がmacOS kindを変更しない |
| MAC-AUTO-01 | Pass | Rust 267、Node 86、fmt / check / clippy / docs / secret / diff |
| MAC-BUILD-01 | Pass（未署名） | release app / DMG生成、DMG checksum VALID |
| MAC-LATEST-RELEASE-01 | Pass | 最終DMGからappを復元し、NicoFlow PID `30254` / OBS PID `30264`で実配信。`Quit NicoFlow`後のプロセス残存0、DMGデタッチを確認 |
| MAC-STAGED-KIND-01 | Pass（automated + runtime journal） | purpose変更時のstaged input kind不一致と、設定参照が消えた採用済みsource cleanupを修正し、回帰test 3件を追加 |
| MAC-OWNED-OBS-01 | Pass | 所有OBSの起動、非表示、`OBS を表示`、接続復旧 |
| MAC-OWNED-EXIT-01 | Pass | 通常 `Cmd+Q` でNicoFlowと所有OBSが連動終了 |
| MAC-FINAL-EXIT-01 | Pass | 最終NicoFlow PID `30254` / OBS PID `30264`を`Quit NicoFlow`で通常終了。`ps` / `pgrep`で残存0、元scene `NicoFlow Setup - 04D2BE`、検証用DMGデタッチを確認 |
| MAC-OBS-RESTART-01 | Pass | 停止中のOBS終了、新PID起動、再接続、wrapper重複なし、自動配信開始なし |
| MAC-VIDEO-DISABLE-01 | Pass | 配信停止中の動画無効化でOBS接続維持、画像・コメントをbase sceneへ復帰 |
| MAC-STUDIO-DISABLE-01 | Pass | Studio無効化後もOBS稼働、配信 `00:00:00` を維持 |
| MAC-DISPLAY-PREVIEW-01 | Pass | OBS UIで確定したdisplay sourceを採用し、prepare、非黒の合成previewを確認 |
| MAC-WINDOW-PREVIEW-01 | Pass | 同sourceをwindow方式へ変更し、prepare、非黒previewを確認。wrapper itemは4件で重複なし |
| MAC-DISPLAY-WINDOW-FAILURE-01 | Pass（automated） | display / window双方でsource消失と`CAPTURE_PERMISSION_REQUIRED`を注入し、`NeedsAttention`、scene不変、開始不可を確認 |
| MAC-PREPARE-PREFLIGHT-01 | Pass（automated） | prepare後のsource消失とwrapper item消失で開始直前preflightが失敗し、`NeedsAttention`、preview失効、safe message、program scene不変、開始不可となることを確認 |
| MAC-CAMERA-PREVIEW-01 | Blocked | 実カメラがないため、今回の実行では非黒camera previewを未再試験 |
| MAC-CAMERA-OVERLAY-01 | Blocked | 実カメラが必要 |
| MAC-AUDIO-01 | Blocked | 入力可能な音声デバイス0件。実マイク、mute、二重音声、A/V未再試験 |
| MAC-STOP-12SEC-01 | Pass | 限定公開配信の停止1回で失敗通知なし、待機中`00:00:00`、OBS`配信開始`、元scene復帰を12秒以内に確認 |
| MAC-LIVE-01 | Partial Pass | 最終限定公開枠を30分18秒、約`6,171 kbps`、drop `0`、再接続`0`、画像差し替え2回、stream再開始・停止なしで実施。品質`非常に良い` |
| MAC-LIVE-VIEWER-01 | Pass（映像・ライブ・チャット） | ログアウトした独立ブラウザで限定公開バッジ、進行中の映像、ライブ時計、チャットパネル、実コメントを確認。実音声・A/Vは別項目でBlocked |
| MAC-LIVE-CHAT-PUBLIC-01 | Pass | 公開YouTube Liveで初期履歴を受信。時刻修正前の`受信64 / 送信14 / フィルタ50`から、`timestampUsec`修正後は`受信64 / 送信53 / フィルタ11` |
| MAC-LIVE-CHAT-LIMITED-01 | Pass | 最終限定公開枠へ`MM`を投稿し、NicoFlowで`受信1 / 送信1 / フィルタ0 / OBS表示1`、初回表示遅延`6.5秒`を確認 |
| MAC-LIVE-AV-01 | Blocked | 利用可能な音声入力がなく、制御した実発話、二重音声、独立視聴者側の実音声、A/V同期を最終配信で確認できていない |
| MAC-LOGIN-ERROR-01 | Pass | 限定公開のアクセス拒否を`LoginRequired`として表示し、`コメント取得の形式を解析できませんでした`と誤表示しないことを実機・回帰testで確認 |
| MAC-SIGN-01 | Blocked | 正式署名・公証資格情報なし |

## 7. 過去結果との境界

過去のmacOS 2026-12-12記録には、camera、display、window、管理microphone、
mute、非黒preview、wrapper rollback、OBS / NicoFlow再起動、UUID reconcile、
限定公開30分超、画像20回差し替えのPassがある。これらは履歴として有効だが、
今回の入力機器なしの結果へ流用しない。先行30分25秒枠の未認証アクセス制限は履歴として
残し、最終30分18秒枠で限定公開映像・チャットのログアウト確認を追加した。実音声と
A/V同期のBlockedは、過去結果では解消しない。

## 8. 再開条件

1. 実カメラと入力可能な音声デバイスを接続し、TCC権限を確認する。
2. 制御可能な発話と独立した視聴・録音環境を用意し、mute / unmute、二重音声、
   A/V同期を確認する。
3. 公開配信で既存コメント取り込み、新着コメント、画像差し替え、実音声、A/V同期を確認する。
4. 正式署名・公証が必要ならApple Developer資格情報を用意する。

## 9. 現時点の判定

今回の実行では、staged input kind不一致と未参照source cleanup、開始直前preflightの
snapshot遷移、YouTubeアクセスエラー分類、初期コメント取り込み、履歴時刻変換を修正し、Rust 267件、
Node 86件、未署名release app / DMG、最終DMGの実配信、所有OBSの復旧、
OBS再起動、wrapper重複防止、display / windowのprepareと非黒preview、
動画・Studio無効化、30分18秒の限定公開配信、drop 0、再接続0、画像差し替え2回、
停止12秒待機、限定公開コメントの`MM`受信、ログアウト視聴者での映像・チャット確認、
公開Liveの`受信64 / 送信53 / フィルタ11`を確認した。

一方、実カメラ、実マイク、実音声、A/V同期は未確認である。したがって第3版macOS受け入れは
**In Progress / Incomplete** とし、リリース可能とは判定しない。
