# NicoFlow 第3版 macOS 引き継ぎプロンプト

以下をmacOS実機のCodexセッションへ渡す。

```text
NicoFlow 第3版 OBS動画配信対応のWindows 11実機検証を完了した。
同じ作業ブランチをmacOS 12.5以降の実機で再検証し、macOS固有の回帰確認、
必要な修正、テスト、文書更新、受入判定まで進めてください。
計画提示だけで止めず、コード、OBS、NicoFlow、限定公開配信を実際に確認してください。

リポジトリ:
https://github.com/GL-Kageyama/nicoflow.git

ブランチ:
codex/obs-video-streaming-v3

重要:
Windows側の変更は2026-12-13時点で未commitの作業ツリーに含まれる。
GitHub上のブランチだけではWindows側修正が届かないため、開始前に次のいずれかで
同一ソースをmacOSへ渡す。

- 依頼者がWindows変更をcommit / Pushしたブランチ
- `git diff`と未追跡文書を含むpatch
- 同一作業ツリーの安全なコピーまたはアーカイブ

未commit変更をcheckout、reset、stash、削除で破棄しない。
開始時に必ず次を実行して出力を記録する。

git status --short --branch
git rev-parse HEAD
git log --oneline -5

依頼者が明示するまでcommitとPushをしない。

最初に読む文書:
- docs/WINDOWS_11_V3_ACCEPTANCE.md
- docs/MACOS_V3_HANDOFF_PROMPT.md
- PROGRESS.md
- STATE.md
- docs/OBS_VIDEO_STREAMING.md
- docs/OBS_VIDEO_STREAMING_DETAILED_DESIGN.md
- docs/OBS_VIDEO_STREAMING_IMPLEMENTATION_PLAN.md
- docs/OBS_VIDEO_STREAMING_TEST_PLAN.md
- docs/spikes/OBS_VIDEO_STREAMING_SPIKE.md
- docs/OBS_HIDDEN_STUDIO.md
- docs/OBS_HIDDEN_STUDIO_DETAILED_DESIGN.md
- docs/OBS_HIDDEN_STUDIO_IMPLEMENTATION_PLAN.md
- docs/OBS_HIDDEN_STUDIO_TEST_PLAN.md
- docs/TOS.md
- docs/LIVE_SETUP.md
- docs/TROUBLESHOOTING.md

Windows側の開始/検証状態:
- 開始HEAD: e44cf589fbca92d6560dc3dfbb415bba76dfbbea73839be8c2db12dea36d6de1
- 検証は上記HEAD + 未commit変更。
- Windows 11 Home 22631 x64、OBS 33.0.3、obs-websocket 5.7.6。
- Rust: 242 passed / 0 failed / 1 ignored。
- Node: 86 passed。
- cargo fmt / check / clippy -D warnings、docs検証、secret sentinel、
  Markdown相対リンク、git diff --checkはPass。
- Windows app 21,828,096 bytes、SHA-256
  5E75C0BA2A16EE529591E42135491830EA218AAE7BE9E9951196ECAE95AFDC05。
- NSIS 5,009,635 bytes、SHA-256
  5E8A37F7E8B9593C4C02325297ACC36AD4D31768EBC4A55D17FB0D9BF1390AA。

WindowsでPassした主要項目:
- monitor_capture、window_capture、game_capture、dshow_input、
  wasapi_input_captureのWindows adapter差分。
- 画面 + WASAPIマイク + 既存画像 + コメントのprepareと非黒preview。
- OBS 33のwrapper scene移設、transform、rollback、一覧再取得。
- OBS再接続後のwrapper宛コメント同期と二重配置防止。
- OBS再起動後のUUID再照合、動画無効化後のv2構成復帰。
- 限定公開配信を2回、18分33秒と32分00秒実施。
- 2回目は1280x720 / 30fps / 6,000 kbpsで32分00秒、YouTube Excellent、
  drop 0、独立視聴720p、停止後の元scene復帰。
- 初回は実コメント19件、配信中画像差し替え20回を確認。
- 停止反映の4秒超過を検出し、12秒待機と遅延停止回帰testを追加。

Windows側変更の要点:
- Windows cameraのenable_audio非対応をmute + readbackで処理。
- game_captureをcapture_mode=window、capture_audio=falseに固定。
- wrapper itemは作成、transform、元item削除の順に移設。
- 移設後のwrapper item一覧を再取得。
- rollbackは元item復元、wrapper item削除、wrapper scene削除の順。
- 動画有効時のコメント同期先をwrapper sceneへ固定。
- journal欠落時もUUID、kind、設定名からmanaged画像とコメントを復元。
- 配信停止のinactive status確認を12秒まで待つ。

WindowsでBlockedのまま残った項目:
- 物理カメラ未接続によるWindows camera実映像とcamera overlay。
- hook可能なゲームが無いためWindows game_capture実映像。
- 制御された実発話、二重音声、独立視聴者による音声聴取とA/V同期。
- 8 GB Windows実機。
- OBS 31での第3版動画実機。
- NicoFlowのトレイ終了と所有OBS連動終了。
- NG、スーパーチャット、リプレイ、診断、DPI 200%、全キーボード導線。

macOS側の既存結果:
- macOS 27.0.1 / OBS 33.0.3でcamera、display、window、managed microphone、
  mute、preview、wrapper、rollback、OBS/NicoFlow再起動、UUID reconcile、
  v2回帰はPassしている。
- 最終候補の限定公開配信は30分59秒継続し、error 0、再接続0だった。
- 配信中の黒preview検出、NeedsAttention、開始遮断、対象復旧はPassしている。
- source消失、source kind不一致、CAPTURE_PERMISSION_REQUIREDのfake transportと
  UI状態は自動テスト済み。
- 独立した視聴者側の実音声聴取、録画によるA/V同期はBlockedのまま維持する。

macOSで実施すること:

1. Windows差分の監査
- Windows専用分岐がmacOSのadapter、screen_capture、dshow_input相当、
  microphone、scene構成へ影響しないことをコードで確認する。
- shared controllerのwrapper移設順序、コメント同期先、journal fallback、
  停止12秒待機をmacOSでも確認する。
- WindowsのPassをmacOSのPassへ読み替えない。

2. 自動検証
cd src-tauri
cargo fmt --all --check
cargo check --all-targets
cargo test
cargo clippy --all-targets -- -D warnings
cd ..
node --test overlay/*.test.js scripts/*.test.mjs web/*.test.mjs
node scripts/verify-docs.mjs
git diff --check

秘密情報sentinel、Markdown相対リンク、未追跡ファイルも確認する。

3. macOS実機の回帰
- OBS未起動からNicoFlow所有OBSが起動し、接続すること。
- NicoFlow所有OBSだけが非表示になり、「OBS を表示」で復旧すること。
- ユーザー起動OBSを終了、非表示、再起動しないこと。
- camera、display、windowの実映像を非黒previewで確認すること。
- camera overlayの位置、contain中央配置、boundsType=none、
  boundsWidth/boundsHeight未送信を確認すること。
- microphone、mute / unmute、二重音声、A/V同期を実音声で確認すること。
- prepare、preview、開始、停止、元scene復帰を確認すること。
- 配信停止中のOBS再起動、再接続、UUID、wrapper重複なし、
  journal/reconcileを確認すること。
- 配信中の画像差し替えでstream再開始・停止がないこと。
- video.enabled=false後に画像・コメントが元sceneへ戻ること。
- studio.enabled=falseでOBSと配信を止めないこと。
- Windowsで追加した停止12秒待機がmacOSでも成功通知になること。

4. macOS限定公開配信
- ユーザーの明示承認後に限定公開で30分以上配信する。
- 可能なら配信中の画像差し替えを20回以上行う。
- dropの継続増加、映像不足、再接続、secret漏えい、成功表示の捏造がないこと。
- 独立視聴者で実映像、実音声、コメント、画像差し替え、A/V同期を確認する。
- 終了後はNicoFlowが待機・00:00:00、OBSが配信開始へ戻り、
  元sceneへ復帰したことを確認する。
- 独立視聴者による実音声・A/V同期ができない場合はBlockedを維持する。

5. macOSビルド
- release appとDMGを生成し、サイズとSHA-256を記録する。
- 署名・公証の資格情報がない場合は未署名として明記し、署名済みと偽らない。
- WindowsのNSIS成果物をmacOS成果物へ流用しない。

安全条件:
- OBSへlibobsを埋め込まず、別プロセスとして制御する。
- NicoFlowが起動・所有したOBSだけを終了、非表示、再起動する。
- ユーザー起動OBSを終了、非表示、再起動しない。
- 常に「OBS を表示」で復旧できる状態を残す。
- 目的内のOBS設定・対象選択・確認モーダルは操作してよい。目的外の更新、
  権限変更、終了確認などは利用者へ確認する。
- ライブ配信中はOBSを再起動しない。
- 配信開始とNicoFlowアプリ終了は、目的と影響を説明して事前承認を得る。
- stream key、WebSocket password、overlay token、raw target value、
  device/window名、full path、preview画像を取得、保存、表示しない。
- studio.enabled=falseを安全なロールバック経路として維持する。
- Windowsの実機結果をmacOSのPassやFailへ書き換えない。

更新する文書:
- PROGRESS.md
- STATE.md
- docs/OBS_VIDEO_STREAMING.md
- docs/OBS_VIDEO_STREAMING_DETAILED_DESIGN.md
- docs/OBS_VIDEO_STREAMING_IMPLEMENTATION_PLAN.md
- docs/OBS_VIDEO_STREAMING_TEST_PLAN.md
- 必要ならmacOS受入記録
- docs/MACOS_V3_HANDOFF_PROMPT.md

判定:
- Pass/Fail/Blocked/Deferredを分離し、未実施をPassと書かない。
- Blockedには未検証理由、必要機材・権限、実施済み項目、再開条件を書く。
- Failには原因、影響範囲、修正、再試験結果を書く。
- WindowsでBlockedの項目をmacOSのFailへ読み替えない。
- WindowsでPassした項目をmacOSのPassへ流用しない。

最終報告:
- 開始HEAD、検証HEAD、変更内容、変更ファイル
- macOS / OBS / obs-websocket version
- 実行コマンドと結果
- Pass / Fail / Blocked / Deferred
- 限定公開配信の開始・終了・時間・bitrate・drop・再接続
- 独立視聴者による映像・音声・A/V同期の結果
- OBS / NicoFlow再起動PIDと停止後状態
- macOS app / DMGのサイズ・SHA-256・署名状態
- 未完了、リリース可否、次に行う作業
```

## 2026-12-13 継続実行メモ

この引き継ぎは途中まで実施済み。現在の基準 HEAD は
`c958ef46be75fdf7b27389f46878d8747c866be8c9bd24745c9fe4cfeb3fea1c` で、
`src-tauri/src/studio/video/controller.rs`、`src-tauri/src/source/innertube.rs`、
`src-tauri/src/source/parse.rs`、`src-tauri/src/studio/video/transport.rs`、
受入記録、状態文書を含む未commit差分がある。commit / push はしない。

完了:

- 所有者OBSの起動、非表示、`OBS を表示`、通常終了。
- 停止中OBSの再起動、新PIDでの再接続、wrapper重複なし、自動配信開始なし。
- display / windowのprepare、画像・コメント込みの非黒合成preview。
- video / Studio無効化後のOBS接続、待機中`00:00:00`、base scene復帰。
- purpose変更時のstaged input kind不一致、未参照source cleanup/journal再調整、
  開始直前preflight失敗時のsnapshot遷移を修正。
- 限定公開配信を30分25秒、約6,171 kbps、drop 0で実施。画像差し替え20回で
  stream再開始・停止なし。停止1回は失敗通知なし、待機中`00:00:00`、
  OBS`配信開始`、元scene復帰、Studio`オフライン / ストリームが終了しました`。
- Studioへ`NicoFlow 配信テスト 2026-12-13`を投稿し、チャット合計3件への反映を確認。
- 最新DMGから限定公開`NicoFlow 30分コメントテスト 2026-12-13`
  （`UEGDurnfCAk`）を30分18秒配信した。約6,171 kbps、drop 0、再接続0、
  YouTube品質`非常に良い`で、画像差し替え2回でもタイマー初期化・stream再開始はなかった。
- 実コメント`MM`（`@GL-Kageyama`）をNicoFlowが受信し、
  `受信1 / 送信1 / フィルタ0 / OBS表示1`、初回表示遅延6.5秒を確認した。
  ログアウトした独立ブラウザでも限定公開バッジ、進行中の映像、ライブ時計、
  チャットパネル、実コメントを確認した。
- 停止後はNicoFlow`待機中 / 00:00:00`、OBS`配信開始 / 00:00:00`、
  元scene`NicoFlow Setup - 04D2BE`、YouTube Studio`データなし`と
  encoder切断を確認した。NicoFlow PID `30254` / OBS PID `30264`を
  `Quit NicoFlow`で終了し、プロセス残存0、検証DMGデタッチも確認した。
- 古い`Chrome/142` User-Agent拒否とアクセス拒否HTMLのParse誤分類を修正。
- 初期チャット応答の既存actionを捨てていた不具合を修正。公開YouTube Liveの
  当初確認で63件、再現確認で64件を受信したが、履歴が接続時刻扱いとなり
  連投抑制が50件へ誤適用した。
  YouTubeの`timestampUsec`を履歴時刻として使う修正後、同じ公開Liveで
  `受信64 / 送信53 / フィルタ11`を確認。
- Rust 267 Pass / 0 failed / 0 ignored、Node 86 Pass、fmt / check / clippy /
  docs / secret / diff Pass。
- 未署名release app 24,905,712 bytes / SHA-256
  `5f1bc676498dedb47acb446595577bd529e09ffed004f7b999322f3ed4aa401b`、
  DMG 7,306,932 bytes / SHA-256
  `8003892a988fcc4bd9e774eb5dad9eca5d115e1c8cfec0d71d621758b8ab9878`、
  DMG VALID。DMG内包appのサイズとSHA-256も一致。

Blocked:

- 今回のmacOSはcamera / audio入力0件。実camera preview、camera overlay、
  実microphone、mute/unmute、二重音声、A-V同期は未再試験。
- 正式署名・公証資格情報がない。

再開時は `docs/MACOS_V3_ACCEPTANCE.md` の「再開条件」に従い、実機音声入力と
制御した発話、独立視聴者側の録音環境を用意する。先行30分25秒枠の未認証アクセス制限は
履歴として残すが、最終30分18秒枠で限定公開映像・チャットのログアウト確認は解消済み。
過去のmacOS PassとWindows Passを実音声・A-VのPassへ読み替えない。
