# 署名と公証

署名情報が無い場合、NicoFlow は未署名インストーラを生成します。これはローカル
開発と fork からの pull request で既定となる動作です。証明書、秘密鍵、パスワード、
公証用資格情報をリポジトリへコミットしないでください。

以下の workflow とコマンドは、必要な証明書とアカウントを持つメンテナーが実行します。

## macOS

GitHub Actions の `Build macOS` ジョブは、`APPLE_CERTIFICATE` がある場合だけ
署名と公証を行います。この secret が設定されている場合、次の表の全項目も必須です。
一部だけ設定されている場合はジョブを失敗させ、中途半端な成果物を公開しません。

| GitHub Actions secret | 内容 |
|---|---|
| `APPLE_CERTIFICATE` | Base64 化した Developer ID Application P12 |
| `APPLE_CERTIFICATE_PASSWORD` | P12 書き出し時のパスワード |
| `APPLE_SIGNING_IDENTITY` | `Developer ID Application: Example (TEAMID)` 形式の完全な署名 ID |
| `APPLE_ID` | Apple Developer アカウントのメールアドレス |
| `APPLE_PASSWORD` | 公証用の App 用パスワード |
| `APPLE_TEAM_ID` | Apple Developer の Team ID |

Keychain Access から秘密鍵付きの証明書を書き出し、P12 を Base64 化して、その値だけを
GitHub Actions へ保存します。

```bash
base64 -i DeveloperID.p12 | pbcopy
```

ビルドジョブはこれらの値を Tauri の macOS bundler へ渡します。Tauri は一時的な
keychain へ証明書を取り込み、hardened runtime 付きで署名し、公証へ提出します。
その後 workflow が次を検証します。

```bash
codesign --verify --deep --strict --verbose=2 "NicoFlow.app"
spctl --assess --type execute --verbose=2 "NicoFlow.app"
xcrun stapler validate "NicoFlow.app"
```

手動リリースでは Developer ID 証明書をローカルへ導入し、同じ環境変数を設定して
`cargo tauri build --bundles dmg` を実行します。公証にはオンライン接続が必要で、
Xcode Command Line Tools も導入してください。

## Windows

Windows では OV または EV のコード署名証明書を使い、Authenticode 署名を行います。
未署名インストーラも動作しますが、アプリが信頼評価を得るまで Windows SmartScreen が
「不明な発行元」の警告を出す場合があります。EV 証明書は一般に初期の信頼評価を得やすい
ものの、提供状況と費用は認証局によって異なります。

### secret を保存する

証明書をパスワード付き PFX として書き出し、次の GitHub Actions secret を追加します。

| Secret | 内容 |
|---|---|
| `WINDOWS_CERTIFICATE` | Base64 化した PFX |
| `WINDOWS_CERTIFICATE_PASSWORD` | PFX パスワード |
| `WINDOWS_CERTIFICATE_THUMBPRINT` | コード署名証明書の SHA-1 thumbprint |
| `WINDOWS_TIMESTAMP_URL` | 認証局が提供する RFC 3161 timestamp サービス |

信頼できる Windows マシンで Base64 値を作成します。

```powershell
[Convert]::ToBase64String(
  [IO.File]::ReadAllBytes("C:\secure\nicoflow-signing.pfx")
)
```

デコードした PFX をリポジトリやアップロード成果物へ書き出さないでください。

### ローカルビルドへ署名する

`signtool.exe` を利用できるよう Windows SDK を導入し、PFX を現在のユーザーの証明書
ストアへ取り込みます。

```powershell
$bytes = [Convert]::FromBase64String($env:WINDOWS_CERTIFICATE)
$pfx = Join-Path $env:TEMP "nicoflow-signing.pfx"
[IO.File]::WriteAllBytes($pfx, $bytes)

$password = ConvertTo-SecureString `
  $env:WINDOWS_CERTIFICATE_PASSWORD `
  -AsPlainText -Force

$certificate = Import-PfxCertificate `
  -FilePath $pfx `
  -CertStoreLocation Cert:\CurrentUser\My `
  -Password $password

$certificate.Thumbprint
```

表示された thumbprint が `WINDOWS_CERTIFICATE_THUMBPRINT` と一致することを確認します。
Git 管理外に一時的な Tauri 設定オーバーレイを作成します。

```powershell
@{
  bundle = @{
    windows = @{
      certificateThumbprint = $env:WINDOWS_CERTIFICATE_THUMBPRINT
      digestAlgorithm = "sha256"
      timestampUrl = $env:WINDOWS_TIMESTAMP_URL
    }
  }
} | ConvertTo-Json -Depth 5 | Set-Content "$env:TEMP\windows-signing.json"
```

オーバーレイを指定して NSIS インストーラをビルドします。

```powershell
cargo tauri build `
  --bundles nsis `
  --config "$env:TEMP\windows-signing.json"
```

Tauri はパッケージ前にアプリ本体へ署名し、NSIS インストーラにも署名します。公開前に
両方の成果物を検証します。

```powershell
$artifacts = @(
  "src-tauri\target\release\nicoflow.exe"
) + @(
  Get-ChildItem "src-tauri\target\release\bundle\nsis\*.exe" |
    Select-Object -ExpandProperty FullName
)

foreach ($artifact in $artifacts) {
  signtool verify /pa /all /v $artifact
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
```

最後に一時 PFX と取り込んだ証明書を削除します。

```powershell
Remove-Item $pfx -Force
Remove-Item "Cert:\CurrentUser\My\$($certificate.Thumbprint)"
```

任意の Windows 署名ジョブを追加するときは、`WINDOWS_CERTIFICATE` がある場合だけ
secret を読み込み、同じ一時設定ファイルを作り、`signtool verify` が成功した成果物だけを
アップロードしてください。macOS と同様、一部だけの secret 設定は未署名へ黙って
フォールバックせず、失敗させる必要があります。

## 更新用署名

OS のコード署名とは別に、Tauri updater の artifact signature が必要です。更新署名の
秘密鍵と公開鍵、`latest.json` の生成、GitHub Release へ添付する順序は
[UPDATER.md](UPDATER.md) にまとめています。OS の署名が無い artifact や、更新署名が
無い `latest.json` を公開しないでください。

## リリース前の確認

- クリーンな macOS 実機で DMG を開き、Gatekeeper がアプリを受け入れること。
- Windows のインストーラとインストール済みアプリの Authenticode プロパティに、
  期待する発行元が表示されること。
- 証明書の有効期限後も署名が有効なよう、timestamp が付いていること。
- 署名済み CI ジョブが生成した成果物だけを公開し、ローカルの未署名インストーラを
  同じリリースへ添付しないこと。
