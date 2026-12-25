//! Version/compatibility query surface.
//!
//! This release bundles no authoritative compatibility records. The commands
//! still exist with a stable shape and report UNKNOWN explicitly; absence of a
//! deprecation notice is never treated as proof of support.

use crate::error::{AppError, Result};
use serde_json::{json, Value};

const REASON: &str = "No authoritative compatibility records are bundled in this release. Availability is unknown, not 'supported'.";

pub fn lookup(name: &str, version: Option<&str>) -> Value {
    json!({
        "name": name,
        "requestedVersion": version,
        "availability": "unknown",
        "introduced": null,
        "lastSupported": null,
        "deprecated": null,
        "replacement": null,
        "authority": "none",
        "reason": REASON,
        "note": "This is not a claim of support or lack of support."
    })
}

pub fn summary(value: &Value) -> String {
    format!(
        "{}: availability UNKNOWN\n{}\nNo compatibility conclusion can be drawn from this release.",
        value["name"].as_str().unwrap_or("?"),
        REASON
    )
}

pub fn introduced(name: &str) -> (Value, String) {
    let value = json!({
        "name": name,
        "status": "unknown",
        "introduced": null,
        "authority": "none",
        "reason": REASON,
    });
    let summary = format!("{name}: introduced version UNKNOWN\n{REASON}");
    (value, summary)
}

pub fn deprecated(name: &str) -> (Value, String) {
    let value = json!({
        "name": name,
        "status": "unknown",
        "deprecated": null,
        "replacement": null,
        "authority": "none",
        "reason": REASON,
    });
    let summary = format!("{name}: deprecation status UNKNOWN\n{REASON}");
    (value, summary)
}

pub fn changes(since: &str, until: &str) -> Result<Value> {
    Err(AppError::unsupported(format!(
        "Cannot list changes from {since} to {until}: no authoritative compatibility change records are bundled."
    ))
    .with_suggestion(
        "Install or provide an authoritative compatibility source before using this command. 4dref does not infer changes from documentation absence."
    )
    .with_details(json!({
        "since": since,
        "until": until,
        "status": "unknown",
        "authority": "none",
        "reason": REASON
    })))
}
