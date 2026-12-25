//! Validation integrations. JSON Schema is validated in-process; Catalog DTD
//! validation delegates to an installed xmllint (libxml2) and never reports
//! semantic 4D validity.

use crate::catalog::Dtd;
use crate::error::{AppError, Result, EXIT_EXTERNAL_TOOL, EXIT_VALIDATION};
use crate::form::FormIndex;
use crate::registry::{CATALOG_BASE_DTD, CATALOG_COMMON_DTD, CATALOG_CORE_DTD};
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

pub struct ValidationOutcome {
    pub value: Value,
    pub summary: String,
}

pub fn validate_form(index: &FormIndex, path: &Path) -> Result<ValidationOutcome> {
    let bytes = std::fs::read(path)
        .map_err(|e| AppError::usage(format!("Cannot read form file '{}': {e}", path.display())))?;
    let instance: Value = match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(e) => {
            return Err(AppError::new(
                EXIT_VALIDATION,
                "parse_failure",
                format!("{} is not valid JSON: {e}", path.display()),
            )
            .with_details(json!({
                "valid": false,
                "stage": "parse",
                "validationScope": "JSON syntax only; schema validation was not attempted",
                "file": path.display().to_string(),
            })));
        }
    };
    let validator = jsonschema::validator_for(&index.root).map_err(|e| {
        AppError::corrupt(format!(
            "Embedded Form JSON Schema could not be compiled: {e}"
        ))
    })?;
    let mut diagnostics = Vec::new();
    for error in validator.iter_errors(&instance) {
        diagnostics.push(json!({
            "code": "json-schema",
            "severity": "error",
            "location": error.instance_path.to_string(),
            "schemaPath": error.schema_path.to_string(),
            "property": error.instance_path.to_string().split('/').next_back().unwrap_or(""),
            "message": error.to_string(),
            "source": "form",
        }));
    }
    let valid = diagnostics.is_empty();
    let value = json!({
        "valid": valid,
        "file": path.display().to_string(),
        "reference": "form",
        "stage": "schema",
        "validationScope": "JSON Schema structural validation only; not a 4D runtime acceptance test",
        "diagnostics": diagnostics,
        "errorCount": if valid { 0 } else { validator.iter_errors(&instance).count() },
    });
    let summary = if valid {
        format!(
            "VALID (JSON Schema structural validation)\nfile: {}\nreference: form\nnote: this does not prove that 4D will accept the form at runtime.",
            path.display()
        )
    } else {
        let mut s = format!(
            "INVALID (JSON Schema structural validation)\nfile: {}\n",
            path.display()
        );
        for d in value["diagnostics"].as_array().unwrap() {
            s.push_str(&format!(
                "- {}: {}\n",
                d["location"].as_str().unwrap_or(""),
                d["message"].as_str().unwrap_or("")
            ));
        }
        s.push_str("note: schema validation only; runtime semantic validation was not performed.");
        s
    };
    if valid {
        Ok(ValidationOutcome { value, summary })
    } else {
        Err(AppError::new(EXIT_VALIDATION, "validation_failure", format!("Form validation failed: {}", path.display()))
            .with_details(json!({
                "valid": false,
                "stage": "schema",
                "validationScope": "JSON Schema structural validation only; not a 4D runtime acceptance test",
                "file": path.display().to_string(),
                "diagnostics": value["diagnostics"],
            })))
    }
}

pub fn validate_catalog(_dtd: &Dtd, path: &Path) -> Result<ValidationOutcome> {
    let bytes = std::fs::read(path).map_err(|e| {
        AppError::usage(format!(
            "Cannot read catalog file '{}': {e}",
            path.display()
        ))
    })?;
    // Stage 1: XML well-formedness. This is deliberately reported as its own
    // stage and never as DTD validity.
    let text = std::str::from_utf8(&bytes).unwrap_or("");
    let parse_options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    if let Err(e) = roxmltree::Document::parse_with_options(text, parse_options) {
        return Err(AppError::new(
            EXIT_VALIDATION,
            "parse_failure",
            format!("{} is not well-formed XML: {e}", path.display()),
        )
        .with_details(json!({
            "valid": false,
            "stage": "parse",
            "validationScope": "XML well-formedness only; DTD validation was not attempted",
            "file": path.display().to_string(),
        })));
    }

    let xmllint = std::env::var("4DREF_XMLLINT").unwrap_or_else(|_| "xmllint".to_string());
    let probe = Command::new(&xmllint).arg("--version").output();
    let available = probe.is_ok();
    if !available {
        return Err(AppError::new(
            EXIT_EXTERNAL_TOOL,
            "validation_capability_unavailable",
            "XML is well-formed, but DTD validation capability is unavailable: xmllint was not found.",
        )
        .with_suggestion(
            "Install libxml2 (xmllint) or set 4DREF_XMLLINT to its path, then retry. No DTD validity is claimed without it.",
        )
        .with_details(json!({
            "valid": null,
            "stage": "dtd",
            "validationScope": "XML well-formedness passed; DTD/schema validation was not performed",
            "file": path.display().to_string(),
        })));
    }

    // Stage 2: DTD validation against the embedded, checksum-verified DTD.
    let temp = std::env::temp_dir().join(format!(
        "4dref-dtd-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&temp)
        .map_err(|e| AppError::internal(format!("Cannot create temporary DTD directory: {e}")))?;
    for (name, bytes) in [
        ("base.dtd", CATALOG_BASE_DTD),
        ("base_core.dtd", CATALOG_CORE_DTD),
        ("common.dtd", CATALOG_COMMON_DTD),
    ] {
        std::fs::write(temp.join(name), bytes)
            .map_err(|e| AppError::internal(format!("Cannot stage DTD '{name}': {e}")))?;
    }
    let output = Command::new(&xmllint)
        .arg("--noout")
        .arg("--nonet")
        .arg("--dtdvalid")
        .arg(temp.join("base.dtd"))
        .arg(path)
        .output();
    let _ = std::fs::remove_dir_all(&temp);
    let output = output.map_err(|e| {
        AppError::external(format!("Could not run xmllint for DTD validation: {e}"))
    })?;
    if output.status.success() {
        let value = json!({
            "valid": true,
            "file": path.display().to_string(),
            "reference": "catalog",
            "stage": "dtd",
            "validationScope": "DTD syntactic validation only; not 4D runtime acceptance or semantic validation",
            "diagnostics": [],
            "errorCount": 0,
        });
        let summary = format!(
            "VALID (DTD syntactic validation)\nfile: {}\nreference: catalog\nnote: DTD validity is not a guarantee that 4D will accept the catalog at runtime. 4D-specific semantic constraints (for example UUID uniqueness) are not checked by the DTD.",
            path.display()
        );
        Ok(ValidationOutcome { value, summary })
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let diagnostics: Vec<Value> = stderr
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|line| {
                json!({
                    "code": "dtd",
                    "severity": "error",
                    "location": "",
                    "property": "",
                    "message": line.trim(),
                    "source": "catalog",
                })
            })
            .collect();
        Err(AppError::new(
            EXIT_VALIDATION,
            "validation_failure",
            format!("Catalog DTD validation failed: {}", path.display()),
        )
        .with_details(json!({
            "valid": false,
            "stage": "dtd",
            "validationScope": "DTD syntactic validation only; not 4D runtime acceptance or semantic validation",
            "file": path.display().to_string(),
            "diagnostics": diagnostics,
        })))
    }
}

#[allow(dead_code)]
fn _keep_imports() {
    let _ = EXIT_EXTERNAL_TOOL;
}
