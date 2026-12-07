# 自動更新

NicoFlow は Tauri updater を使い、起動時に 1 日 1 回だけ更新を確認します。
更新経路は、署名済みの GitHub Release と `latest.json` を公開した後だけ有効になります。
ローカル開発ビルドと通常の CI ビルドでは、更新設定をコンパイルしないため自動更新は
無効です。

## 必要な GitHub 設定

リポジトリの **Settings > Secrets and variables > Actions** に次を登録します。

| 種別 | 名前 | 内容 |
|---|---|---|
| Variable | `NICOFLOW_UPDATER_ENDPOINT` | `https://github.com/OWNER/NicoFlow/releases/latest/download/latest.json` |
| Variable | `NICOFLOW_UPDATER_PUBKEY` | Tauri signer が生成した公開鍵の全文 |
| Secret | `TAURI_SIGNING_PRIVATE_KEY` | Tauri signer の秘密鍵の全文 |
| Secret | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | 秘密鍵のパスワード |

`OWNER` と `NicoFlow` は実際の GitHub リポジトリに置き換えます。endpoint は HTTPS
でなければならず、URL にユーザー名やパスワードを含めません。秘密鍵、パスワード、
Apple 証明書、Windows 証明書をリポジトリへコミットしないでください。

署名済みリリースでは [SIGNING.md](SIGNING.md) の Apple / Windows 用 secrets も
すべて必要です。[release-updater.yml](../.github/workflows/release-updater.yml) は
一部だけ設定された状態を検出すると、未署名成果物へフォールバックせず失敗します。

## 更新署名鍵を作る

信頼できるオフライン管理下のマシンで鍵を生成します。

```bash
cargo install tauri-cli --version "^2" --locked
mkdir -p "$HOME/.tauri"
cargo tauri signer generate \
  -w "$HOME/.tauri/nicoflow-updater.key"
```

生成された `.key` が秘密鍵、`.key.pub` が公開鍵です。秘密鍵とパスワードは安全な
場所にバックアップしてください。秘密鍵またはパスワードを失うと、既存利用者へ
新しい更新を配信できません。

## リリース候補を作る

1. `src-tauri/tauri.conf.json` と `src-tauri/Cargo.toml` の version を同じ新しい
   バージョンへ上げる。
2. GitHub Actions の **Prepare signed updater release** を手動実行する。
3. `tag` に `v0.2.0` 形式、`version` に `0.2.0`、`notes` に利用者向けの変更内容を
   入力する。
4. workflow が macOS Universal の DMG / `.app.tar.gz` / `.sig`、Windows NSIS の
   installer / `.sig`、`latest.json` を artifact として生成する。
5. 各 artifact をダウンロードし、同じ tag の GitHub Release へ添付する。
6. 公開前に signature と公証結果を確認し、draft を解除する。

workflow 自身は Release を作成・公開しません。公開操作は署名資格情報を管理する人間が
行います。`releases/latest/download/latest.json` は公開済みの latest Release だけを
指すため、draft のままでは更新確認に利用できません。

Release には少なくとも次のファイルを同じ階層へ添付します。

- macOS: `NicoFlow_<version>_universal.dmg`、`NicoFlow.app.tar.gz`、`NicoFlow.app.tar.gz.sig`
- Windows: `NicoFlow_<version>_x64-setup.exe`、`NicoFlow_<version>_x64-setup.exe.sig`
- 共通: `latest.json`

ファイル名は Tauri CLI の生成結果をそのまま使います。`latest.json` の URL は workflow
入力の tag と実ファイル名から生成されるため、tag やファイル名を後から変えません。

## latest.json

`scripts/updater-manifest.mjs` は次の形式を生成します。

```json
{
  "version": "0.2.0",
  "notes": "変更内容",
  "pub_date": "2026-12-08T00:00:00.000Z",
  "platforms": {
    "darwin-aarch64": {
      "signature": "<NicoFlow.app.tar.gz.sig の内容>",
      "url": "https://github.com/OWNER/NicoFlow/releases/download/v0.2.0/NicoFlow.app.tar.gz"
    },
    "darwin-x86_64": {
      "signature": "<NicoFlow.app.tar.gz.sig の内容>",
      "url": "https://github.com/OWNER/NicoFlow/releases/download/v0.2.0/NicoFlow.app.tar.gz"
    },
    "windows-x86_64": {
      "signature": "<NicoFlow_0.2.0_x64-setup.exe.sig の内容>",
      "url": "https://github.com/OWNER/NicoFlow/releases/download/v0.2.0/NicoFlow_0.2.0_x64-setup.exe"
    }
  }
}
```

macOS は Universal の `.app.tar.gz` を両アーキテクチャで共有します。manifest と
artifact の version が一致しない場合、`requireSignedVersion` により更新は拒否されます。
署名が無い、公開鍵が違う、HTTPS でない、配信中である、といった更新も適用しません。

## ローカルで更新 artifact を確認する

本番秘密鍵を使わず、使い捨て鍵で build 経路だけを確認できます。

```bash
mkdir -p tmp/updater-key
cargo tauri signer generate -w tmp/updater-key/test.key --ci

node scripts/prepare-updater-config.mjs \
  tmp/updater-release.json \
  "https://example.com/latest.json" \
  "$(cat tmp/updater-key/test.key.pub)"

cd src-tauri
TAURI_SIGNING_PRIVATE_KEY="$(cat ../tmp/updater-key/test.key)" \
TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" \
cargo tauri build \
  --debug \
  --bundles app \
  --config tauri.updater.conf.json \
  --config ../tmp/updater-release.json
```

`tmp/` は Git 管理外です。使い捨て鍵と生成設定は確認後に削除してください。この build
は production の署名や公証を行いません。

## 実行時の動作

- `NICOFLOW_UPDATER_ENDPOINT` と `NICOFLOW_UPDATER_PUBKEY` の両方が build 時に設定された
  場合だけ updater plugin を登録する。
- 最終チェックから 24 時間未満なら確認しない。最終チェックは設定ディレクトリの
  `update-state.json` に保存する。
- 起動時に `Live` なら確認しない。確認中に `Live` へ遷移した場合も通知しない。
- 利用者が `更新する` を選ぶ直前に再度 `Live` を確認し、配信中なら拒否する。
- 署名を検証してインストールした後、NicoFlow を再起動する。

実配信中の自動再起動は行いません。更新確認の失敗は起動を妨げず、ログに理由だけを残して
次回起動時に再試行します。

## 鍵を更新する場合

公開鍵はアプリ本体へコンパイルされます。新しい鍵へ切り替えるときは、旧鍵で署名した
互換リリースを先に配信し、そのリリースで新しい公開鍵へ切り替える必要があります。
旧鍵を失った状態で新しい鍵だけを配信すると、既存利用者は更新を検証できません。

秘密鍵のバックアップ、アクセス権、パスワード管理、失効手順をリリース前に決めてください。
