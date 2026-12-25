//! 4dref — semantic technical reference and schema access CLI for 4D.
#![allow(dead_code)]

mod calc;
mod catalog;
mod compat;
mod config;
mod error;
mod form;
mod language;
mod output;
mod registry;
mod search;
mod settings;
mod validate;

use clap::{Args, Parser, Subcommand};
use error::{AppError, Result, EXIT_OK, EXIT_VALIDATION};
use output::{Format, Options};
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "4dref",
    version,
    about = "Semantic technical reference and schema access CLI for 4D"
)]
struct Cli {
    /// Output format. raw preserves exact technical material where available.
    #[arg(long, global = true)]
    format: Option<String>,
    /// Fail rather than emit output estimated above this many tokens.
    #[arg(long, global = true)]
    max_tokens: Option<usize>,
    /// Token estimation profile. Only the documented heuristic is supported.
    #[arg(long, global = true)]
    tokenizer: Option<String>,
    #[arg(long, global = true)]
    quiet: bool,
    #[arg(long, global = true)]
    verbose: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
#[allow(clippy::enum_variant_names)]
enum Command {
    /// Show the 4dref version.
    Version,
    /// Check installation integrity and optional capabilities.
    Doctor,
    /// List references, schemas or providers.
    List {
        #[command(subcommand)]
        kind: Option<ListKind>,
    },
    /// Describe, inspect, extract or validate a reference.
    Schema {
        #[command(subcommand)]
        command: SchemaCommand,
    },
    /// Query the 4D Form schema semantically.
    Form {
        #[command(subcommand)]
        command: FormCommand,
    },
    /// Query the 4D Catalog DTD semantically.
    Catalog {
        #[command(subcommand)]
        command: CatalogCommand,
    },
    /// Query a caller-supplied default.4DSettings XML snapshot.
    Settings {
        #[command(subcommand)]
        command: SettingsCommand,
    },
    /// Deterministic local or external searches.
    Search {
        #[command(subcommand)]
        command: SearchCommand,
    },
    /// Look up a classic 4D command through the language-reference adapter.
    Command { name: String },
    /// Look up a 4D OOP class through the language-reference adapter.
    Class { name: String },
    /// Look up a 4D OOP member through the language-reference adapter.
    Member { name: String },
    /// Query version compatibility (explicitly UNKNOWN when no records exist).
    Compatibility {
        name: String,
        #[arg(long)]
        version: String,
    },
    /// Ask which version introduced a feature (explicitly UNKNOWN when no records exist).
    Introduced { name: String },
    /// Ask whether a feature is deprecated (explicitly UNKNOWN when no records exist).
    Deprecated { name: String },
    /// List changes between versions (requires an authoritative compatibility source).
    Changes {
        #[arg(long)]
        since: String,
        #[arg(long)]
        until: String,
    },
    /// Deterministic form geometry calculations.
    Calculate {
        #[command(subcommand)]
        command: CalculateCommand,
    },
    /// Show effective configuration.
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    /// Human-friendly alias for schema describe.
    Describe {
        /// Only "schema" is accepted in this release.
        kind: String,
        name: String,
    },
}

#[derive(Subcommand, Debug)]
enum ListKind {
    /// List schema references (form, catalog).
    Schemas,
    /// List all references.
    References,
    /// List providers and their availability.
    Providers,
}

#[derive(Subcommand, Debug)]
enum SchemaCommand {
    /// List schema references.
    List,
    /// Describe a reference.
    Describe { reference: String },
    /// Inspect a reference's structure.
    Inspect { reference: String },
    /// Get the exact original source.
    Get {
        reference: String,
        /// Write exact source to this path. For a multi-file DTD this must be a directory.
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Extract a section by JSON Pointer or dotted path.
    Extract {
        reference: String,
        #[arg(long)]
        at: String,
        /// For DTD references, include declarations required by the content model.
        #[arg(long)]
        closure: bool,
    },
    /// Validate a .4DForm or .4DCatalog file.
    Validate { reference: String, file: PathBuf },
}

#[derive(Subcommand, Debug)]
enum FormCommand {
    /// List form-level properties, or the property names of one object type.
    Properties { object: Option<String> },
    /// Explain one property as <object>.<property>, or a case-insensitive bare name.
    Property { name: String },
    /// Explain an object type.
    Object { name: String },
    /// List declared enum values for a property.
    Enum { property: String },
}

#[derive(Subcommand, Debug)]
enum CatalogCommand {
    /// List DTD elements.
    Elements,
    /// Explain one DTD element.
    Element { name: String },
    /// List attributes of an element.
    Attributes { element: String },
    /// List declared entities.
    Entities,
    /// Extract an element declaration, optionally with dependency closure.
    Extract {
        element: String,
        #[arg(long)]
        closure: bool,
    },
}

#[derive(Subcommand, Debug)]
enum SettingsCommand {
    /// Look up an exact XML path or an element's attributes.
    Get {
        file: PathBuf,
        #[arg(long)]
        at: String,
    },
    /// Search setting paths, observed values and explanatory comments.
    Search {
        file: PathBuf,
        query: String,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
}

#[derive(Subcommand, Debug)]
enum SearchCommand {
    /// Search the form schema.
    Form {
        query: Option<String>,
        #[arg(long = "type")]
        kind: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Search both language-reference backends.
    Language {
        query: String,
        #[arg(long, default_value_t = 5)]
        limit: usize,
    },
}

#[derive(Subcommand, Debug)]
enum CalculateCommand {
    /// Calculate the visual bounds of one control from declared bounds.
    Form {
        #[command(subcommand)]
        command: CalculateFormCommand,
    },
}

#[derive(Subcommand, Debug)]
enum CalculateFormCommand {
    /// Compute visual bounds from declared geometry.
    Geometry(GeometryArgs),
    /// Compute visual bounds and overlaps for all objects of a form page.
    Layout(LayoutArgs),
}

#[derive(Args, Debug, Clone)]
struct GeometryArgs {
    #[arg(long, allow_hyphen_values = true)]
    left: i64,
    #[arg(long, allow_hyphen_values = true)]
    top: i64,
    #[arg(long)]
    width: i64,
    #[arg(long)]
    height: i64,
    #[arg(long)]
    border: bool,
    #[arg(long, default_value_t = 0)]
    radius: i64,
    #[arg(long)]
    focusable: bool,
    #[arg(long)]
    scrollbar_vertical: bool,
    /// Use live rendering offsets (default). --editor selects Form Editor offsets.
    #[arg(long)]
    editor: bool,
    /// Use live rendering offsets.
    #[arg(long)]
    live: bool,
    /// Compute declared dimensions for a desired visual size.
    #[arg(long, value_names = ["WIDTH", "HEIGHT"], num_args = 2)]
    solve: Option<Vec<i64>>,
}

#[derive(Args, Debug, Clone)]
struct LayoutArgs {
    #[arg(long)]
    input: PathBuf,
    #[arg(long, default_value_t = 1)]
    page: i64,
    #[arg(long)]
    live: bool,
    #[arg(long)]
    editor: bool,
    #[arg(long)]
    css_border: bool,
    #[arg(long, default_value_t = 0)]
    css_radius: i64,
}

#[derive(Subcommand, Debug)]
enum ConfigCommand {
    Show,
}

fn main() {
    // Clap owns --help, --version and argument errors (usage exit code 2).
    let cli = Cli::parse();
    let parsed = options_from(&cli);
    let error_format = parsed.as_ref().map(|o| o.format).unwrap_or_else(|_| {
        cli.format
            .as_deref()
            .and_then(Format::parse)
            .unwrap_or(Format::Summary)
    });
    let code = match parsed.and_then(|options| run(cli, options)) {
        Ok(code) => code,
        Err(err) => {
            // JSON errors are emitted to stdout as machine-readable data. Other
            // modes write diagnostics to stderr and never write partial payload.
            let format = error_format;
            if format == Format::Json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&err.to_json("json")).unwrap_or_default()
                );
            } else {
                eprintln!("error: {err}");
            }
            if format == Format::Raw && std::env::var("4DREF_VERBOSE").is_ok() {
                eprintln!("exit code: {}", err.code);
            }
            err.code
        }
    };
    std::process::exit(code);
}

// Dispatch and command handlers are appended below.

fn options_from(cli: &Cli) -> Result<Options> {
    let format = match (&cli.format, std::env::var("4DREF_FORMAT").ok()) {
        (Some(s), _) => Format::parse(s),
        (None, Some(s)) => Format::parse(&s),
        (None, None) => Some(Format::Summary),
    }
    .ok_or_else(|| AppError::usage("Unknown output format. Use summary, json or raw."))?;
    let max_tokens = cli.max_tokens.or_else(|| {
        std::env::var("4DREF_MAX_TOKENS")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
    });
    let tokenizer = cli
        .tokenizer
        .clone()
        .or_else(|| std::env::var("4DREF_TOKENIZER").ok())
        .unwrap_or_else(|| "heuristic".to_string());
    if tokenizer != "heuristic" {
        return Err(AppError::usage(format!(
            "Tokenizer profile '{tokenizer}' is not available in this release. Only 'heuristic' is supported."
        ))
        .with_suggestion("Use --tokenizer heuristic. Token counts are documented estimates, not model-specific tokenizer results."));
    }
    Ok(Options {
        format,
        max_tokens,
        tokenizer,
        quiet: cli.quiet,
        verbose: cli.verbose,
    })
}

fn emit(options: &Options, value: &Value, summary: &str, raw: Option<&[u8]>) -> Result<()> {
    output::print_rendered(output::PrintArgs {
        options,
        value,
        summary,
        raw,
    })
}

fn run(cli: Cli, options: Options) -> Result<i32> {
    match cli.command {
        Command::Version => {
            let value = json!({
                "name": "4dref",
                "version": env!("CARGO_PKG_VERSION"),
                "dataSnapshot": registry::DATA_SNAPSHOT,
                "references": registry::references().iter().map(|r| r.id).collect::<Vec<_>>(),
            });
            let summary = format!(
                "4dref {}\nembedded reference snapshot: {}\nreferences: form, catalog",
                env!("CARGO_PKG_VERSION"),
                registry::DATA_SNAPSHOT
            );
            emit(&options, &value, &summary, None)?;
            Ok(EXIT_OK)
        }
        Command::Doctor => {
            let (value, summary, code) = config::doctor()?;
            emit(&options, &value, &summary, None)?;
            Ok(code)
        }
        Command::List { kind } => handle_list(&options, kind),
        Command::Schema { command } => handle_schema(&options, command),
        Command::Form { command } => handle_form(&options, command),
        Command::Catalog { command } => handle_catalog(&options, command),
        Command::Settings { command } => handle_settings(&options, command),
        Command::Search { command } => handle_search(&options, command),
        Command::Command { name } => {
            let (value, summary) = language::command_lookup(&name)?;
            emit(&options, &value, &summary, None)?;
            Ok(EXIT_OK)
        }
        Command::Class { name } => {
            let (value, summary) = language::class_lookup(&name)?;
            emit(&options, &value, &summary, None)?;
            Ok(EXIT_OK)
        }
        Command::Member { name } => {
            let (value, summary) = language::member_lookup(&name)?;
            emit(&options, &value, &summary, None)?;
            Ok(EXIT_OK)
        }
        Command::Compatibility { name, version } => {
            let value = compat::lookup(&name, Some(&version));
            emit(&options, &value, &compat::summary(&value), None)?;
            Ok(EXIT_OK)
        }
        Command::Introduced { name } => {
            let (value, summary) = compat::introduced(&name);
            emit(&options, &value, &summary, None)?;
            Ok(EXIT_OK)
        }
        Command::Deprecated { name } => {
            let (value, summary) = compat::deprecated(&name);
            emit(&options, &value, &summary, None)?;
            Ok(EXIT_OK)
        }
        Command::Changes { since, until } => {
            let _ = compat::changes(&since, &until)?;
            Ok(EXIT_OK)
        }
        Command::Calculate { command } => handle_calculate(&options, command),
        Command::Config { command } => {
            match command {
                ConfigCommand::Show => {
                    let value = config::config_value(&options);
                    let summary = config::config_summary(&value);
                    emit(&options, &value, &summary, None)?;
                }
            }
            Ok(EXIT_OK)
        }
        Command::Describe { kind, name } => {
            if kind != "schema" {
                return Err(AppError::usage(format!(
                    "describe accepts only 'schema' as its kind, not '{kind}'"
                )));
            }
            describe_reference(&options, &name)
        }
    }
}

fn handle_settings(options: &Options, command: SettingsCommand) -> Result<i32> {
    let (value, summary) = match command {
        SettingsCommand::Get { file, at } => settings::get(&file, &at)?,
        SettingsCommand::Search { file, query, limit } => settings::search(&file, &query, limit)?,
    };
    emit(options, &value, &summary, None)?;
    Ok(EXIT_OK)
}

fn handle_list(options: &Options, kind: Option<ListKind>) -> Result<i32> {
    match kind.unwrap_or(ListKind::References) {
        ListKind::Schemas | ListKind::References => {
            let refs = registry::list_references_value();
            let mut summary = String::from("references:\n");
            for r in refs.as_array().unwrap() {
                summary.push_str(&format!(
                    "  {} — {} ({}, version {}, 4D versions: {})\n",
                    r["id"].as_str().unwrap_or("?"),
                    r["displayName"].as_str().unwrap_or("?"),
                    r["format"].as_str().unwrap_or("?"),
                    r["version"].as_str().unwrap_or("?"),
                    r["supported4dVersions"]
                        .as_array()
                        .map(|a| a
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", "))
                        .unwrap_or_default()
                ));
            }
            summary.push_str("Use: 4dref schema inspect <reference>");
            let value = json!({ "references": refs });
            emit(options, &value, &summary, None)?;
        }
        ListKind::Providers => {
            let providers: Vec<Value> = registry::PROVIDERS
                .iter()
                .map(|(name, status, description)| {
                    json!({ "name": name, "status": status, "description": description })
                })
                .collect();
            let mut summary = String::from("providers:\n");
            for p in &providers {
                summary.push_str(&format!(
                    "  {} [{}] — {}\n",
                    p["name"].as_str().unwrap_or("?"),
                    p["status"].as_str().unwrap_or("?"),
                    p["description"].as_str().unwrap_or("")
                ));
            }
            let value = json!({ "providers": providers });
            emit(options, &value, &summary, None)?;
        }
    }
    Ok(EXIT_OK)
}

fn handle_schema(options: &Options, command: SchemaCommand) -> Result<i32> {
    match command {
        SchemaCommand::List => handle_list(options, Some(ListKind::Schemas)),
        SchemaCommand::Describe { reference } => describe_reference(options, &reference),
        SchemaCommand::Inspect { reference } => inspect_reference(options, &reference),
        SchemaCommand::Get { reference, output } => {
            get_reference(options, &reference, output.as_deref())
        }
        SchemaCommand::Extract {
            reference,
            at,
            closure,
        } => extract_reference(options, &reference, &at, closure),
        SchemaCommand::Validate { reference, file } => {
            validate_reference(options, &reference, &file)
        }
    }
}

fn describe_reference(options: &Options, reference: &str) -> Result<i32> {
    let reference = registry::resolve_reference(reference)?;
    match reference.id {
        "form" => {
            let index = form::load()?;
            let value = form::describe(&index);
            let summary = form::describe_summary(&index);
            emit(options, &value, &summary, None)?;
        }
        "catalog" => {
            let dtd = catalog::load()?;
            let value = dtd.describe();
            let summary = dtd.describe_summary();
            emit(options, &value, &summary, None)?;
        }
        other => {
            return Err(AppError::corrupt(format!(
                "Reference '{other}' has no describe handler"
            )))
        }
    }
    Ok(EXIT_OK)
}

fn inspect_reference(options: &Options, reference: &str) -> Result<i32> {
    let reference = registry::resolve_reference(reference)?;
    match reference.id {
        "form" => {
            let index = form::load()?;
            let value = form::inspect(&index);
            let summary = form::inspect_summary(&index);
            emit(options, &value, &summary, None)?;
        }
        "catalog" => {
            let dtd = catalog::load()?;
            let value = dtd.inspect();
            let mut summary = String::new();
            summary.push_str("catalog — DTD\nroot element: base\n");
            summary.push_str(&format!(
                "declared elements ({}): {}\n",
                dtd.elements.len(),
                dtd.elements.keys().cloned().collect::<Vec<_>>().join(", ")
            ));
            summary.push_str(&format!(
                "external references: {}\n",
                dtd.parameter_entities
                    .iter()
                    .filter_map(|p| p.external.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            summary.push_str(
                "extract with: 4dref schema extract catalog --at elements.<name> --closure\n",
            );
            summary.push_str("query with: 4dref catalog element <name>\n");
            summary.push_str(
                "validation scope: DTD syntactic validity only, not 4D runtime acceptance.",
            );
            emit(options, &value, &summary, None)?;
        }
        other => {
            return Err(AppError::corrupt(format!(
                "Reference '{other}' has no inspect handler"
            )))
        }
    }
    Ok(EXIT_OK)
}

fn get_reference(
    options: &Options,
    reference: &str,
    output: Option<&std::path::Path>,
) -> Result<i32> {
    let reference = registry::resolve_reference(reference)?;
    registry::verify_embedded_integrity()?;
    match reference.id {
        "form" => {
            let content = std::str::from_utf8(registry::FORM_SCHEMA).unwrap_or("");
            let mut value = json!({
                "reference": "form",
                "format": "json-schema",
                "completeness": "complete-original",
                "version": reference.version,
                "checksum": { "algorithm": "sha256", "value": reference.checksum },
                "source": reference.source,
                "content": content,
            });
            if let Some(path) = output {
                std::fs::write(path, registry::FORM_SCHEMA).map_err(|e| {
                    AppError::usage(format!("Cannot write '{}': {e}", path.display()))
                })?;
                value["output"] = json!(path.display().to_string());
            }
            let summary = format!(
                "form — complete original JSON Schema\nbytes: {}\nchecksum: sha256 {}\n{}",
                registry::FORM_SCHEMA.len(),
                reference.checksum,
                output
                    .map(|p| format!("written to: {}", p.display()))
                    .unwrap_or_else(
                        || "Use --format raw to print the exact original source.".into()
                    )
            );
            if output.is_some() && options.format == Format::Raw {
                return Ok(EXIT_OK);
            }
            emit(options, &value, &summary, Some(registry::FORM_SCHEMA))?;
        }
        "catalog" => {
            let files = [
                (
                    "base.dtd",
                    registry::CATALOG_BASE_DTD,
                    registry::CATALOG_BASE_CHECKSUM,
                ),
                (
                    "common.dtd",
                    registry::CATALOG_COMMON_DTD,
                    registry::CATALOG_COMMON_CHECKSUM,
                ),
                (
                    "base_core.dtd",
                    registry::CATALOG_CORE_DTD,
                    registry::CATALOG_CORE_CHECKSUM,
                ),
            ];
            let file_values: Vec<Value> = files
                .iter()
                .map(|(name, bytes, sum)| {
                    json!({
                        "name": name,
                        "bytes": bytes.len(),
                        "checksum": { "algorithm": "sha256", "value": sum },
                        "content": std::str::from_utf8(bytes).unwrap_or(""),
                    })
                })
                .collect();
            let mut value = json!({
                "reference": "catalog",
                "format": "dtd",
                "completeness": "complete-original-multifile",
                "version": reference.version,
                "files": file_values,
                "dependencies": reference.dependencies,
                "source": reference.source,
                "note": "The DTD is a three-file set. base.dtd is the entry point.",
            });
            let raw_bundle = catalog_bundle(&files);
            if let Some(path) = output {
                if path.extension().is_some() {
                    return Err(AppError::usage(format!(
                        "A DTD reference is a directory of three files; output path '{}' must be a directory, not a file.",
                        path.display()
                    ))
                    .with_suggestion("Pass a directory path, for example --output ./catalog-dtd"));
                }
                std::fs::create_dir_all(path).map_err(|e| {
                    AppError::usage(format!("Cannot create directory '{}': {e}", path.display()))
                })?;
                for (name, bytes, _) in &files {
                    std::fs::write(path.join(name), bytes).map_err(|e| {
                        AppError::usage(format!(
                            "Cannot write '{}': {e}",
                            path.join(name).display()
                        ))
                    })?;
                }
                value["outputDirectory"] = json!(path.display().to_string());
            }
            let summary = format!(
                "catalog — complete original DTD set\nfiles: base.dtd ({} B), common.dtd ({} B), base_core.dtd ({} B)\nbase.dtd checksum: sha256 {}\n{}\nnote: for --format raw, files are concatenated in order with file-boundary comments; use --output <directory> to write exact separate files.",
                registry::CATALOG_BASE_DTD.len(),
                registry::CATALOG_COMMON_DTD.len(),
                registry::CATALOG_CORE_DTD.len(),
                registry::CATALOG_BASE_CHECKSUM,
                output.map(|p| format!("written to: {}", p.display())).unwrap_or_else(|| "Use --output <directory> for exact original files.".into())
            );
            if output.is_some() && options.format == Format::Raw {
                return Ok(EXIT_OK);
            }
            emit(options, &value, &summary, Some(&raw_bundle))?;
        }
        other => {
            return Err(AppError::corrupt(format!(
                "Reference '{other}' has no get handler"
            )))
        }
    }
    Ok(EXIT_OK)
}

fn catalog_bundle(files: &[(&str, &[u8], &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, bytes, _) in files {
        out.extend_from_slice(format!("\n<!-- ==== 4dref file: {name} ==== -->\n").as_bytes());
        out.extend_from_slice(bytes);
        if !bytes.ends_with(b"\n") {
            out.push(b'\n');
        }
    }
    out
}

fn extract_reference(options: &Options, reference: &str, at: &str, closure: bool) -> Result<i32> {
    let reference = registry::resolve_reference(reference)?;
    match reference.id {
        "form" => {
            if closure {
                return Err(AppError::usage("--closure applies only to DTD references; form extraction returns the exact JSON subtree by pointer."));
            }
            let index = form::load()?;
            let value = form::extract(&index, at)?;
            let raw = serde_json::to_vec_pretty(&value["value"])
                .map_err(|e| AppError::internal(format!("Could not serialise extraction: {e}")))?;
            let mut raw = raw;
            raw.push(b'\n');
            let len = serde_json::to_string(&value["value"])
                .map(|s| s.len())
                .unwrap_or(0);
            let summary = format!(
                "form extraction at {} (JSON Pointer {})\ncompleteness: exact subtree, not standalone unless self-contained\nbytes: {}\nUse --format json to receive the pointer, kind and completeness alongside the value.",
                at,
                value["pointer"].as_str().unwrap_or(""),
                len
            );
            emit(options, &value, &summary, Some(&raw))?;
        }
        "catalog" => {
            let dtd = catalog::load()?;
            let pointer = at.trim_start_matches('/');
            if let Some(name) = pointer.strip_prefix("entities.") {
                let Some(entity) = dtd.entities.get(name) else {
                    return Err(AppError::unknown_reference(
                        name,
                        &dtd.entities.keys().map(String::as_str).collect::<Vec<_>>(),
                    ));
                };
                let value = json!({
                    "reference": "catalog",
                    "entity": entity.name,
                    "kind": "entity-declaration",
                    "completeness": "partial-informational-fragment",
                    "declaration": entity.raw,
                    "source": { "file": entity.file, "line": entity.line },
                });
                let raw = format!("{}\n", entity.raw);
                let summary = format!("catalog entity {}\n{}", entity.name, entity.raw);
                emit(options, &value, &summary, Some(raw.as_bytes()))?;
            } else {
                let name = pointer
                    .strip_prefix("elements.")
                    .or_else(|| pointer.strip_prefix("element."))
                    .unwrap_or(pointer);
                let value = dtd.extract(name, closure)?;
                let raw = format!("{}\n", value["declaration"].as_str().unwrap_or(""));
                let summary = format!(
                    "catalog extraction {}\ncompleteness: {}\n\n{}",
                    value["element"].as_str().unwrap_or(name),
                    value["completeness"].as_str().unwrap_or(""),
                    value["declaration"].as_str().unwrap_or("")
                );
                emit(options, &value, &summary, Some(raw.as_bytes()))?;
            }
        }
        other => {
            return Err(AppError::corrupt(format!(
                "Reference '{other}' has no extract handler"
            )))
        }
    }
    Ok(EXIT_OK)
}

fn validate_reference(options: &Options, reference: &str, file: &std::path::Path) -> Result<i32> {
    let reference = registry::resolve_reference(reference)?;
    let outcome = match reference.id {
        "form" => validate::validate_form(&form::load()?, file)?,
        "catalog" => validate::validate_catalog(&catalog::load()?, file)?,
        other => {
            return Err(AppError::corrupt(format!(
                "Reference '{other}' has no validate handler"
            )))
        }
    };
    emit(options, &outcome.value, &outcome.summary, None)?;
    Ok(EXIT_OK)
}

fn handle_form(options: &Options, command: FormCommand) -> Result<i32> {
    let index = form::load()?;
    match command {
        FormCommand::Properties { object } => {
            if let Some(object) = object {
                let (canonical, flat) = index.object(&object)?;
                let names: Vec<&String> = flat.properties.keys().collect();
                let value = json!({
                    "object": canonical,
                    "propertyCount": names.len(),
                    "required": flat.required.iter().collect::<Vec<_>>(),
                    "properties": names.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
                    "note": "Use 4dref form property <object>.<name> for type, enum, constraints, description and provenance."
                });
                let summary = format!(
                    "{} — {} properties{}\n{}\nrequired: {}",
                    canonical,
                    names.len(),
                    "",
                    names
                        .iter()
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    if flat.required.is_empty() {
                        "none declared".to_string()
                    } else {
                        flat.required.iter().cloned().collect::<Vec<_>>().join(", ")
                    }
                );
                emit(options, &value, &summary, None)?;
            } else {
                let value = json!({
                    "reference": "form",
                    "formLevelProperties": form::form_root_properties(&index),
                    "objectTypes": form::object_names(&index),
                    "note": "form-level properties apply to the form object itself. Query an object with: 4dref form properties <object>."
                });
                let summary = format!(
                    "form-level properties ({}): {}\nobject types ({}): {}\nUse: 4dref form properties <object>",
                    index.root_flat.properties.len(),
                    form::form_root_properties(&index).join(", "),
                    index.objects.len(),
                    form::object_names(&index).join(", ")
                );
                emit(options, &value, &summary, None)?;
            }
        }
        FormCommand::Property { name } => match index.property(&name) {
            Ok(m) => {
                let value = m.info(&index);
                let summary = format_property(&value);
                emit(options, &value, &summary, None)?;
            }
            Err(e) if e.kind == "property_is_object" => {
                return object_info(options, &index, &name);
            }
            Err(e) => return Err(e),
        },
        FormCommand::Object { name } => {
            object_info(options, &index, &name)?;
        }
        FormCommand::Enum { property } => {
            let value = form::enumerate_property(&index, &property)?;
            let values = value["values"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|v| match v {
                            Value::String(s) => s.clone(),
                            v => v.to_string(),
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let summary = format!(
                "{}.{} declared values: {}",
                value["object"].as_str().unwrap_or(""),
                value["property"].as_str().unwrap_or(""),
                values.join(", ")
            );
            emit(options, &value, &summary, None)?;
        }
    }
    Ok(EXIT_OK)
}

fn object_info(options: &Options, index: &form::FormIndex, name: &str) -> Result<i32> {
    let (canonical, flat) = index.object(name)?;
    let required: Vec<&String> = flat.required.iter().collect();
    let value = json!({
        "name": canonical,
        "kind": "form-object-type",
        "propertyCount": flat.properties.len(),
        "required": required,
        "properties": flat.properties.keys().collect::<Vec<_>>(),
        "description": index.root.pointer(&format!("/definitions/{canonical}"))
            .and_then(|v| v.get("description")).cloned().unwrap_or(Value::Null),
        "note": "This is an object type, not a property. Use form property <object>.<property> for a specific property.",
        "source": { "reference": "form", "pointer": format!("#/definitions/{canonical}") }
    });
    let summary = format!(
        "{} — form object type ({} properties)\n{}\nrequired: {}\nproperties: {}",
        canonical,
        flat.properties.len(),
        value["description"].as_str().unwrap_or(""),
        if required.is_empty() {
            "none declared".to_string()
        } else {
            required
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        },
        flat.properties
            .keys()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    );
    emit(options, &value, &summary, None)?;
    Ok(EXIT_OK)
}

fn format_property(info: &Value) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{}.{} — {}",
        info["object"].as_str().unwrap_or("?"),
        info["name"].as_str().unwrap_or("?"),
        info["type"].as_str().unwrap_or("unspecified type")
    ));
    if info["required"].as_bool().unwrap_or(false) {
        out.push_str(" (required)");
    }
    out.push('\n');
    if let Some(desc) = info.get("description").and_then(Value::as_str) {
        out.push_str(&format!("description: {desc}\n"));
    }
    if let Some(comment) = info.get("comment").and_then(Value::as_str) {
        out.push_str(&format!("comment: {comment}\n"));
    }
    if !info["allowedValues"].is_null() {
        out.push_str(&format!(
            "values: {}\n",
            info["allowedValues"]
                .as_array()
                .map(|a| a
                    .iter()
                    .map(|v| match v {
                        Value::String(s) => s.clone(),
                        v => v.to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(", "))
                .unwrap_or_default()
        ));
    }
    if !info["default"].is_null() {
        out.push_str(&format!("default: {}\n", info["default"]));
    }
    if let Some(constraints) = info["constraints"].as_object() {
        if !constraints.is_empty() {
            out.push_str(&format!(
                "constraints: {}\n",
                serde_json::to_string(constraints).unwrap_or_default()
            ));
        }
    }
    if let Some(refs) = info["relatedDefinitions"].as_array() {
        if !refs.is_empty() {
            out.push_str(&format!(
                "related definitions: {}\n",
                refs.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    out.push_str("version availability: unknown (the bundled schema records no property introduction versions)\n");
    out.push_str("source: embedded form schema; pointer available with --format json");
    out
}

fn handle_catalog(options: &Options, command: CatalogCommand) -> Result<i32> {
    let dtd = catalog::load()?;
    match command {
        CatalogCommand::Elements => {
            let elements = dtd.elements();
            let value = json!({ "reference": "catalog", "elements": elements });
            let mut summary = format!("Catalog DTD elements ({})\n", elements.len());
            for e in &elements {
                summary.push_str(&format!(
                    "  {:<18} {}  [{} attrs] {}\n",
                    e["name"].as_str().unwrap_or("?"),
                    e["contentModel"].as_str().unwrap_or(""),
                    e["attributeCount"].as_i64().unwrap_or(0),
                    e["children"]
                        .as_array()
                        .map(|a| a
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(" "))
                        .unwrap_or_default()
                ));
            }
            emit(options, &value, &summary, None)?;
        }
        CatalogCommand::Element { name } => {
            let value = dtd.element_info(&name)?;
            let mut summary = format!(
                "{} — {}\nchildren: {}\nattributes ({}):",
                value["name"].as_str().unwrap_or("?"),
                value["contentModel"].as_str().unwrap_or(""),
                value["permittedChildren"]
                    .as_array()
                    .map(|a| a
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", "))
                    .unwrap_or_default(),
                value["attributes"].as_array().map(|a| a.len()).unwrap_or(0)
            );
            for a in value["attributes"].as_array().unwrap() {
                summary.push_str(&format!(
                    "\n  {}: {}{} [{}]",
                    a["name"].as_str().unwrap_or("?"),
                    a["type"].as_str().unwrap_or("?"),
                    if a["required"].as_bool().unwrap_or(false) {
                        " REQUIRED"
                    } else {
                        ""
                    },
                    a["default"].as_str().unwrap_or("")
                ));
            }
            summary.push_str("\nversion availability: unknown\nvalidation scope: DTD syntactic validity only, not 4D runtime acceptance");
            emit(options, &value, &summary, None)?;
        }
        CatalogCommand::Attributes { element } => {
            let attrs = dtd.attributes(&element)?;
            let canonical = dtd.element(&element)?.name.clone();
            let value =
                json!({ "reference": "catalog", "element": canonical, "attributes": attrs });
            let mut summary = format!("{} attributes ({})\n", canonical, attrs.len());
            for a in &attrs {
                summary.push_str(&format!(
                    "  {:<24} {:<22} {}{}\n",
                    a["name"].as_str().unwrap_or("?"),
                    a["type"].as_str().unwrap_or("?"),
                    if a["required"].as_bool().unwrap_or(false) {
                        "required"
                    } else {
                        a["default"].as_str().unwrap_or("")
                    },
                    a["enumeration"]
                        .as_array()
                        .map(|e| format!(
                            "  values: {}",
                            e.iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                        .unwrap_or_default()
                ));
            }
            emit(options, &value, &summary, None)?;
        }
        CatalogCommand::Entities => {
            let entities = dtd.entities();
            let value = json!({ "reference": "catalog", "entities": entities });
            let mut summary = format!("Catalog DTD entities ({})\n", entities.len());
            for e in &entities {
                summary.push_str(&format!(
                    "  {:<24} {}{} [{}/{}]\n",
                    e["name"].as_str().unwrap_or("?"),
                    if e["parameter"].as_bool().unwrap_or(false) {
                        "% parameter entity"
                    } else {
                        "general entity"
                    },
                    e["external"]
                        .as_str()
                        .map(|x| format!(" -> {x}"))
                        .unwrap_or_default(),
                    e["source"]["file"].as_str().unwrap_or("?"),
                    e["source"]["line"].as_i64().unwrap_or(0)
                ));
            }
            emit(options, &value, &summary, None)?;
        }
        CatalogCommand::Extract { element, closure } => {
            let value = dtd.extract(&element, closure)?;
            let raw = format!("{}\n", value["declaration"].as_str().unwrap_or(""));
            let summary = format!(
                "catalog extract {}\ncompleteness: {}\n\n{}",
                value["element"].as_str().unwrap_or(&element),
                value["completeness"].as_str().unwrap_or(""),
                value["declaration"].as_str().unwrap_or("")
            );
            emit(options, &value, &summary, Some(raw.as_bytes()))?;
        }
    }
    Ok(EXIT_OK)
}

fn handle_search(options: &Options, command: SearchCommand) -> Result<i32> {
    match command {
        SearchCommand::Form { query, kind, limit } => {
            if limit == 0 {
                return Err(AppError::usage("--limit must be at least 1"));
            }
            let index = form::load()?;
            let (value, summary) =
                search::form_search(&index, query.as_deref(), kind.as_deref(), limit)?;
            emit(options, &value, &summary, None)?;
        }
        SearchCommand::Language { query, limit } => {
            if limit == 0 {
                return Err(AppError::usage("--limit must be at least 1"));
            }
            let (value, summary) = language::search(&query, limit)?;
            emit(options, &value, &summary, None)?;
        }
    }
    Ok(EXIT_OK)
}

fn handle_calculate(options: &Options, command: CalculateCommand) -> Result<i32> {
    match command {
        CalculateCommand::Form { command } => match command {
            CalculateFormCommand::Geometry(args) => {
                if args.editor && args.live {
                    return Err(AppError::usage(
                        "--editor and --live are mutually exclusive",
                    ));
                }
                if args.solve.is_some() && args.editor && args.live {
                    return Err(AppError::usage(
                        "--editor and --live are mutually exclusive",
                    ));
                }
                let props = calc::ControlProps {
                    border: args.border,
                    radius: args.radius,
                    focusable: args.focusable,
                    scrollbar_v: args.scrollbar_vertical,
                };
                if let Some(solve) = args.solve {
                    if solve.len() != 2 {
                        return Err(AppError::usage(
                            "--solve requires exactly two values: WIDTH HEIGHT",
                        ));
                    }
                    let live = !args.editor;
                    let (value, summary) = calc::solve(solve[0], solve[1], props, live)?;
                    emit(options, &value, &summary, None)?;
                } else {
                    let live = !args.editor;
                    let b = calc::Box4 {
                        left: args.left,
                        top: args.top,
                        width: args.width,
                        height: args.height,
                    };
                    let (value, summary) = calc::geometry(b, props, live)?;
                    emit(options, &value, &summary, None)?;
                }
            }
            CalculateFormCommand::Layout(args) => {
                if args.live && args.editor {
                    return Err(AppError::usage(
                        "--live and --editor are mutually exclusive",
                    ));
                }
                let bytes = std::fs::read(&args.input).map_err(|e| {
                    AppError::usage(format!("Cannot read form '{}': {e}", args.input.display()))
                })?;
                let form_value: Value = serde_json::from_slice(&bytes).map_err(|e| {
                    AppError::validation(format!("{} is not valid JSON: {e}", args.input.display()))
                })?;
                let live = args.live;
                let outcome = calc::layout(
                    &args.input.display().to_string(),
                    &form_value,
                    args.page,
                    live,
                    args.css_border,
                    args.css_radius,
                )?;
                emit(options, &outcome.value, &outcome.summary, None)?;
                if outcome.overlap_count > 0 {
                    return Ok(EXIT_VALIDATION);
                }
            }
        },
    }
    Ok(EXIT_OK)
}
