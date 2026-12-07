# Signing and notarization

NicoFlow builds unsigned installers when signing credentials are absent. This is
the default for local development and for pull requests from forks. Never commit
a certificate, private key, password, or notarization credential to the
repository.

The workflows and commands below must be run by a maintainer who owns the
required certificates and accounts.

## macOS

The `Build macOS` GitHub Actions job signs and notarizes the app only when
`APPLE_CERTIFICATE` is present. If that secret is present, the job also requires
all values in the table below. A partial configuration fails the job instead of
publishing a misleading half-signed artifact.

| GitHub Actions secret | Value |
|---|---|
| `APPLE_CERTIFICATE` | Base64-encoded Developer ID Application P12 |
| `APPLE_CERTIFICATE_PASSWORD` | Password used when exporting the P12 |
| `APPLE_SIGNING_IDENTITY` | Full identity, for example `Developer ID Application: Example (TEAMID)` |
| `APPLE_ID` | Apple Developer account email |
| `APPLE_PASSWORD` | App-specific password for notarization |
| `APPLE_TEAM_ID` | Apple Developer team ID |

Export the certificate with its private key from Keychain Access, encode the P12,
and store only the encoded value in GitHub Actions:

```bash
base64 -i DeveloperID.p12 | pbcopy
```

The build job passes these values to Tauri's macOS bundler. Tauri imports the
certificate into an ephemeral keychain, signs the app with hardened runtime, and
submits it for notarization. The workflow then verifies the result:

```bash
codesign --verify --deep --strict --verbose=2 "NicoFlow.app"
spctl --assess --type execute --verbose=2 "NicoFlow.app"
xcrun stapler validate "NicoFlow.app"
```

For a manual release, install the Developer ID certificate locally and export
the same environment variables before running `cargo tauri build --bundles dmg`.
The machine must be online for notarization and must have Xcode Command Line
Tools installed.

## Windows

Windows uses Authenticode signing with an OV or EV code-signing certificate.
Unsigned installers work, but Windows SmartScreen may show an "Unknown publisher"
warning until the app establishes reputation. EV certificates generally provide
better immediate reputation, but availability and cost depend on the certificate
authority.

### Store secrets

Export the certificate as a password-protected PFX and add these GitHub Actions
secrets:

| Secret | Value |
|---|---|
| `WINDOWS_CERTIFICATE` | Base64-encoded PFX |
| `WINDOWS_CERTIFICATE_PASSWORD` | PFX password |
| `WINDOWS_CERTIFICATE_THUMBPRINT` | SHA-1 thumbprint of the code-signing certificate |
| `WINDOWS_TIMESTAMP_URL` | RFC 3161 timestamp service from the certificate authority |

Create the base64 value on a trusted Windows machine:

```powershell
[Convert]::ToBase64String(
  [IO.File]::ReadAllBytes("C:\secure\nicoflow-signing.pfx")
)
```

Do not write the decoded PFX into the repository or an uploaded artifact.

### Sign a local build

Install the Windows SDK so `signtool.exe` is available, then import the PFX into
the current user's certificate store:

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

The printed thumbprint must match `WINDOWS_CERTIFICATE_THUMBPRINT`. Create a
temporary Tauri configuration override; keep it outside Git:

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

Build the NSIS installer with the override:

```powershell
cargo tauri build `
  --bundles nsis `
  --config "$env:TEMP\windows-signing.json"
```

Tauri signs the application executable before packaging and signs the NSIS
installer. Verify both artifacts before publishing:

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

Finally remove the temporary PFX and imported certificate:

```powershell
Remove-Item $pfx -Force
Remove-Item "Cert:\CurrentUser\My\$($certificate.Thumbprint)"
```

An optional Windows signing job should import these secrets only when
`WINDOWS_CERTIFICATE` is present, create the same temporary config file, and
upload the installer only after `signtool verify` succeeds. As with macOS, a
partial secret configuration must fail rather than fall back silently.

## Release checks

- Confirm the macOS DMG opens on a clean macOS machine and Gatekeeper accepts it.
- Confirm the Windows installer and installed application show the expected
  publisher in their Authenticode properties.
- Check the timestamp is present so signatures remain valid after the
  certificate expires.
- Publish only artifacts built by the signed CI job; do not attach local,
  unsigned installers to the same release.
