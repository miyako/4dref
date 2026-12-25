# CLI reference

```text
4dref [GLOBAL OPTIONS] <COMMAND>
```

Global options: `--format summary|json|raw` (default `summary`), `--max-tokens N`,
`--tokenizer heuristic`, `--quiet`, `--verbose`. The same values can be supplied
with `4DREF_FORMAT`, `4DREF_MAX_TOKENS`, `4DREF_TOKENIZER`.

## Commands

| Command | Purpose |
| --- | --- |
| `version` | Version, embedded data snapshot and reference IDs |
| `doctor` | Installation integrity and optional capability checks |
| `config show` | Effective configuration |
| `list [schemas\|references\|providers]` | Discovery |
| `schema list` | List references |
| `schema describe <reference>` | Human summary of a reference |
| `schema inspect <reference>` | Structure and query hints |
| `schema get <reference> [--output PATH]` | Exact original source |
| `schema extract <reference> --at PATH [--closure]` | Extract a JSON subtree or DTD fragment |
| `schema validate <reference> <FILE>` | Validate a `.4DForm` or `.4DCatalog` |
| `form properties [OBJECT]` | Form-level or object-level property names |
| `form property <OBJECT.PROPERTY>` | Type, enum, constraints, description |
| `form object <NAME>` | Object type summary |
| `form enum <OBJECT.PROPERTY>` | Declared enum values |
| `catalog elements` | List DTD elements |
| `catalog element <NAME>` | Content model and attributes |
| `catalog attributes <NAME>` | Attributes of one element |
| `catalog entities` | Declared entities |
| `catalog extract <NAME> [--closure]` | Element declaration, optionally dependency-closed |
| `search form [QUERY] [--type TYPE] [--limit N]` | Deterministic schema search |
| `search language <QUERY> [--limit N]` | Search both language backends |
| `command <NAME>` / `class <NAME>` / `member <NAME>` | Language reference lookup |
| `compatibility <NAME> --version <V>` | Compatibility lookup (UNKNOWN when no data) |
| `introduced <NAME>` / `deprecated <NAME>` / `changes --since V --until V` | Compatibility questions |
| `calculate form geometry ...` | Visual bounds from declared geometry |
| `calculate form layout --input FILE --page N` | Bounds and overlaps for a form page |

References may be written `form`, `catalog`, or with a variant suffix such as
`form@current`. An unknown variant is an error (exit 4); it is never replaced by
`current`.

## Output and errors

`summary` is for humans. `json` is a stable envelope with `ok`, `formatVersion`
and command fields. `raw` returns exact technical material when available; for
the multi-file Catalog DTD, `schema get catalog --format raw` is a marked
concatenation and `--output <directory>` writes the exact separate files.

JSON-mode errors are written to stdout as `{"ok":false,"error":{...}}`. Other
modes write a diagnostic to stderr. No partial payload is written after a token
budget failure.

| Exit | Meaning |
| --- | --- |
| 0 | Success |
| 2 | Invalid arguments or usage |
| 3 | Unknown reference or object |
| 4 | Requested version does not exist |
| 5 | Unsupported operation or unavailable capability |
| 6 | Validation failure |
| 7 | External tool failure |
| 8 | Corrupt embedded source |
| 9 | Network failure (reserved) |
| 10 | Internal error |
| 11 | Token budget exceeded |

## Examples

```sh
4dref form property listbox.selectionMode --format json
4dref catalog extract table --closure
4dref schema validate form Project/Sources/Forms/MyForm/form.4DForm
4dref schema validate catalog Project/Sources/catalog.4DCatalog
4dref schema get form --format raw > formsSchema.json
4dref schema get catalog --output ./catalog-dtd
4dref calculate form geometry --left 20 --top 20 --width 280 --height 26 --border --radius 8
```
