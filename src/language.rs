//! Adapter for the existing 4d-language-classic and 4d-language-oop lookup
//! executables. No language corpus is duplicated in this binary.

use crate::error::{AppError, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const CLASSIC_ENV: &str = "4DREF_LANGUAGE_CLASSIC";
pub const OOP_ENV: &str = "4DREF_LANGUAGE_OOP";

fn find_executable(env_var: &str, default_name: &str) -> Option<PathBuf> {
    if let Ok(path) = std::env::var(env_var) {
        let p = PathBuf::from(path);
        if p.is_file() {
            return Some(p);
        }
        return None;
    }
    let exe_name = if cfg!(windows) {
        format!("{default_name}.exe")
    } else {
        default_name.to_string()
    };
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join(&exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn classic_path() -> Option<PathBuf> {
    find_executable(CLASSIC_ENV, "4d-language-classic")
}

pub fn oop_path() -> Option<PathBuf> {
    find_executable(OOP_ENV, "4d-language-oop")
}

fn unavailable(which: &str, env_var: &str) -> AppError {
    AppError::external(format!(
        "The {which} language-reference backend is not available."
    ))
    .with_suggestion(format!(
        "Install the 4d-language tool or set {env_var} to its executable. 4dref does not guess command signatures from incomplete documentation."
    ))
    .with_details(json!({ "backend": which, "environmentVariable": env_var }))
}

fn run_json(path: &Path, backend: &str, args: &[String]) -> Result<Value> {
    let output = Command::new(path)
        .args(args)
        .output()
        .map_err(|e| AppError::external(format!("Could not start {backend} backend: {e}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::external(format!(
            "{backend} backend exited with {}: {}",
            output.status,
            stderr.trim()
        ))
        .with_details(json!({ "backend": backend, "args": args, "stderr": stderr.trim() })));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| {
        AppError::external(format!("{backend} backend returned invalid JSON: {e}"))
            .with_details(json!({ "backend": backend, "args": args }))
    })
}

fn classic_query(query: &str, limit: usize) -> Result<Value> {
    let path = classic_path().ok_or_else(|| unavailable("classic", CLASSIC_ENV))?;
    let args = vec![
        "query".to_string(),
        query.to_string(),
        "--json".to_string(),
        "--limit".to_string(),
        limit.to_string(),
    ];
    let mut value = run_json(&path, "4d-language-classic", &args)?;
    if let Some(obj) = value.as_object_mut() {
        obj.insert("backend".into(), json!("4d-language-classic"));
        obj.insert("query".into(), json!(query));
    }
    Ok(value)
}

fn oop_raw(args: Vec<String>) -> Result<Value> {
    let path = oop_path().ok_or_else(|| unavailable("OOP", OOP_ENV))?;
    let backend = "4d-language-oop";
    let value = run_json(&path, backend, &args)?;
    Ok(value)
}

pub fn command_lookup(name: &str) -> Result<(Value, String)> {
    let mut query = name.to_string();
    if let Some(path) = classic_path() {
        let args = vec![
            "query".to_string(),
            query.clone(),
            "--json".to_string(),
            "--limit".to_string(),
            "5".to_string(),
        ];
        let results = run_json(&path, "4d-language-classic", &args)?;
        if let Some(arr) = results.as_array() {
            if let Some(exact) = arr.iter().find(|r| {
                r.get("displayName")
                    .and_then(Value::as_str)
                    .map(|d| d.eq_ignore_ascii_case(name))
                    .unwrap_or(false)
            }) {
                let value = json!({
                    "backend": "4d-language-classic",
                    "query": name,
                    "match": "exact-canonical-name",
                    "result": exact,
                    "provenance": language_provenance("4d-language-classic", &path),
                });
                return Ok((value, summarize_hit(exact, "classic command")));
            }
            if let Some(first) = arr.first() {
                let value = json!({
                    "backend": "4d-language-classic",
                    "query": name,
                    "match": "ranked-candidate-not-exact",
                    "note": "No exact canonical name match was returned. Treat this as approximate until verified.",
                    "result": first,
                    "provenance": language_provenance("4d-language-classic", &path),
                });
                return Ok((value, summarize_hit(first, "classic command (candidate)")));
            }
        }
        let _ = &mut query;
    } else {
        return Err(unavailable("classic", CLASSIC_ENV));
    }
    Err(AppError::external(format!(
        "No classic command found for '{name}'"
    )))
}

pub fn class_lookup(name: &str) -> Result<(Value, String)> {
    let path = oop_path().ok_or_else(|| unavailable("OOP", OOP_ENV))?;
    let args = vec!["class".to_string(), name.to_string(), "--json".to_string()];
    let result = run_json(&path, "4d-language-oop", &args)?;
    let value = json!({
        "backend": "4d-language-oop",
        "query": name,
        "result": result,
        "provenance": language_provenance("4d-language-oop", &path),
    });
    let summary = format!(
        "{}\n{}\n(use --format json for the complete class record)",
        name,
        result
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("No description returned by the backend.")
    );
    Ok((value, summary))
}

pub fn member_lookup(name: &str) -> Result<(Value, String)> {
    let path = oop_path().ok_or_else(|| unavailable("OOP", OOP_ENV))?;
    let args = vec!["member".to_string(), name.to_string(), "--json".to_string()];
    let result = run_json(&path, "4d-language-oop", &args)?;
    let value = json!({
        "backend": "4d-language-oop",
        "query": name,
        "result": result,
        "provenance": language_provenance("4d-language-oop", &path),
    });
    Ok((value, summarize_oop_member(&result)))
}

fn language_provenance(backend: &str, path: &Path) -> Value {
    json!({
        "backend": backend,
        "executable": path.file_name().map(|s| s.to_string_lossy().to_string()),
        "note": "Language data and signatures come from the external lookup tool. 4dref does not rewrite signatures."
    })
}

pub fn search(query: &str, limit: usize) -> Result<(Value, String)> {
    let mut combined = json!({
        "query": query,
        "note": "Scores from the two backends are not on a shared scale. Inspect the returned summaries; results are listed classic first, then OOP.",
    });
    let mut summary = format!("Language search: {query}\n");
    let mut available = 0;

    if let Some(path) = classic_path() {
        let args = vec![
            "query".to_string(),
            query.to_string(),
            "--json".to_string(),
            "--limit".to_string(),
            limit.to_string(),
        ];
        let results = run_json(&path, "4d-language-classic", &args)?;
        combined["classic"] = results.clone();
        if let Some(arr) = results.as_array() {
            available += 1;
            summary.push_str("\nclassic candidates:\n");
            for r in arr {
                summary.push_str(&format!(
                    "- {} ({})\n",
                    r.get("displayName").and_then(Value::as_str).unwrap_or("?"),
                    r.get("score").map(Value::to_string).unwrap_or_default()
                ));
            }
        }
    } else {
        combined["classic"] =
            json!({ "available": false, "reason": "4d-language-classic not found" });
    }

    if let Some(path) = oop_path() {
        let args = vec![
            "query".to_string(),
            query.to_string(),
            "--json".to_string(),
            "--limit".to_string(),
            limit.to_string(),
        ];
        let results = run_json(&path, "4d-language-oop", &args)?;
        combined["oop"] = results.clone();
        if let Some(arr) = results.as_array() {
            available += 1;
            summary.push_str("\noop candidates:\n");
            for r in arr {
                summary.push_str(&format!(
                    "- {} ({})\n",
                    r.get("displayName")
                        .or_else(|| r.get("name"))
                        .and_then(Value::as_str)
                        .unwrap_or("?"),
                    r.get("score").map(Value::to_string).unwrap_or_default()
                ));
            }
        }
    } else {
        combined["oop"] = json!({ "available": false, "reason": "4d-language-oop not found" });
    }

    if available == 0 {
        return Err(unavailable("classic or OOP", CLASSIC_ENV));
    }
    summary.push_str("\nUse 4dref command, class or member for a focused response.");
    Ok((combined, summary))
}

fn summarize_hit(hit: &Value, label: &str) -> String {
    let mut out = String::new();
    let name = hit
        .get("displayName")
        .and_then(Value::as_str)
        .unwrap_or("(unnamed)");
    out.push_str(&format!("{name} — {label}\n"));
    if let Some(theme) = hit.get("theme").and_then(Value::as_str) {
        out.push_str(&format!("theme: {theme}\n"));
    }
    if let Some(page) = hit.get("docPage").and_then(Value::as_str) {
        out.push_str(&format!("docs: {page}\n"));
    }
    if let Some(overloads) = hit.get("overloads").and_then(Value::as_array) {
        for (i, overload) in overloads.iter().take(3).enumerate() {
            out.push_str(&format!("overload {}: ", i + 1));
            if let Some(params) = overload.get("params").and_then(Value::as_array) {
                let parts: Vec<String> = params
                    .iter()
                    .map(|p| {
                        format!(
                            "{}: {}{}",
                            p.get("name").and_then(Value::as_str).unwrap_or("?"),
                            p.get("type")
                                .and_then(|t| t.get("name"))
                                .and_then(Value::as_str)
                                .unwrap_or("?"),
                            if p.get("optional").and_then(Value::as_bool).unwrap_or(false) {
                                "?"
                            } else {
                                ""
                            }
                        )
                    })
                    .collect();
                out.push_str(&parts.join(", "));
            }
            if let Some(ret) = overload.get("returns") {
                out.push_str(&format!(" -> {}", type_name(ret)));
            }
            out.push('\n');
        }
    }
    if let Some(constraints) = hit.get("constraints").and_then(Value::as_array) {
        if let Some(first) = constraints.first().and_then(Value::as_str) {
            out.push_str(&format!("constraint: {first}\n"));
        }
    }
    out.push_str("signatures and examples are preserved by the backend; use --format json for the exact record");
    out
}

fn summarize_oop_member(hit: &Value) -> String {
    let mut out = String::new();
    let name = hit
        .get("id")
        .or_else(|| hit.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("(unnamed)");
    out.push_str(&format!("{name}\n"));
    if let Some(syntax) = hit.get("syntax").and_then(Value::as_str) {
        out.push_str(&format!("syntax: {syntax}\n"));
    }
    if let Some(desc) = hit.get("description").and_then(Value::as_str) {
        out.push_str(&format!("description: {desc}\n"));
    }
    out.push_str("exact signature and examples are preserved by the backend; use --format json for the complete record");
    out
}

fn type_name(t: &Value) -> String {
    match t.get("kind").and_then(Value::as_str) {
        Some("concrete") => t
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_string(),
        Some(kind) => format!("<{kind}>"),
        None => "?".to_string(),
    }
}
