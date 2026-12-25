# Support, provenance and limits

## Bundled references

| Reference | Material | Version | Checksum (SHA-256) |
| --- | --- | --- | --- |
| `form` | 4D Form JSON Schema (draft-04) | `current` | `224245452f73194e786419e3efe48c1712d8ac555d55d582ad64bbc64163d608` |
| `catalog` | 4D Catalog DTD set: `base.dtd`, `common.dtd`, `base_core.dtd` | `current` | `base.dtd`: `32c158e1706c6bc59847ba7198fd480e080e40d1808c69c5d16159954d08f2aa` |

The snapshot was copied verbatim from `miyako/skills` commit
`d58e1e6f5bbea9f93bca7d31f6d741b49011ca72` on 2026-12-25. Integrity is checked
at runtime against the checksums compiled into the executable. `4dref doctor`
reports the result.

The source does not record 4D product versions. The only vocabulary variant is
`current`; no other variant is inferred. `4dref` therefore reports version
availability as **unknown**, never as a claim that a feature is supported in a
particular 4D release.

## Settings snapshots

`settings get` and `settings search` operate only on a file supplied by the
caller; `default.4DSettings` is not bundled. Results identify the local file by
name and SHA-256 and preserve explanatory comments where available, but describe
only values observed in that snapshot. The file is non-authoritative and can
drift from 4D's declarations, so a missing entry means unknown, not unsupported.
Its contents do not establish effective defaults. In particular, compatibility
comments can mean factory settings for new structures. The source file carries
no product version, so the version is reported as unknown.

## What validation means

- **Form**: validation is JSON Schema structural validation of a `.4DForm`
  document. It is not a 4D runtime acceptance test.
- **Catalog**: validation runs the bundled DTD with `xmllint --noout --nonet
  --dtdvalid`. It checks DTD-syntactic validity. A **VALID** result does not mean
  that 4D will accept the catalog at runtime. Semantic constraints outside the
  DTD, such as UUID uniqueness, are not checked.

## Language reference and compatibility

Classic command, OOP class and member lookups delegate to the external
`4d-language-classic` and `4d-language-oop` executables. They must be installed
separately and findable on `PATH` (or via the documented environment variables);
no language corpus is bundled. A missing backend produces an explicit error and
never a guessed answer.

No authoritative compatibility records are bundled. `compatibility`,
`introduced`, `deprecated` and `changes` answer **UNKNOWN** or report that no
compatibility source exists. They never imply support.

## Geometry

The geometry calculator reproduces the 4dform skill's documented offsets:
logical pixels, 1 px outside border, horizontal-only border radius, a 5 px focus
ring in live mode, and a 15 px right scrollbar channel. The output records its
mode and offsets so results can be audited. The **editor** mode is for Form
Editor geometry; **live** mode is for deployed forms.

## Token estimates

`--max-tokens` compares against `ceil(Unicode scalar count / 4)`, a deterministic
estimate, not a model-specific tokenizer. `--tokenizer heuristic` is the only
supported profile. If the estimate exceeds the budget, the command fails with
exit code 11 and writes no partial output.
