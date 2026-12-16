# NicoFlow 0.1.0 配布ビルド

このディレクトリには、NicoFlow `0.1.0` の開発用ビルドを同梱しています。
いずれもコード署名・公証を行っていません。

| OS | ファイル | アーキテクチャ | 形式 |
|---|---|---|---|
| macOS 12 以降 | `macos/NicoFlow_0.1.0_aarch64.dmg` | Apple Silicon | DMG |
| Windows 11（Windows 10は未検証） | `windows/NicoFlow_0.1.0_x64.exe` | x64 | ポータブル EXE |

## macOS

1. DMG を開きます。
2. `NicoFlow.app` を `Applications` へドラッグします。
3. `Applications` から NicoFlow を起動します。

このビルドは Apple Silicon 用です。Intel Mac ではソースからビルドしてください。
未署名のため、Gatekeeper の警告が表示される場合があります。配布物の内容とハッシュ値を
確認できない場合は実行しないでください。

## Windows

1. `NicoFlow_0.1.0_x64.exe` を任意のフォルダへ置きます。
2. WebView2 Runtime を用意します。通常は Windows 10 / 11 に含まれています。
3. EXE を実行します。

これは NSIS インストーラではなく、インストール不要のポータブル実行ファイルです。
未署名のため、SmartScreen の警告が表示される場合があります。配布物の内容とハッシュ値を
確認できない場合は実行しないでください。

2026-12-17版は、macOS / Windows ともに OBS 動画配信 v3 の最新ソースから
再ビルドした成果物へ差し替えています。2026-12-12版以前の旧SHA-256
`C96F6078...71A0E7` と `414F26F8...693D90E48` のWindows EXEは使用しないでください。

## チェックサム

`SHA256SUMS` に両ファイルの SHA-256 を記録しています。

macOS では、このディレクトリで次を実行します。

```bash
shasum -a 256 -c SHA256SUMS
```

Windows PowerShell では、表示された値と `SHA256SUMS` を比較します。

```powershell
Get-FileHash .\windows\NicoFlow_0.1.0_x64.exe -Algorithm SHA256
```

## ビルドについて

- macOS DMG は Tauri 2 の DMG バンドルとして作成しています。
- Windows EXE は `x86_64-pc-windows-msvc` 向け release ビルドです。
- 2026-12-17版のSHA-256は `SHA256SUMS` を参照してください。
  Windows EXE は `0EF2AA9CE45B0268E8E4E1562F5A081754DD9BE424F33B2EA404A8DBD49D0811` です。
- 自動更新用の署名鍵と配布署名は設定していません。
- 本番配布では、各 OS のコード署名と配布手順を別途用意してください。
