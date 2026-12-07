# M5 Plan

| タスク | 完了条件 | 検証方法 | 状態 |
|---|---|---|---|
| 5-1 検証ベースライン | fmt / clippy / Rust tests / overlay tests / JS syntax がすべて緑 | `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`、`node --test overlay/`、JS syntax check | ✔ |
| 5-2 CI ビルド | `windows-latest` / `macos-latest` がクリーンチェックアウトからネイティブビルドできる | workflow YAML の構文・runner・コマンド・artifact 定義監査 | ✔ |
| 5-3 macOS 署名・公証 | 資格情報がある場合だけ Developer ID 署名と公証を行い、未設定時は未署名ビルドで安全に止まる | workflow の条件・secret 名・notarytool 手順監査 | ✔ |
| 5-4 Windows 署名手順 | 証明書・timestamp・signtool・CI secret の設定手順が文書化されている | 文書をワークフローと照合 | ✔ |
| 5-5 利用文書 | README / OBS 接続手順 / YouTube 利用条件の注意が揃い、GUI と一致する | リンク・手順・契約名・画面ラベルを照合 | ✔ |
| 5-6 自動更新 | updater plugin、起動時のみの確認、capability、公開鍵設定、未設定時の安全な動作を実装する | Rust tests / JS tests / clippy / 設定監査 | ✔ |
| 5-7 ローカル配布物 | macOS で未署名 debug bundle を生成し、クローンから再現できる | `cargo tauri build --debug`、成果物サイズ・構成確認 | ✔ |

## M5 受け入れ

- [x] クリーンチェックアウトから macOS / Windows の CI 定義でビルドできる
- [x] macOS 署名・公証は資格情報がある場合だけ実行され、実署名なしでも未署名成果物を作れる
- [x] Windows 署名手順と GitHub Actions secrets の対応が文書化されている
- [x] 初期利用、OBS 設定、YouTube 利用条件、署名・更新の注意を README から辿れる
- [x] 更新確認は起動時のみで、`Live` 中の再起動をしない
- [x] macOS で未署名 debug インストーラを生成できる
- [x] 実署名、公開、Release、push は資格情報を持つ人間が行う
