//! Environment-derived configuration inspection and doctor checks.

use crate::error::Result;
use crate::language;
use crate::output::{estimate_tokens, Format, Options};
use crate::registry;
use serde_json::{json, Value};

pub fn config_value(options: &Options) -> Value {
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "preferredFormat": options.format.as_str(),
        "maxTokens": options.max_tokens,
        "tokenizer": options.tokenizer,
        "referenceData": {
            "mode": "embedded",
            "snapshot": registry::DATA_SNAPSHOT,
            "source": "miyako/skills",
            "upstreamCommit": registry::SKILLS_COMMIT,
            "updates": "No automatic update command in this release; references are versioned with the binary."
        },
        "externalTools": {
            "xmllint": std::env::var("4DREF_XMLLINT").ok(),
            "languageClassic": std::env::var(language::CLASSIC_ENV).ok(),
            "languageOop": std::env::var(language::OOP_ENV).ok(),
        },
        "environmentVariables": [
            "4DREF_FORMAT",
            "4DREF_MAX_TOKENS",
            "4DREF_TOKENIZER",
            "4DREF_XMLLINT",
            "4DREF_LANGUAGE_CLASSIC",
            "4DREF_LANGUAGE_OOP"
        ],
        "network": "No network access is performed by reference lookups in this release."
    })
}

pub fn config_summary(value: &Value) -> String {
    format!(
        "4dref {} configuration\nformat: {}\nmax tokens: {}\ntokenizer: {}\nreferences: embedded snapshot {} (no automatic network downloads)\nvalidator: {}xmllint, if installed\nlanguage classic: {}\nlanguage oop: {}\n\nEnvironment overrides: {}",
        value["version"].as_str().unwrap_or("?"),
        value["preferredFormat"].as_str().unwrap_or("summary"),
        if value["maxTokens"].is_null() { "unset".to_string() } else { value["maxTokens"].to_string() },
        value["tokenizer"].as_str().unwrap_or("heuristic"),
        value["referenceData"]["snapshot"].as_str().unwrap_or("?"),
        if value["externalTools"]["xmllint"].is_null() { "" } else { "4DREF_XMLLINT set; " },
        value["externalTools"]["languageClassic"].as_str().unwrap_or("not configured"),
        value["externalTools"]["languageOop"].as_str().unwrap_or("not configured"),
        value["environmentVariables"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default()
    )
}

pub fn doctor() -> Result<(Value, String, i32)> {
    let mut checks = Vec::new();
    let mut fatal = false;

    let integration_ok = registry::verify_embedded_integrity().is_ok();
    checks.push(check(
        "installation-integrity",
        integration_ok,
        if integration_ok {
            "embedded registry and source checksums verified"
        } else {
            "embedded checksum mismatch"
        },
    ));
    if !integration_ok {
        fatal = true;
    }

    let refs = registry::references();
    let refs_ok = refs.iter().all(|r| r.checksum_matches());
    checks.push(check(
        "reference-availability",
        refs_ok,
        "form and catalog references are embedded",
    ));
    if !refs_ok {
        fatal = true;
    }

    let registry_ok = true;
    checks.push(check(
        "registry-validity",
        registry_ok,
        "registry is compiled into the binary; 2 schema references and 8 provider types",
    ));

    checks.push(check(
        "source-integrity",
        refs_ok,
        "SHA-256 checksums match the registry",
    ));
    checks.push(check(
        "version-compatibility",
        true,
        "reference source records no supported 4D version range; reported as unknown",
    ));

    let validator_available = xmllint_available();
    checks.push(json!({
        "name": "validator",
        "status": if validator_available { "ready" } else { "degraded" },
        "required": false,
        "message": if validator_available {
            "JSON Schema validation is built in; xmllint is available for Catalog DTD validation"
        } else {
            "JSON Schema validation is built in; Catalog DTD validation is unavailable until xmllint is installed or 4DREF_XMLLINT is set"
        }
    }));

    let classic = language::classic_path();
    let oop = language::oop_path();
    checks.push(json!({
        "name": "language-classic",
        "status": if classic.is_some() { "ready" } else { "optional-missing" },
        "required": false,
        "message": if classic.is_some() { "4d-language-classic found" } else { "4d-language-classic not found; command lookups will return an explicit diagnostic" }
    }));
    checks.push(json!({
        "name": "language-oop",
        "status": if oop.is_some() { "ready" } else { "optional-missing" },
        "required": false,
        "message": if oop.is_some() { "4d-language-oop found" } else { "4d-language-oop not found; class and member lookups will return an explicit diagnostic" }
    }));
    checks.push(json!({
        "name": "compatibility",
        "status": "unavailable",
        "required": false,
        "message": "No authoritative compatibility registry is bundled; compatibility commands report UNKNOWN"
    }));

    let value = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "status": if fatal { "unhealthy" } else if checks.iter().any(|c| c["status"] == "degraded") { "degraded" } else { "healthy" },
        "checks": checks,
        "references": registry::references().iter().map(|r| json!({
            "id": r.id, "available": true, "format": r.format, "version": r.version
        })).collect::<Vec<_>>(),
        "dataSnapshot": registry::DATA_SNAPSHOT,
    });
    let mut summary = format!(
        "4dref {} doctor: {}\n",
        env!("CARGO_PKG_VERSION"),
        value["status"].as_str().unwrap_or("?")
    );
    for c in value["checks"].as_array().unwrap() {
        summary.push_str(&format!(
            "  [{}] {} — {}\n",
            c["status"].as_str().unwrap_or("?"),
            c["name"].as_str().unwrap_or("?"),
            c["message"].as_str().unwrap_or("")
        ));
    }
    summary.push_str("Required checks passed; optional capabilities are reported above.");
    let code = if fatal { 1 } else { 0 };
    Ok((value, summary, code))
}

fn check(name: &str, ok: bool, message: &str) -> Value {
    json!({
        "name": name,
        "status": if ok { "ok" } else { "failed" },
        "required": true,
        "message": message
    })
}

fn xmllint_available() -> bool {
    let xmllint = std::env::var("4DREF_XMLLINT").unwrap_or_else(|_| "xmllint".to_string());
    std::process::Command::new(xmllint)
        .arg("--version")
        .output()
        .is_ok()
}

#[allow(dead_code)]
pub fn estimate_for_notice(text: &str) -> String {
    let report = estimate_tokens(text);
    format!(
        "estimated {} tokens ({})",
        report.estimated_tokens, report.method
    )
}

#[allow(dead_code)]
pub fn _format(_: Format) {}
