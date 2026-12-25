# 4dref

`4dref` is a native command-line semantic reference for 4D development. It makes
4D structural schemas and technical metadata available to scripts and assistants
without guessing, silently substituting versions or inventing compatibility
claims.

It bundles two verified references:

- the **4D Form JSON Schema**, with semantic object/property/enum queries;
- the **4D Catalog DTD** set, with element, attribute and entity queries.

It also validates forms and catalogs, performs deterministic form geometry
calculations, searches language backends when they are installed, and reports
compatibility as **UNKNOWN** unless an authoritative data source is available.

## Install

Download a release archive from the repository's Releases page
(`4dref-linux-x64.tar.xz`, `4dref-linux-arm64.tar.xz`,
`4dref-macos-universal.tar.xz` or `4dref-windows-x64.tar.xz`), verify it
against `SHA256SUMS`, and unpack the executable. Linux releases are static x64 and arm64 executables. macOS releases are a
universal binary signed with a Developer ID Application certificate and
notarized by Apple. Windows releases are x64 and Authenticode-signed through
the central 4D signing service.

No runtime dependencies are required for Form handling. Catalog validation
requires `xmllint`; language lookups require the separately installed
`4d-language-classic` and `4d-language-oop` executables.

## Quick start

```sh
4dref doctor
4dref form property listbox.selectionMode
4dref form enum button.action
4dref catalog element table
4dref settings get path/to/default.4DSettings --at /preferences/com.4d/database/cache/@size_fixed
4dref settings search path/to/default.4DSettings "cache"
4dref schema validate form path/to/form.4DForm
4dref schema get form --format raw > formsSchema.json
```

Use `--format json` for machine-readable output and `--format raw` for exact
source material. See [the CLI reference](docs/CLI.md) and
[support and provenance](docs/SUPPORT.md).

## Build

```sh
cargo test --locked
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
cargo build --locked --release --target x86_64-pc-windows-msvc
```

The release workflow combines the two macOS slices with `lipo`, signs and
notarizes the result, and signs the Windows executable with the central
`miyako/4d-windows-signing` service. See [release process](docs/RELEASE.md).

## Limits

The bundled source does not record 4D product versions. Version availability and
compatibility are reported as unknown. Form validation is structural JSON Schema
validation; Catalog validation is DTD syntactic validation. Neither is a 4D
runtime acceptance test. Token counts are documented heuristic estimates, not
model-specific tokenizer output.

Settings lookups require an explicitly supplied `default.4DSettings` XML file.
They report values observed in that file, its SHA-256 and available nearby
explanatory comments; they do not verify effective defaults or establish
support. The reference file is not bundled, and a missing entry means unknown.

## License

See [LICENSE](LICENSE).
