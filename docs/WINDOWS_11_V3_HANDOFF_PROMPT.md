# NicoFlow 第3版 Windows 11 引き継ぎプロンプト

以下をWindows 11実機のCodexセッションへ渡す。

```text
NicoFlow 第3版 OBS動画配信対応について、Windows 11優先の実装、実機確認、
テスト、原因修正、文書更新、受入判定まで完了してください。
計画提示だけで止めず、実際のコード、OBS、アプリ、限定公開配信を確認してください。

リポジトリ:
https://github.com/GL-Kageyama/nicoflow.git

Windows側clone先:
任意。例 `C:\work\nicoflow`

ブランチ:
codex/obs-video-streaming-v3

開始基準:
この引き継ぎ文書を含むブランチ最新HEAD。開始時に必ず次を実行し、出力を記録する。

git status --short --branch
git rev-parse HEAD
git log --oneline -5

未コミット変更、未追跡ファイル、既存差分を確認し、ユーザー変更をcheckout、reset、
stash、削除で破棄しない。ユーザーから明示的に依頼されるまでcommitとPushをしない。

最初に読む文書:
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

macOS側の現状:
- Phase 1〜3の実装、Rust/Node/contract test、OBS 33.0.3実機確認は完了している。
- camera、display、window、managed microphone、mute、preview、wrapper、
  rollback、OBS/NicoFlow再起動、UUID reconcile、v2回帰はPassしている。
- 最終候補の限定公開配信は30分59秒継続し、error 0、再接続0だった。
- 配信中の黒preview検出、NeedsAttention、開始遮断、対象復旧はPassしている。
- source消失、source kind不一致、CAPTURE_PERMISSION_REQUIREDのfake transportと
  UI状態は自動テスト済みである。
- 視聴者側の実音声とA/V同期はBlockedであり、WindowsのPassへ流用しない。

Windows 11で実施すること:

1. 現状監査
- Windows固有adapterの実装をコードとOBS実機で照合する。
- dshow_input、monitor_capture、window_capture、game_capture、
  wasapi_input_captureのkind、target property、catalog安全性、設定読み戻しを確認する。
- macOS専用制約をWindowsへ誤適用していないか確認する。
- OBS 31と33、obs-websocket 5.x、Windows 11 x64で必要requestを確認する。
- 8 GBメモリ環境でも720p30の30分配信が許容範囲か確認する。

2. 実装と自動テスト
- Windows固有adapterとtarget catalogの不足を実装する。
- camera、display、window、game、camera overlay、microphoneを対象にする。
- UUID追跡、kind検証、source消失、target消失、permission denial、
  source kind mismatchで自動fallbackせずNeedsAttentionになることをテストする。
- previewのJPEG破損、全面黒、古いrevisionを拒否し、StartStream 0を確認する。
- 配信中は既存画像fileだけを差し替え、streamを再開始しないことを確認する。
- OBS再起動後もUUID、wrapper、scene item、journal、configを再照合する。
- v2回帰、video.enabled=falseで映像OBS request 0件、
  studio.enabled=falseでOBSと配信を止めないことを確認する。

3. Windows実機受入
- OBS未起動からNicoFlow所有OBSが起動すること。
- NicoFlow所有OBSだけが非表示になり、「OBS を表示」で復旧すること。
- ユーザー起動OBSをNicoFlowが終了、非表示、再起動しないこと。
- camera、display、window、game captureの実映像を非黒previewで確認する。
- camera overlayの4隅preset、contain中央配置、boundsType=none、
  boundsWidth/boundsHeight未送信を確認する。
- microphone、mute/unmute、二重音声、A/V同期を実音声で確認する。
- 配信停止中の所有OBS再起動、再接続、UUID、wrapper重複なし、
  prepare journal/reconcileを確認する。
- 配信準備、preview、開始、停止、再接続、元scene復帰を確認する。
- コメント、NG、スーパーチャット、リプレイ、診断、既存画像機能を回帰確認する。
- 長い日本語名、Unicode絵文字、キーボード操作、DPI 100/125/150/200、
  最小幅720px、重なり、文字切れを確認する。
- ユーザーの明示承認後に限定公開で30分以上配信し、可能なら画像を20回以上
  配信停止せず差し替える。
- dropの継続増加、映像切れ、secret漏えい、成功表示の捏造がないことを確認する。
- 独立視聴者で実映像、実音声、A/V同期、コメント、画像差し替えを確認する。

必須検証:

cd src-tauri
cargo fmt --all --check
cargo check --all-targets
cargo test
cargo clippy --all-targets -- -D warnings
cd ..
node --test overlay/*.test.js scripts/*.test.mjs web/*.test.mjs
node scripts/verify-docs.mjs
git diff --check

秘密情報sentinel検査、Markdown相対リンク検査、未追跡ファイル確認も行う。

安全条件:
- OBSへlibobsを埋め込まず、別プロセスとして制御する。
- NicoFlowが起動、所有したOBSだけを終了、非表示、再起動する。
- ユーザー起動OBSを終了、非表示、再起動しない。
- 常に「OBS を表示」で復旧できる状態を残す。
- 更新、権限、終了確認などのOBSモーダルを自動操作しない。
- ライブ配信中はOBSを再起動しない。
- 配信開始とNicoFlowアプリ終了は、目的と影響を説明して事前承認を得る。
- stream key、WebSocket password、overlay token、raw target value、
  device/window名、full path、preview画像を取得、保存、表示しない。
- studio.enabled=falseを安全なロールバック経路として維持する。
- macOSでPassした項目をWindowsの実機Passへ流用しない。
- Windows未実施を理由にmacOSの既存判定をFailへ変更しない。

判定:
- MacのBlocked/Deferredを維持し、Windowsの結果はWindowsとして別に記録する。
- 未実施をPassと書かない。
- Blockedには未検証理由、必要機材・権限、実施済み項目、再開条件を書く。
- Failには原因、影響範囲、修正、再試験結果を書く。
- 最終報告は日本語で、開始HEAD、検証HEAD、実装内容、変更ファイル、
  Pass/Fail/Blocked/Deferred一覧、実行コマンドと結果、OBS再起動PID、
  Windows実機、OBS version、限定公開配信、未完了、リリース可否、
  次に行う作業を含める。
```
