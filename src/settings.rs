//! Queries a caller-supplied 4D settings XML snapshot.
//!
//! This is an informational lookup only. The file is not a settings schema or
//! an authority for current 4D defaults.

use crate::error::{AppError, Result, EXIT_UNKNOWN_REFERENCE};
use crate::registry;
use roxmltree::{Document, Node, NodeType};
use serde_json::{json, Value};
use std::path::Path;

const CAUTION: &str = "Values are observed in the supplied file, not verified effective defaults or an authoritative declaration. The file may drift from 4D; missing settings are unknown, not unsupported. Compatibility entries may describe factory settings for new structures.";

pub fn get(path: &Path, at: &str) -> Result<(Value, String)> {
    let (text, source) = load(path)?;
    let document = parse_document(path, &text)?;
    let (query_path, attribute) = split_attribute_path(at)?;
    let segments = path_segments(query_path)?;
    let mut nodes = Vec::new();
    find_nodes(document.root_element(), &segments, 0, &mut nodes);
    if nodes.is_empty() {
        return Err(unknown_setting(at));
    }

    let mut matches = Vec::new();
    for node in nodes {
        let comments = explanatory_comments(node);
        let mut item = json!({
            "path": element_path(node),
            "comments": comments,
        });
        if let Some(name) = attribute {
            let Some(value) = node.attribute(name) else {
                continue;
            };
            item["attribute"] = json!(name);
            item["observedValue"] = json!(value);
        } else {
            item["attributes"] = json!(node
                .attributes()
                .map(|a| json!({
                    "name": a.name(),
                    "observedValue": a.value(),
                }))
                .collect::<Vec<_>>());
        }
        matches.push(item);
    }
    if matches.is_empty() {
        return Err(unknown_setting(at));
    }

    let value = json!({
        "reference": "4dsettings",
        "authority": "non-authoritative-reference-snapshot",
        "query": at,
        "matches": matches,
        "source": source,
        "caution": CAUTION,
    });
    let summary = format!(
        "4D settings reference: {at}\n{} observed match(es)\nsource: {} (sha256 {})\nversion: unknown\ncaution: {CAUTION}",
        value["matches"].as_array().map_or(0, Vec::len),
        source["fileName"].as_str().unwrap_or("settings file"),
        source["sha256"].as_str().unwrap_or("unknown"),
    );
    Ok((value, summary))
}

pub fn search(path: &Path, query: &str, limit: usize) -> Result<(Value, String)> {
    if query.trim().is_empty() {
        return Err(AppError::usage("Settings search query cannot be empty."));
    }
    if limit == 0 {
        return Err(AppError::usage(
            "Settings search --limit must be greater than zero.",
        ));
    }

    let (text, source) = load(path)?;
    let document = parse_document(path, &text)?;
    let query_lower = query.to_lowercase();
    let mut results = Vec::new();
    collect_search_results(document.root_element(), &query_lower, limit, &mut results);
    let value = json!({
        "reference": "4dsettings",
        "authority": "non-authoritative-reference-snapshot",
        "query": query,
        "results": results,
        "limit": limit,
        "source": source,
        "caution": CAUTION,
    });
    let summary = format!(
        "4D settings search: {query}\n{} result(s) (limit {limit})\nsource: {} (sha256 {})\nversion: unknown\ncaution: {CAUTION}",
        value["results"].as_array().map_or(0, Vec::len),
        source["fileName"].as_str().unwrap_or("settings file"),
        source["sha256"].as_str().unwrap_or("unknown"),
    );
    Ok((value, summary))
}

fn load(path: &Path) -> Result<(String, Value)> {
    let bytes = std::fs::read(path).map_err(|e| {
        AppError::usage(format!(
            "Cannot read settings file '{}': {e}",
            path.display()
        ))
    })?;
    let text = String::from_utf8(bytes.clone()).map_err(|e| {
        AppError::validation(format!(
            "Settings file '{}' is not UTF-8: {e}",
            path.display()
        ))
    })?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("settings.xml");
    let source = json!({
        "fileName": file_name,
        "sha256": registry::sha256_hex(&bytes),
        "version": "unknown",
        "note": "The source file does not declare a 4D product version.",
    });
    Ok((text, source))
}

fn parse_document<'a>(path: &Path, text: &'a str) -> Result<Document<'a>> {
    Document::parse(text).map_err(|e| {
        AppError::validation(format!("Invalid settings XML '{}': {e}", path.display()))
    })
}

fn split_attribute_path(path: &str) -> Result<(&str, Option<&str>)> {
    let path = path.trim();
    if let Some((element, attribute)) = path.rsplit_once("/@") {
        if attribute.is_empty() {
            return Err(AppError::usage(
                "Settings attribute path must end with /@attribute.",
            ));
        }
        Ok((element, Some(attribute)))
    } else if path.starts_with('@') {
        Err(AppError::usage(
            "Settings attribute path must include its element path, for example /preferences/com.4d/database/cache/@size_fixed.",
        ))
    } else {
        Ok((path, None))
    }
}

fn path_segments(path: &str) -> Result<Vec<&str>> {
    let segments: Vec<_> = path.trim_matches('/').split('/').collect();
    if segments.is_empty() || segments.iter().any(|part| part.is_empty()) {
        return Err(AppError::usage(
            "Settings path must be a slash-separated XML element path.",
        ));
    }
    Ok(segments)
}

fn find_nodes<'a, 'input>(
    node: Node<'a, 'input>,
    segments: &[&str],
    index: usize,
    matches: &mut Vec<Node<'a, 'input>>,
) {
    if node.tag_name().name() != segments[index] {
        return;
    }
    if index + 1 == segments.len() {
        matches.push(node);
        return;
    }
    for child in node.children().filter(Node::is_element) {
        find_nodes(child, segments, index + 1, matches);
    }
}

fn element_path(node: Node<'_, '_>) -> String {
    let mut names: Vec<_> = node
        .ancestors()
        .filter(Node::is_element)
        .map(|ancestor| ancestor.tag_name().name())
        .collect();
    names.reverse();
    format!("/{}", names.join("/"))
}

fn explanatory_comments(node: Node<'_, '_>) -> Vec<String> {
    let mut comments = Vec::new();
    for element in node.ancestors().filter(Node::is_element) {
        let Some(parent) = element.parent() else {
            continue;
        };
        let mut preceding = Vec::new();
        for sibling in parent.children() {
            if sibling == element {
                break;
            }
            match sibling.node_type() {
                NodeType::Comment => {
                    if let Some(text) = sibling.text() {
                        preceding.push(text.trim().to_string());
                    }
                }
                NodeType::Text if sibling.text().unwrap_or("").trim().is_empty() => {}
                _ => preceding.clear(),
            }
        }
        comments.extend(preceding);
    }
    comments
}

fn collect_search_results(node: Node<'_, '_>, query: &str, limit: usize, results: &mut Vec<Value>) {
    if results.len() >= limit {
        return;
    }
    let path = element_path(node);
    for attribute in node.attributes() {
        let searchable =
            format!("{path} {} {}", attribute.name(), attribute.value()).to_lowercase();
        if searchable.contains(query) {
            results.push(json!({
                "kind": "attribute",
                "path": path,
                "attribute": attribute.name(),
                "observedValue": attribute.value(),
                "comments": explanatory_comments(node),
            }));
            if results.len() >= limit {
                return;
            }
        }
    }
    for child in node.children() {
        if child.node_type() == NodeType::Comment {
            let comment = child.text().unwrap_or("").trim();
            if comment.to_lowercase().contains(query) {
                results.push(json!({
                    "kind": "comment",
                    "path": path,
                    "text": comment,
                }));
                if results.len() >= limit {
                    return;
                }
            }
        }
        if child.is_element() {
            collect_search_results(child, query, limit, results);
            if results.len() >= limit {
                return;
            }
        }
    }
}

fn unknown_setting(path: &str) -> AppError {
    AppError::new(
        EXIT_UNKNOWN_REFERENCE,
        "unknown_setting",
        format!("No setting was found at '{path}' in the supplied file."),
    )
    .with_suggestion(
        "Check the XML path. A missing entry is unknown and does not establish that 4D lacks the setting.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slash_paths_keep_dotted_element_names_and_find_values() {
        let path = std::env::temp_dir().join(format!("4dref-settings-{}.xml", std::process::id()));
        std::fs::write(
            &path,
            r#"<preferences><com.4d><database><!-- compatibility note --><cache size_fixed="200"/></database></com.4d></preferences>"#,
        )
        .unwrap();
        let (value, _) = get(&path, "/preferences/com.4d/database/cache/@size_fixed").unwrap();
        assert_eq!(value["matches"][0]["observedValue"], "200");
        assert_eq!(value["matches"][0]["comments"][0], "compatibility note");
        assert_eq!(value["source"]["version"], "unknown");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn search_returns_matching_comments_and_setting_paths() {
        let path =
            std::env::temp_dir().join(format!("4dref-settings-search-{}.xml", std::process::id()));
        std::fs::write(
            &path,
            r#"<preferences><com.4d><!-- Cache sizes are bytes --><database><cache cache_max_size="524288"/></database></com.4d></preferences>"#,
        )
        .unwrap();
        let (value, _) = search(&path, "bytes", 10).unwrap();
        assert!(value["results"]
            .as_array()
            .unwrap()
            .iter()
            .any(|result| result["kind"] == "comment"));
        let _ = std::fs::remove_file(path);
    }
}
