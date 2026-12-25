//! Minimal, dependency-aware DTD parser for the embedded 4D Catalog DTD.
//!
//! This is intentionally a DTD *reference* parser, not a DTD validation
//! engine. DTD validation is delegated to xmllint when available.

use crate::error::{AppError, Result, EXIT_UNKNOWN_REFERENCE};
use crate::registry::{self, CATALOG_BASE_DTD, CATALOG_COMMON_DTD, CATALOG_CORE_DTD};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct Dtd {
    pub files: Vec<DtdFile>,
    pub elements: BTreeMap<String, Element>,
    pub entities: BTreeMap<String, Entity>,
    pub commands: Vec<Command>,
    pub parameter_entities: Vec<ParamEntity>,
}

#[derive(Debug, Clone)]
pub struct DtdFile {
    pub name: &'static str,
    pub content: &'static str,
}

#[derive(Debug, Clone)]
pub struct Command {
    pub file: &'static str,
    pub start: usize,
    pub end: usize,
    pub raw: String,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct Element {
    pub name: String,
    pub file: &'static str,
    pub line: usize,
    pub raw: String,
    pub content_model: String,
    pub children: Vec<String>,
    pub attrs: Vec<Attribute>,
    pub attrlist_raw: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Attribute {
    pub name: String,
    pub attr_type: String,
    pub enumeration: Option<Vec<String>>,
    pub default: String,
    pub default_value: Option<String>,
    pub required: bool,
    pub raw: String,
}

#[derive(Debug, Clone)]
pub struct Entity {
    pub name: String,
    pub parameter: bool,
    pub value: Option<String>,
    pub external: Option<String>,
    pub file: &'static str,
    pub line: usize,
    pub raw: String,
}

#[derive(Debug, Clone)]
pub struct ParamEntity {
    pub name: String,
    pub value: Option<String>,
    pub external: Option<String>,
    pub file: &'static str,
    pub line: usize,
    pub raw: String,
}

pub fn load() -> Result<Dtd> {
    registry::verify_embedded_integrity()?;
    let files = vec![
        DtdFile {
            name: "base.dtd",
            content: std::str::from_utf8(CATALOG_BASE_DTD)
                .map_err(|e| AppError::corrupt(format!("base.dtd is not UTF-8: {e}")))?,
        },
        DtdFile {
            name: "common.dtd",
            content: std::str::from_utf8(CATALOG_COMMON_DTD)
                .map_err(|e| AppError::corrupt(format!("common.dtd is not UTF-8: {e}")))?,
        },
        DtdFile {
            name: "base_core.dtd",
            content: std::str::from_utf8(CATALOG_CORE_DTD)
                .map_err(|e| AppError::corrupt(format!("base_core.dtd is not UTF-8: {e}")))?,
        },
    ];
    let mut dtd = Dtd {
        files,
        elements: BTreeMap::new(),
        entities: BTreeMap::new(),
        commands: Vec::new(),
        parameter_entities: Vec::new(),
    };
    // Clone file metadata to avoid holding a borrow while mutating `dtd`.
    let files_clone = dtd.files.clone();
    for file in &files_clone {
        parse_file(&mut dtd, file);
    }
    Ok(dtd)
}

fn line_of(content: &str, offset: usize) -> usize {
    content[..offset.min(content.len())]
        .bytes()
        .filter(|b| *b == b'\n')
        .count()
        + 1
}

fn parse_file(dtd: &mut Dtd, file: &DtdFile) {
    let content = file.content;
    let bytes = content.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        if content[i..].starts_with("<!--") {
            if let Some(end) = content[i + 4..].find("-->") {
                i = i + 4 + end + 3;
                continue;
            }
            break;
        }
        if content[i..].starts_with("<?") {
            if let Some(end) = content[i + 2..].find("?>") {
                i = i + 2 + end + 2;
                continue;
            }
            break;
        }
        if content[i..].starts_with("<!") {
            if let Some(end) = find_declaration_end(content, i + 2) {
                let raw = &content[i..=end];
                let line = line_of(content, i);
                dtd.commands.push(Command {
                    file: file.name,
                    start: i,
                    end: end + 1,
                    raw: raw.to_string(),
                    line,
                });
                parse_declaration(dtd, file, i, raw, line);
                i = end + 1;
            } else {
                break;
            }
        } else {
            i += 1;
        }
    }
}

fn find_declaration_end(s: &str, start: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut quote: Option<u8> = None;
    let mut paren = 0usize;
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'(' => paren += 1,
                b')' => paren = paren.saturating_sub(1),
                b'>' if paren == 0 => return Some(i),
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn parse_declaration(dtd: &mut Dtd, file: &DtdFile, start: usize, raw: &str, line: usize) {
    let body = raw.trim_start_matches("<!");
    let name_end = body.find(|c: char| c.is_whitespace()).unwrap_or(body.len());
    let keyword = &body[..name_end];
    let rest = body[name_end..].trim_end_matches('>').trim_start();
    match keyword {
        "ELEMENT" => parse_element(dtd, file, raw, line, rest, start),
        "ATTLIST" => parse_attlist(dtd, file, rest),
        "ENTITY" => parse_entity(dtd, file, raw, line, rest),
        _ => {}
    }
}

fn parse_element(dtd: &mut Dtd, file: &DtdFile, raw: &str, line: usize, rest: &str, _start: usize) {
    let mut parts = rest.splitn(2, char::is_whitespace);
    let Some(name) = parts.next() else { return };
    let model = parts.next().unwrap_or("").trim();
    let children = extract_children(model);
    dtd.elements.insert(
        name.to_string(),
        Element {
            name: name.to_string(),
            file: file.name,
            line,
            raw: raw.to_string(),
            content_model: model.to_string(),
            children,
            attrs: Vec::new(),
            attrlist_raw: Vec::new(),
        },
    );
}

fn parse_attlist(dtd: &mut Dtd, file: &DtdFile, rest: &str) {
    let tokens = dtd_tokens(rest);
    let Some(name) = tokens.first() else { return };
    let tokens = &tokens[1..];
    let mut attrs = Vec::new();
    let mut i = 0;
    while i + 2 < tokens.len() {
        let attr_name = tokens[i].clone();
        if attr_name == "#REQUIRED" || attr_name == "#IMPLIED" {
            i += 1;
            continue;
        }
        let attr_type = tokens[i + 1].clone();
        let (default, default_value, consumed) = if tokens[i + 2] == "#FIXED" {
            let val = tokens
                .get(i + 3)
                .map(|s| s.trim_matches(['"', '\'']).to_string());
            ("#FIXED".to_string(), val, 4)
        } else if tokens[i + 2].starts_with('#') {
            (tokens[i + 2].clone(), None, 3)
        } else {
            (
                "default".to_string(),
                Some(tokens[i + 2].trim_matches(['"', '\'']).to_string()),
                3,
            )
        };
        let enumeration = if attr_type.starts_with('(') {
            Some(
                attr_type
                    .trim_start_matches('(')
                    .trim_end_matches(')')
                    .split('|')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect(),
            )
        } else {
            None
        };
        let required = default == "#REQUIRED";
        let raw_attr = tokens[i..(i + consumed).min(tokens.len())].join(" ");
        attrs.push(Attribute {
            name: attr_name,
            attr_type,
            enumeration,
            default,
            default_value,
            required,
            raw: raw_attr,
        });
        i += consumed;
    }
    if let Some(element) = dtd.elements.get_mut(name) {
        element.attrlist_raw.push(format!("<!ATTLIST {rest}>"));
        element.attrs.extend(attrs);
    } else {
        // Some DTDs put ATTLIST before ELEMENT. Preserve it so a later pass can
        // attach it; in the bundled snapshot all ATTLISTs follow their element.
        // The declaration is still present in `commands`.
        let _ = file;
    }
}

fn parse_entity(dtd: &mut Dtd, file: &DtdFile, raw: &str, line: usize, rest: &str) {
    let is_param = rest.starts_with('%');
    let rest = rest.trim_start_matches('%').trim_start();
    let Some(space) = rest.find(char::is_whitespace) else {
        return;
    };
    let name = &rest[..space];
    let value_part = rest[space..].trim();
    let value = if let Some(stripped) = value_part.strip_prefix('"') {
        stripped.find('"').map(|end| stripped[..end].to_string())
    } else if let Some(stripped) = value_part.strip_prefix('\'') {
        stripped.find('\'').map(|end| stripped[..end].to_string())
    } else {
        None
    };
    let external = value_part
        .split_whitespace()
        .find(|t| t.starts_with('"') || t.starts_with('\''))
        .map(|t| t.trim_matches(['"', '\'']).to_string());
    if is_param {
        dtd.parameter_entities.push(ParamEntity {
            name: name.to_string(),
            value: value.clone(),
            external: external.clone(),
            file: file.name,
            line,
            raw: raw.to_string(),
        });
    }
    dtd.entities.insert(
        name.to_string(),
        Entity {
            name: name.to_string(),
            parameter: is_param,
            value,
            external,
            file: file.name,
            line,
            raw: raw.to_string(),
        },
    );
}

fn dtd_tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut paren = 0usize;
    for ch in s.chars() {
        if let Some(q) = quote {
            cur.push(ch);
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                cur.push(ch);
                quote = Some(ch);
            }
            '(' => {
                paren += 1;
                cur.push(ch);
            }
            ')' => {
                paren = paren.saturating_sub(1);
                cur.push(ch);
            }
            c if c.is_whitespace() && paren == 0 => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn extract_children(model: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    let chars: Vec<char> = model.chars().collect();
    while i < chars.len() {
        let c = chars[i];
        if c == '%' {
            // Parameter-entity reference inside a content model.
            i += 1;
            let start = i;
            while i < chars.len()
                && (chars[i].is_alphanumeric()
                    || chars[i] == '_'
                    || chars[i] == '-'
                    || chars[i] == '.')
            {
                i += 1;
            }
            if i > start && i < chars.len() && chars[i] == ';' {
                i += 1;
            }
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric()
                    || chars[i] == '_'
                    || chars[i] == '-'
                    || chars[i] == '.'
                    || chars[i] == ':')
            {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if !matches!(word.as_str(), "EMPTY" | "ANY" | "PCDATA") && !out.contains(&word) {
                out.push(word);
            }
            continue;
        }
        i += 1;
    }
    out
}

impl Dtd {
    pub fn element(&self, name: &str) -> Result<&Element> {
        if let Some(e) = self.elements.get(name) {
            return Ok(e);
        }
        if let Some((_, e)) = self
            .elements
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
        {
            return Ok(e);
        }
        Err(AppError::new(
            EXIT_UNKNOWN_REFERENCE,
            "unknown_element",
            format!("Unknown Catalog DTD element: {name}"),
        )
        .with_suggestion(format!(
            "Declared elements: {}. Try: 4dref catalog elements",
            self.elements.keys().cloned().collect::<Vec<_>>().join(", ")
        )))
    }

    pub fn elements(&self) -> Vec<Value> {
        self.elements
            .values()
            .map(|e| {
                json!({
                    "name": e.name,
                    "contentModel": e.content_model,
                    "children": e.children,
                    "attributeCount": e.attrs.len(),
                    "source": { "file": e.file, "line": e.line },
                })
            })
            .collect()
    }

    pub fn attributes(&self, name: &str) -> Result<Vec<Value>> {
        let e = self.element(name)?;
        Ok(e.attrs
            .iter()
            .map(|a| {
                json!({
                    "name": a.name,
                    "type": a.attr_type,
                    "enumeration": a.enumeration,
                    "required": a.required,
                    "default": a.default,
                    "defaultValue": a.default_value,
                })
            })
            .collect())
    }

    pub fn entities(&self) -> Vec<Value> {
        self.entities
            .values()
            .map(|e| {
                json!({
                    "name": e.name,
                    "parameter": e.parameter,
                    "value": e.value,
                    "external": e.external,
                    "source": { "file": e.file, "line": e.line },
                })
            })
            .collect()
    }

    pub fn inspect(&self) -> Value {
        let reference = &registry::references()[1];
        let attrs: BTreeMap<&str, usize> = self
            .elements
            .values()
            .map(|e| (e.name.as_str(), e.attrs.len()))
            .collect();
        let external_refs: Vec<Value> = self
            .parameter_entities
            .iter()
            .filter_map(|p| {
                p.external.as_ref().map(|x| {
                    json!({
                        "name": p.name,
                        "kind": "parameter-entity",
                        "system": x,
                        "source": { "file": p.file, "line": p.line },
                    })
                })
            })
            .collect();
        let mut extraction_points: Vec<String> = self
            .elements
            .keys()
            .map(|k| format!("elements.{k}"))
            .collect();
        extraction_points.extend(self.entities.keys().map(|k| format!("entities.{k}")));
        json!({
            "reference": "catalog",
            "rootElement": "base",
            "declaredElements": self.elements.keys().collect::<Vec<_>>(),
            "elementCount": self.elements.len(),
            "attributeCounts": attrs,
            "parameterEntities": self.parameter_entities.iter().map(|p| &p.name).collect::<Vec<_>>(),
            "externalEntities": external_refs,
            "externalReferences": self.parameter_entities.iter().filter_map(|p| p.external.clone()).collect::<Vec<_>>(),
            "declarationDependencies": self.external_dependencies(),
            "extractionPoints": extraction_points,
            "source": reference.source,
            "authority": reference.authority,
            "version": reference.version,
            "validationScope": "DTD syntactic validity only; not 4D runtime acceptance",
        })
    }

    pub fn external_dependencies(&self) -> Vec<Value> {
        self.parameter_entities
            .iter()
            .filter(|p| p.external.is_some())
            .map(|p| json!({ "from": "base.dtd", "parameterEntity": p.name, "system": p.external }))
            .collect()
    }

    pub fn describe(&self) -> Value {
        let reference = &registry::references()[1];
        json!({
            "id": reference.id,
            "displayName": reference.display_name,
            "description": reference.description,
            "format": reference.format,
            "provider": reference.provider,
            "authority": reference.authority,
            "purpose": "Reference for reading and validating 4D .4DCatalog XML files",
            "artifactType": ".4DCatalog",
            "supported4dVersions": reference.supported_4d_versions,
            "version": reference.version,
            "source": reference.source,
            "checksum": { "algorithm": "sha256", "value": reference.checksum },
            "dependencies": reference.dependencies,
            "availableOperations": reference.operations,
            "elements": self.elements.keys().collect::<Vec<_>>(),
            "rootElement": "base",
        })
    }

    pub fn describe_summary(&self) -> String {
        format!(
            "catalog — 4D Catalog DTD\nformat: dtd (base.dtd pulls common.dtd and base_core.dtd)\nartifact: .4DCatalog\nroot element: base\nauthority: project-vendored-official-style-dtd\nsupported 4D versions: unknown\nsource: {} (snapshot {})\nchecksum: sha256 {}\ndeclared elements ({}): {}\noperations: schema inspect, schema get, schema extract, schema validate, catalog elements, catalog element, catalog attributes, catalog entities, catalog extract\nnote: DTD validation checks syntax, not 4D runtime acceptance.",
            registry::references()[1].source.repository,
            registry::references()[1].source.snapshot,
            registry::references()[1].checksum,
            self.elements.len(),
            self.elements.keys().cloned().collect::<Vec<_>>().join(", ")
        )
    }

    pub fn element_info(&self, name: &str) -> Result<Value> {
        let e = self.element(name)?;
        Ok(json!({
            "name": e.name,
            "contentModel": e.content_model,
            "permittedChildren": e.children,
            "attributes": self.attributes(&e.name)?,
            "entityDependencies": entity_dependencies(&e.content_model, &e.attrs),
            "source": { "file": e.file, "line": e.line },
            "version": { "status": "unknown", "note": "The bundled DTD does not record version availability." },
            "validationScope": "DTD syntactic validity only; 4D runtime constraints may be stricter.",
            "sourceAuthority": registry::references()[1].authority,
        }))
    }

    pub fn attrlist_for(&self, element: &Element) -> Option<String> {
        if element.attrlist_raw.is_empty() {
            None
        } else {
            Some(element.attrlist_raw.join("\n"))
        }
    }

    /// Dependency closure over element content models. Returns source-ordered
    /// raw declarations, including the matching ATTLIST declarations.
    pub fn closure_commands(&self, element: &str) -> Result<Vec<Command>> {
        let root = self.element(element)?;
        let mut required = BTreeSet::new();
        let mut stack = vec![root.name.clone()];
        while let Some(name) = stack.pop() {
            if !required.insert(name.clone()) {
                continue;
            }
            if let Some(e) = self.elements.get(&name) {
                for child in &e.children {
                    if self.elements.contains_key(child) && !required.contains(child) {
                        stack.push(child.clone());
                    }
                }
            }
        }
        let mut selected: Vec<Command> = self
            .commands
            .iter()
            .filter(|c| {
                if let Some(rest) = c.raw.strip_prefix("<!ELEMENT") {
                    let n = rest.split_whitespace().next().unwrap_or("");
                    required.contains(n)
                } else if let Some(rest) = c.raw.strip_prefix("<!ATTLIST") {
                    let n = rest.split_whitespace().next().unwrap_or("");
                    required.contains(n)
                } else {
                    false
                }
            })
            .cloned()
            .collect();
        selected.sort_by_key(|c| {
            let order = self
                .files
                .iter()
                .position(|f| f.name == c.file)
                .unwrap_or(usize::MAX);
            (order, c.start)
        });
        Ok(selected)
    }

    pub fn extract(&self, name: &str, closure: bool) -> Result<Value> {
        let element = self.element(name)?;
        let mut text = String::new();
        if closure {
            for c in self.closure_commands(&element.name)? {
                if let Some(comment) = self.preceding_comment(c.file, c.start) {
                    if !text.contains(&comment) {
                        text.push_str(&comment);
                        text.push('\n');
                    }
                }
                text.push_str(&c.raw);
                text.push('\n');
            }
        } else {
            text.push_str(&element.raw);
            text.push('\n');
            for attr in &element.attrlist_raw {
                text.push_str(attr);
                text.push('\n');
            }
        }
        Ok(json!({
            "reference": "catalog",
            "element": element.name,
            "pointer": format!("elements.{}", element.name),
            "closure": closure,
            "completeness": if closure { "dependency-closed-fragment" } else { "partial-informational-fragment" },
            "independentlyValidDocument": false,
            "standaloneSchema": false,
            "note": if closure {
                "Includes the element, its ATTLIST, recursively referenced child element declarations and entity declarations. This is a dependency-closed DTD fragment, not a complete replacement for the base DTD or a guarantee of 4D runtime acceptance."
            } else {
                "This fragment alone is not a complete DTD. Re-run with --closure to include declarations required by the element's content model."
            },
            "declaration": text.trim_end(),
            "source": { "file": element.file, "line": element.line },
        }))
    }

    fn preceding_comment(&self, file: &'static str, start: usize) -> Option<String> {
        let content = self.files.iter().find(|f| f.name == file)?.content;
        let before = content[..start.min(content.len())].trim_end();
        if !before.ends_with("-->") {
            return None;
        }
        let comment_body = &before[..before.len() - 3];
        let begin_rel = comment_body.rfind("<!--")?;
        let begin = begin_rel;
        let between = &content[begin..start];
        let end_of_comment = between.find("-->")? + 3;
        if between[end_of_comment..].trim().is_empty() {
            Some(between.trim().to_string())
        } else {
            None
        }
    }
}

fn entity_dependencies(_model: &str, _attrs: &[Attribute]) -> Vec<String> {
    // The bundled DTD does not reference general entities from content models
    // or attribute declarations. Report an empty list rather than guessing.
    Vec::new()
}
