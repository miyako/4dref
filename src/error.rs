//! Stable error and exit-code contract for the CLI.
//!
//! Codes are part of the public interface. Never renumber an existing code.

use serde_json::{json, Value};
use std::fmt;

pub const EXIT_OK: i32 = 0;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_UNKNOWN_REFERENCE: i32 = 3;
pub const EXIT_MISSING_REFERENCE: i32 = 4;
pub const EXIT_UNSUPPORTED: i32 = 5;
pub const EXIT_VALIDATION: i32 = 6;
pub const EXIT_EXTERNAL_TOOL: i32 = 7;
pub const EXIT_CORRUPT: i32 = 8;
pub const EXIT_NETWORK: i32 = 9;
pub const EXIT_INTERNAL: i32 = 10;
pub const EXIT_BUDGET: i32 = 11;

#[derive(Debug, Clone)]
pub struct AppError {
    pub code: i32,
    pub kind: &'static str,
    pub message: String,
    pub suggestion: Option<String>,
    pub details: Option<Value>,
}

impl AppError {
    pub fn new(code: i32, kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            kind,
            message: message.into(),
            suggestion: None,
            details: None,
        }
    }

    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestion = Some(suggestion.into());
        self
    }

    pub fn with_details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }

    pub fn unknown_reference(id: &str, available: &[&str]) -> Self {
        let list = available.join(", ");
        Self::new(
            EXIT_UNKNOWN_REFERENCE,
            "unknown_reference",
            format!("Unknown reference: {id}"),
        )
        .with_suggestion(format!(
            "Available references: {list}. Try: 4dref list references"
        ))
        .with_details(json!({ "reference": id, "available": available }))
    }

    pub fn missing_version(id: &str, requested: &str, available: &[String]) -> Self {
        Self::new(
            EXIT_MISSING_REFERENCE,
            "missing_reference",
            format!("Reference {id} has no version '{requested}'"),
        )
        .with_suggestion(format!(
            "Available versions: {}. Versions are never silently substituted.",
            available.join(", ")
        ))
        .with_details(json!({
            "reference": id,
            "requestedVersion": requested,
            "availableVersions": available
        }))
    }

    pub fn usage(message: impl Into<String>) -> Self {
        Self::new(EXIT_USAGE, "invalid_arguments", message)
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new(EXIT_UNSUPPORTED, "unsupported_operation", message)
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::new(EXIT_VALIDATION, "validation_failure", message)
    }

    pub fn external(message: impl Into<String>) -> Self {
        Self::new(EXIT_EXTERNAL_TOOL, "external_tool_failure", message)
    }

    pub fn corrupt(message: impl Into<String>) -> Self {
        Self::new(EXIT_CORRUPT, "corrupt_source", message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(EXIT_INTERNAL, "internal_error", message)
    }

    pub fn to_json(&self, format: &str) -> Value {
        let mut value = json!({
            "ok": false,
            "error": {
                "code": self.code,
                "kind": self.kind,
                "message": self.message,
            }
        });
        let err = &mut value["error"];
        if let Some(s) = &self.suggestion {
            err["suggestion"] = json!(s);
        }
        if let Some(d) = &self.details {
            err["details"] = d.clone();
        }
        // `format` is accepted for symmetry with the success envelope; the error
        // shape itself is stable in both JSON and summary modes.
        let _ = format;
        value
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", self.message)?;
        if let Some(s) = &self.suggestion {
            write!(f, "\n{s}")?;
        }
        Ok(())
    }
}

impl std::error::Error for AppError {}

pub type Result<T> = std::result::Result<T, AppError>;
