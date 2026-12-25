# Release process

Releases are produced only by the manual `Signed release` workflow on `main`.
The Cargo package version is immutable for a published tag.

## macOS

The workflow builds both `aarch64-apple-darwin` and `x86_64-apple-darwin`,
combines them with `lipo`, and checks the result is a two-slice executable. It
imports `APPLE_DEVELOPER_ID_CERTIFICATE` into a temporary keychain, signs with a
Developer ID Application identity, hardened runtime and a secure timestamp, then
submits the exact signed bytes to `notarytool`. A release is produced only after
the submission status is `Accepted`.

A standalone Mach-O executable has no container to receive a stapled ticket, so
the archive contains the accepted notarization receipt and the signed binary.
Gatekeeper validates the signature and ticket online on first use.

## Windows

The workflow builds the x86_64 PE on a Windows runner and uploads the unsigned
`4dref.exe` with the artifact name required by
`miyako/4d-windows-signing`. Signing is delegated to the centrally approved,
service-pinned reusable workflow; no signing secret or OIDC token is available
to the build job. The signed artifact and its `evidence.json` are packaged

The repository must be present in the central signing policy for
`miyako/4dref/.github/workflows/release.yml` on `refs/heads/main`, manual
dispatch, with the exact file `4dref.exe`.

## Verification

Both archives are built deterministically by `scripts/package.py`. The workflow
rebuilds the macOS archive and compares the two byte-for-byte. Assets follow the
skills release convention: `4dref-linux-arm64.tar.xz`,
`4dref-linux-x64.tar.xz`, `4dref-macos-universal.tar.xz` and
`4dref-windows-x64.tar.xz`, with one `SHA256SUMS` asset containing the hashes of
all archives. The Linux builds are static musl executables for arm64 and x64. Each archive embeds a `manifest.json` with the source revision
and binary digest. `scripts/verify_asset.py` checks the archive digest, expected
member names, target-specific executable format and the binary digest before
upload. The publish job creates the GitHub release only after all assets pass
these checks.
