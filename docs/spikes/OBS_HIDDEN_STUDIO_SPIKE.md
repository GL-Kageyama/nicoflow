# NicoFlow OBS Hidden Studio Phase 0 スパイク結果

| 項目 | 内容 |
|---|---|
| 状態 | 完了（条件付き Go） |
| 実施日 | 2026-12-08 |
| 対象ブランチ | `codex/obs-hidden-live-image-swap` |
| 親文書 | [OBS Hidden Studio 設計・仕様書](../OBS_HIDDEN_STUDIO.md) |
| 実装計画 | [実装計画](../OBS_HIDDEN_STUDIO_IMPLEMENTATION_PLAN.md) |
| 詳細設計 | [詳細設計](../OBS_HIDDEN_STUDIO_DETAILED_DESIGN.md) |
| テスト計画 | [テスト・受け入れ計画](../OBS_HIDDEN_STUDIO_TEST_PLAN.md) |

## 1. 判定

結論は **Go with conditions（条件付き Go）** とする。

OBS の `image_source` を obs-websocket から操作し、配信を開始・停止せずに
画像ファイルを差し替えられること、設定変更イベントと OBS 終了イベントを
受信できることを実機で確認した。画像適用の中核経路は実装に進められる。

一方、次の項目は MVP 実装前またはリリース前に条件を満たす必要がある。

- macOS で OBS を `--minimize-to-tray` 起動した状態のウィンドウ復旧を、
  NicoFlow の `OBS を表示` 実装後に再試験する。
- OBS の更新確認ダイアログがトレイ状態で応答不能になったため、
  `NeedsAttention` 検出と確実な表示復旧を実装して受け入れ試験を通す。
- Windows のプロセス所有権、最小化、前面化、終了検出を実機で検証する。後続の
  Phase 6受け入れでPass済み。
- 実際の配信開始・停止イベント列は、ストリームキーを露出しない統制された
  限定公開配信で別途検証する。
- OBS 28 / 30 / 31 と Windows 10 の互換性マトリクスを埋める。OBS 28.1.2 /
  30.2.3 / 31.1.2は後続でPass済み。Windows 10とOBS 29/32は未完了。

## 2. 環境

| 項目 | 実測値 |
|---|---|
| OS | macOS 27.0.1 |
| OBS Studio | 33.0.3 |
| obs-websocket | 5.7.6 |
| obs-websocket RPC | 1 |
| Rust OBS クライアント | `obws` 0.14 |
| キャンバス | 1728 x 1117 |
| FPS | 30 / 1 |
| 現在シーン | `シーン` |

OBS WebSocket はローカル接続だけを使用した。パスワード、ストリームキー、
overlay token は本書およびスパイク出力へ記録しない。

## 3. 安全条件

- スパイク開始前に OBS の配信が停止していることを確認した。
- スパイクは配信が有効なら OBS を変更せず終了する。
- テスト用 `image_source` は実行ごとに削除した。
- 既存の `ブラウザ` と `色` ソースを変更せず、実行後も保持された。
- テスト前後の配信状態はどちらも停止だった。
- OBS 設定のストリームキーを読み出し、保存、表示する処理は実装していない。

## 4. 検証コード

検証コードは `src-tauri/examples/obs_phase0_spike.rs` に置いた。

通常の API 検証:

```bash
cargo run --manifest-path src-tauri/Cargo.toml --example obs_phase0_spike
```

OBS 終了イベントの待機:

```bash
cargo run --manifest-path src-tauri/Cargo.toml \
  --example obs_phase0_spike -- --listen-exit
```

画像パスを明示する場合:

```bash
cargo run --manifest-path src-tauri/Cargo.toml \
  --example obs_phase0_spike -- <first-image> <second-image>
```

検証コードは一時的なスパイク用であり、本番の `StudioController` や
`ObsImageTransport` の実装ではない。

## 5. 検証結果

### 5.1 画像ソースと設定

| 確認項目 | 結果 |
|---|---|
| `image_source` の一覧取得 | Pass |
| 一時 `image_source` の作成 | Pass |
| 入力 UUID とシーンアイテム ID の取得 | Pass |
| `file` 設定の初期値読み戻し | Pass |
| `file` 設定の更新 | Pass |
| 更新後の `file` 読み戻し | Pass |
| `InputSettingsChanged` イベント | Pass |
| 一時 `image_source` の削除 | Pass |
| 既存 `browser_source` の保持 | Pass |

`obws::inputs().create()` は入力 UUID と `scene_item_id` を返した。
設定変更イベントの入力識別子は、要求時の列挙値ではなくレスポンスの
`InputId` が持つ `.name` で照合できた。

### 5.2 適用時間

3 回の実行で、`set_settings` 要求から `InputSettingsChanged` を観測するまでの
時間は次のとおりだった。

| 回 | 時間 |
|---|---:|
| 1 | 11 ms |
| 2 | 34 ms |
| 3 | 17 ms |

中央値は 17 ms、最小 11 ms、最大 34 ms だった。標本数が 3 のため正式な p95
ではないが、MVP の p95 1.5 秒目標に対して十分小さい。性能受け入れでは
5 MiB 画像と 20 回連続適用で再測定する。

### 5.3 fit と transform

キャンバス 1728 x 1117 に対して、次の計算と OBS の読み戻しが一致した。

| mode | 結果 |
|---|---|
| `contain` | Pass |
| `cover` | Pass |
| `stretch` | Pass |
| 中央配置 `(864, 558.5)` | Pass |

`boundsType=none` では `boundsWidth` と `boundsHeight` を送らない。
0 を送ると OBS は `RequestFieldOutOfRange` を返すため、省略を本番実装の
契約にする。

### 5.4 ファイルパス

- 絶対パスで設定、読み戻しに成功した。
- 相対パスも OBS は受理した。
- 日本語を含む `/private/tmp/NicoFlow スパイク画像.png` で差し替えに成功した。
- OBS が相対パスを受理しても、NicoFlow は作業ディレクトリ依存を避けるため
  canonicalize 済みの絶対パスだけを OBS へ渡す。
- Windows の大文字小文字、UNC パス、日本語ユーザー名は未検証とする。

### 5.5 イベント購読

`obws` 0.14 でイベントを受けるには `events` feature が必要だった。

```toml
obws = { version = "0.14", features = ["events"] }
```

Phase 0 では `EventSubscription::ALL` を購読した。本番では配信状態、
入力設定変更、シーン変更、OBS 終了に必要な購読へ絞る。既存コメント機能と
同じ `Client` を Studio 用に流用せず、Studio 専用 transport で接続と購読を
管理する。

### 5.6 OBS 終了

OBS の正常終了操作で `ExitStarted` を受信した。

```json
{"exitStarted":true,"serverStoppingSeen":false}
```

Phase 0 の待機中は `ServerStopping` を先に観測しなかった。本番では
`ExitStarted` と WebSocket 切断の両方を冪等に処理し、配信状態と OBS 接続状態を
別々に更新する。

### 5.7 配信状態

スパイク前後の `streaming().status().active` はどちらも `false` だった。
画像差し替え、transform 変更、テストソース削除の間に配信は開始されなかった。

実際の配信開始・停止と `StreamStateChanged` の順序は、ライブ配信を止めずに
検証できる統制環境がなかったため未実施とする。ストリームキーを取得しない
受け入れ手順で Phase 6 に確認する。

## 6. 起動引数とウィンドウ

OBS が文書化している次の引数を確認した。

```text
--minimize-to-tray
--startstreaming
--startrecording
--collection <string>
--profile <string>
--scene <string>
```

`--minimize-to-tray` で起動すると OBS プロセスは残り、通常のメインウィンドウは
表示されなかった。この状態で OBS の更新確認ダイアログ
「Check for updates automatically?」が表示され、アクセシビリティ操作でも
座標操作でも応答しなかった。

OBS 33.0.3 の実装受け入れでも、`--minimize-to-tray` は通常のメインウィンドウを
生成せず、`NSRunningApplication` の `unhide` / `activate` では復旧できなかった。
System Eventsで最小化属性を操作する方法もAutomation許可待ちで停止した。このため
macOSの自動起動は通常起動へ変更し、WebSocket接続が`Ready`になった後に
`NSRunningApplication.hide`でNicoFlow所有アプリだけを隠す。Windowsは
`--minimize-to-tray`を維持する。

復旧のため OBS プロセスへ `SIGTERM` を送り、通常起動した。次回起動時に
「正常にシャットダウンされませんでした」と表示されたため「通常モードで実行」を
選び、既存シーンとソースが復元されることを確認した。

この結果から、次を必須とする。

- NicoFlow が管理する OBS でも、更新確認その他のモーダルが前面に出る可能性を
  常に `NeedsAttention` として扱う。
- `OBS を表示` はトレイ状態、最小化、モーダル表示中でも、対象 PID の OBS を
  前面へ戻せる必要がある。
- 復旧できない場合はプロセスを隠したままにせず、終了・再起動の選択肢と
  状態を NicoFlow に表示する。
- 起動直後の自動非表示は、OBS の初回ダイアログ完了を確認するまで延期する。
- `--startstreaming` と自動最小化の組み合わせは、表示復旧の受け入れ後にだけ
  有効化する。Phase 0 ではライブ配信を伴う試験を行っていない。

## 7. 実装への反映

- Studio は独自の `obws` transport を使い、既存のコメント用 OBS 接続と
  イベント購読を混在させない。
- `boundsType=none` では bounds の幅・高さを送らない。
- OBS へ渡す画像は canonicalize 済みの絶対パスに限定する。
- `events` feature を明示し、`EventSubscription::NONE` を使わない。
- 更新確認を含む OBS モーダルは `NeedsAttention` として表示復旧を要求する。
- 所有 PID 以外を自動で隠さず、常に `OBS を表示` を残す。
- 配信 API の開始・停止は、配信停止中の画像操作とは別の状態機械で扱う。

## 8. 未完了の条件

| 条件 | 完了条件 |
|---|---|
| macOS の非表示・表示復旧 | 更新ダイアログ表示中にも `OBS を表示` で復旧できる |
| Windows | Pass（2026-12-11）。所有OBSの自動起動・最小化・表示復旧・終了、非所有OBS維持 |
| OBS 28 / 30 / 31 | Pass（2026-12-11）。28.1.2 / 30.2.3 / 31.1.2で接続、scene/input取得、管理画像の作成・適用・読み戻し |
| 配信イベント | 限定公開配信で開始・停止・OBS 側操作を同期できる |
| 長時間適用 | 30 分配信で 20 回以上の差し替えとドロップ監視を Pass |
| パス互換性 | Windows の日本語名、空白、UNC、大文字小文字を Pass |

上記が未完了の間は、Phase 1 以降を進めても OBS 非表示を既定有効にしない。
画像差し替えだけを先行提供できる構成を維持する。

## 9. 検証コマンド結果

| 検証 | 結果 |
|---|---|
| `cargo fmt --manifest-path src-tauri/Cargo.toml` | Pass |
| `cargo check ... --example obs_phase0_spike` | Pass |
| `cargo test --manifest-path src-tauri/Cargo.toml`（隔離 HOME） | 97 passed |
| Markdown 相対リンク検査 | 13 files OK |
| `git diff --check` | Pass |

ユーザーの実環境でテスト全体を実行すると、OBS WebSocket が有効なため
`doctor::tests::reports_all_seven_checks_with_success_and_failure` だけが
「OBS 設定が無い」という旧前提と一致しない。同テストは OBS 設定の無い隔離 HOME で
Pass し、既存機能の回帰ではないことを確認した。
