//! Deterministic, local form-reference search.

use crate::error::{AppError, Result};
use crate::form::{collect_refs, FormIndex};
use serde_json::{json, Value};

#[derive(Debug, Clone)]
pub struct Entry {
    pub kind: &'static str,
    pub object: Option<String>,
    pub name: String,
    pub text: String,
    pub values: Vec<String>,
}

pub fn index(index: &FormIndex) -> Vec<Entry> {
    let mut entries = Vec::new();
    for (k, v) in &index.root_flat.properties {
        entries.push(Entry {
            kind: "property",
            object: None,
            name: k.clone(),
            text: explain(v),
            values: enum_values(v),
        });
    }
    for (object, flat) in &index.objects {
        let desc = index
            .root
            .pointer(&format!("/definitions/{object}"))
            .map(explain)
            .unwrap_or_default();
        entries.push(Entry {
            kind: "object",
            object: None,
            name: object.clone(),
            text: desc,
            values: vec![],
        });
        for (name, schema) in &flat.properties {
            let values = enum_values(schema);
            entries.push(Entry {
                kind: "property",
                object: Some(object.clone()),
                name: name.clone(),
                text: explain(schema),
                values: values.clone(),
            });
            if !values.is_empty() {
                entries.push(Entry {
                    kind: "enum",
                    object: Some(object.clone()),
                    name: name.clone(),
                    text: explain(schema),
                    values,
                });
            }
            for reference in collect_refs(schema) {
                entries.push(Entry {
                    kind: "definition",
                    object: Some(object.clone()),
                    name: reference,
                    text: "referenced definition".into(),
                    values: vec![],
                });
            }
        }
    }
    entries
}

fn explain(v: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(s) = v.get("description").and_then(Value::as_str) {
        parts.push(s.to_string());
    }
    if let Some(s) = v.get("$comment").and_then(Value::as_str) {
        parts.push(s.to_string());
    }
    if let Some(s) = v.get("type").and_then(Value::as_str) {
        parts.push(format!("type {s}"));
    }
    if let Some(values) = v.get("enum").and_then(Value::as_array) {
        parts.push(format!(
            "values {}",
            values.iter().map(value_text).collect::<Vec<_>>().join(" ")
        ));
    }
    parts.join(" ")
}

fn value_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn enum_values(v: &Value) -> Vec<String> {
    let mut out = Vec::new();
    collect(v, &mut out);
    out
}

fn collect(v: &Value, out: &mut Vec<String>) {
    if let Some(values) = v.get("enum").and_then(Value::as_array) {
        for value in values {
            let text = value_text(value);
            if !out.contains(&text) {
                out.push(text);
            }
        }
    }
    for key in ["oneOf", "anyOf", "allOf"] {
        if let Some(items) = v.get(key).and_then(Value::as_array) {
            for item in items {
                collect(item, out);
            }
        }
    }
}

fn kind_rank(kind: &str) -> usize {
    match kind {
        "object" => 0,
        "property" => 1,
        "enum" => 2,
        "definition" => 3,
        _ => 4,
    }
}

fn score_entry(entry: &Entry, terms: &[String]) -> Option<(i64, &'static str)> {
    if terms.is_empty() {
        return Some((0, "listed"));
    }
    let name = entry.name.to_lowercase();
    let text = entry.text.to_lowercase();
    let values = entry.values.join(" ").to_lowercase();
    let mut score = 0i64;
    let mut all_present = true;
    for term in terms {
        let mut term_score = 0i64;
        if name == *term {
            term_score += 1000;
        } else if name.starts_with(term) {
            term_score += 600;
        } else if name.contains(term) {
            term_score += 400;
        }
        if values.contains(term) {
            term_score += 200;
        }
        if text.contains(term) {
            term_score += 100;
        }
        if term_score == 0 {
            all_present = false;
        }
        score += term_score;
    }
    if !all_present {
        return None;
    }
    let quality = if name == terms.join(" ") || terms.iter().all(|t| name == *t) {
        "exact"
    } else if terms.iter().all(|t| name.contains(t)) {
        "name-match"
    } else if terms.iter().all(|t| values.contains(t)) {
        "value-match"
    } else {
        "description-match"
    };
    Some((score, quality))
}

pub fn form_search(
    form_index: &FormIndex,
    query: Option<&str>,
    kind_filter: Option<&str>,
    limit: usize,
) -> Result<(Value, String)> {
    let terms: Vec<String> = query
        .unwrap_or("")
        .split_whitespace()
        .map(|s| s.to_lowercase())
        .collect();
    if let Some(k) = kind_filter {
        if !["object", "property", "enum", "definition", "section"].contains(&k) {
            return Err(AppError::usage(format!(
                "Unknown --type filter '{k}'. Use object, property, enum or definition."
            )));
        }
    }
    let entries = index(form_index);
    let mut matches: Vec<(i64, &'static str, Entry)> = Vec::new();
    for entry in entries {
        if let Some(k) = kind_filter {
            if entry.kind != k {
                continue;
            }
        }
        if let Some((score, quality)) = score_entry(&entry, &terms) {
            matches.push((score, quality, entry));
        }
    }
    matches.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| kind_rank(a.2.kind).cmp(&kind_rank(b.2.kind)))
            .then_with(|| a.2.object.cmp(&b.2.object))
            .then_with(|| a.2.name.cmp(&b.2.name))
    });
    let total = matches.len();
    let shown: Vec<Value> = matches
        .iter()
        .take(limit)
        .map(|(score, quality, e)| {
            json!({
                "kind": e.kind,
                "object": e.object,
                "name": e.name,
                "quality": quality,
                "score": score,
                "allowedValues": if e.values.is_empty() { Value::Null } else { json!(e.values) },
                "summary": e.text,
            })
        })
        .collect();
    let returned = shown.len();
    let value = json!({
        "reference": "form",
        "query": query,
        "typeFilter": kind_filter,
        "ranking": "exact name > name prefix > name substring > enum value > description; ties are broken by kind, object, name",
        "totalMatches": total,
        "returned": returned,
        "results": shown,
        "note": "Deterministic local search. Exact-name matches are distinguished from description matches by `quality`.",
    });
    let mut summary = "form search".to_string();
    if let Some(q) = query {
        summary.push_str(&format!(": {q}"));
    }
    summary.push_str(&format!(" ({total} matches, showing {returned})\n"));
    for r in value["results"].as_array().unwrap() {
        summary.push_str(&format!(
            "  [{}] {} {}{} ({}) score {}\n",
            r["quality"].as_str().unwrap_or(""),
            r["kind"].as_str().unwrap_or(""),
            r["object"]
                .as_str()
                .map(|o| format!("{o}."))
                .unwrap_or_default(),
            r["name"].as_str().unwrap_or(""),
            r["summary"].as_str().unwrap_or(""),
            r["score"]
        ));
    }
    if total > returned {
        summary.push_str(&format!(
            "{} more matches; narrow the query or raise --limit.\n",
            total - returned
        ));
    }
    Ok((value, summary))
}
