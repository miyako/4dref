//! Structured access to the embedded 4D Form JSON Schema.

use crate::error::{AppError, Result, EXIT_MISSING_REFERENCE, EXIT_UNKNOWN_REFERENCE};
use crate::registry::{self, FORM_SCHEMA};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct FormIndex {
    pub root: Value,
    pub root_flat: Flat,
    pub objects: BTreeMap<String, Flat>,
    pub types: Option<Map<String, Value>>,
}

#[derive(Debug, Clone, Default)]
pub struct Flat {
    pub properties: BTreeMap<String, Value>,
    pub required: BTreeSet<String>,
    pub refs: BTreeSet<String>,
    pub additional_properties: Option<Value>,
}

pub fn load() -> Result<FormIndex> {
    registry::verify_embedded_integrity()?;
    let root: Value = serde_json::from_slice(FORM_SCHEMA)
        .map_err(|e| AppError::corrupt(format!("Embedded form schema is not valid JSON: {e}")))?;
    let mut root_flat = Flat::default();
    merge_schema(&root, &root, &mut root_flat, &mut BTreeSet::new());
    let definitions = root
        .get("definitions")
        .and_then(Value::as_object)
        .ok_or_else(|| AppError::corrupt("Form schema has no definitions object"))?;
    let mut objects = BTreeMap::new();
    for (name, def) in definitions {
        if name == "types" {
            continue;
        }
        let mut flat = Flat::default();
        merge_schema(&root, def, &mut flat, &mut BTreeSet::new());
        if !flat.properties.is_empty() {
            objects.insert(name.clone(), flat);
        }
    }
    let types = definitions.get("types").and_then(Value::as_object).cloned();
    Ok(FormIndex {
        root,
        root_flat,
        objects,
        types,
    })
}

pub fn form_root_properties(index: &FormIndex) -> Vec<String> {
    index.root_flat.properties.keys().cloned().collect()
}

pub fn object_names(index: &FormIndex) -> Vec<String> {
    index.objects.keys().cloned().collect()
}

/// Merge `properties` and `required` through $ref and allOf chains. This is a
/// structural union for lookup; it does not pretend to be a JSON Schema
/// semantics implementation (validation uses the `jsonschema` crate).
fn merge_schema(root: &Value, schema: &Value, flat: &mut Flat, seen: &mut BTreeSet<String>) {
    let Some(obj) = schema.as_object() else {
        return;
    };
    if let Some(reference) = obj.get("$ref").and_then(Value::as_str) {
        flat.refs.insert(reference.to_string());
        if let Some(name) = reference.strip_prefix("#/definitions/") {
            if seen.insert(reference.to_string()) {
                if let Some(target) = root.pointer(&format!("/definitions/{name}")) {
                    merge_schema(root, target, flat, seen);
                }
            }
        }
    }
    if let Some(props) = obj.get("properties").and_then(Value::as_object) {
        for (name, value) in props {
            flat.properties.insert(name.clone(), value.clone());
        }
    }
    if let Some(required) = obj.get("required").and_then(Value::as_array) {
        for value in required {
            if let Some(name) = value.as_str() {
                flat.required.insert(name.to_string());
            }
        }
    }
    if let Some(ap) = obj.get("additionalProperties") {
        flat.additional_properties = Some(ap.clone());
    }
    if let Some(all_of) = obj.get("allOf").and_then(Value::as_array) {
        for child in all_of {
            merge_schema(root, child, flat, seen);
        }
    }
}

impl FormIndex {
    pub fn object<'a>(&'a self, name: &str) -> Result<(&'a str, &'a Flat)> {
        if let Some((key, value)) = self.objects.get_key_value(name) {
            return Ok((key.as_str(), value));
        }
        for (key, value) in &self.objects {
            if key.eq_ignore_ascii_case(name) {
                return Ok((key.as_str(), value));
            }
        }
        Err(AppError::new(
            EXIT_UNKNOWN_REFERENCE,
            "unknown_object",
            format!("Unknown form object type: {name}"),
        )
        .with_suggestion(format!(
            "Available object types: {}. Try: 4dref form properties",
            object_names(self).join(", ")
        )))
    }

    pub fn property(&self, query: &str) -> Result<PropertyMatch> {
        let (object_part, property_part) = match query.rsplit_once('.') {
            Some((o, p)) => (Some(o), p),
            None => (None, query),
        };
        if let Some(object_query) = object_part {
            let (object_name, flat) = self.object(object_query)?;
            if let Some((name, schema)) =
                flat.properties.get_key_value(property_part).or_else(|| {
                    flat.properties
                        .iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case(property_part))
                })
            {
                return Ok(PropertyMatch {
                    object: object_name.to_string(),
                    name: name.clone(),
                    schema: schema.clone(),
                    required: flat.required.contains(name),
                });
            }
            return Err(AppError::new(
                EXIT_MISSING_REFERENCE,
                "unknown_property",
                format!("Object '{object_name}' has no property '{property_part}'"),
            )
            .with_suggestion(format!(
                "List its properties with: 4dref form properties {object_name}"
            )));
        }

        let mut found: Vec<PropertyMatch> = Vec::new();
        for (object_name, flat) in &self.objects {
            if let Some((name, schema)) =
                flat.properties.get_key_value(property_part).or_else(|| {
                    flat.properties
                        .iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case(property_part))
                })
            {
                found.push(PropertyMatch {
                    object: object_name.clone(),
                    name: name.clone(),
                    schema: schema.clone(),
                    required: flat.required.contains(name),
                });
            }
        }
        if found.len() == 1 {
            return Ok(found.remove(0));
        }
        if found.len() > 1 {
            let applies: Vec<String> = found.iter().map(|m| m.object.clone()).collect();
            return Err(AppError::usage(format!(
                "Property '{property_part}' applies to multiple objects: {}",
                applies.join(", ")
            ))
            .with_suggestion("Qualify the lookup as <object>.<property>."));
        }
        // A bare object name is accepted as a convenience, but it is clearly
        // reported as an object rather than a property.
        if let Ok((object_name, _)) = self.object(property_part) {
            return Err(AppError::new(
                EXIT_MISSING_REFERENCE,
                "property_is_object",
                format!("'{property_part}' is an object type, not a property"),
            )
            .with_suggestion(format!("Use: 4dref form object {object_name}")));
        }
        Err(AppError::new(
            EXIT_UNKNOWN_REFERENCE,
            "unknown_property",
            format!("No form object defines a property named '{property_part}'"),
        )
        .with_suggestion(
            "Use 4dref search form <term> or qualify the property as <object>.<property>.",
        ))
    }
}

#[derive(Debug, Clone)]
pub struct PropertyMatch {
    pub object: String,
    pub name: String,
    pub schema: Value,
    pub required: bool,
}

impl PropertyMatch {
    pub fn info(&self, index: &FormIndex) -> Value {
        property_info(index, &self.object, &self.name, &self.schema, self.required)
    }
}

pub fn property_info(
    index: &FormIndex,
    object: &str,
    name: &str,
    schema: &Value,
    required: bool,
) -> Value {
    let resolved = resolve_for_read(index, schema, &mut BTreeSet::new());
    let allowed = enum_values(&resolved);
    let constraints = collect_constraints(&resolved);
    let type_label = resolved.get("type").cloned().unwrap_or_else(|| {
        if allowed.is_empty() {
            Value::Null
        } else {
            json!("enum")
        }
    });
    let mut info = json!({
        "name": name,
        "object": object,
        "type": type_label,
        "allowedValues": if allowed.is_empty() { Value::Null } else { json!(allowed) },
        "default": resolved.get("default").cloned().unwrap_or(Value::Null),
        "required": required,
        "appliesTo": [object],
        "constraints": constraints,
        "relatedDefinitions": collect_refs(schema),
        "deprecated": resolved.get("deprecated").cloned().unwrap_or(Value::Bool(false)),
        "versionAvailability": {
            "status": "unknown",
            "note": "The bundled schema does not record property introduction versions."
        },
        "schema": schema,
        "source": {
            "reference": "form",
            "authority": registry::references()[0].authority,
            "pointer": format!("#/definitions/{object}/.../{name}"),
        }
    });
    if let Some(v) = resolved.get("description") {
        info["description"] = v.clone();
    }
    if let Some(v) = resolved.get("$comment") {
        info["comment"] = v.clone();
    }
    info
}

fn resolve_for_read(index: &FormIndex, schema: &Value, seen: &mut BTreeSet<String>) -> Value {
    let Some(obj) = schema.as_object() else {
        return schema.clone();
    };
    let Some(reference) = obj.get("$ref").and_then(Value::as_str) else {
        return schema.clone();
    };
    if !seen.insert(reference.to_string()) {
        return schema.clone();
    }
    if let Some(name) = reference.strip_prefix("#/definitions/") {
        if let Some(target) = index.root.pointer(&format!("/definitions/{name}")) {
            let resolved = resolve_for_read(index, target, seen);
            // Preserve local keys (enum, description, ...) while inheriting the
            // fields of the referenced definition.
            if let (Some(local), Some(remote)) = (schema.as_object(), resolved.as_object()) {
                let mut merged = remote.clone();
                for (k, v) in local {
                    merged.insert(k.clone(), v.clone());
                }
                return Value::Object(merged);
            }
        }
    }
    schema.clone()
}

fn enum_values(schema: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    collect_enums(schema, &mut out);
    out
}

fn collect_enums(schema: &Value, out: &mut Vec<Value>) {
    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        for v in values {
            if !out.contains(v) {
                out.push(v.clone());
            }
        }
    }
    if let Some(constant) = schema.get("const") {
        if !out.contains(constant) {
            out.push(constant.clone());
        }
    }
    for key in ["oneOf", "anyOf", "allOf"] {
        if let Some(items) = schema.get(key).and_then(Value::as_array) {
            for item in items {
                collect_enums(item, out);
            }
        }
    }
}

fn collect_constraints(schema: &Value) -> Value {
    let Some(obj) = schema.as_object() else {
        return json!({});
    };
    let mut constraints = Map::new();
    for (k, v) in obj {
        if matches!(
            k.as_str(),
            "type"
                | "enum"
                | "const"
                | "description"
                | "$comment"
                | "default"
                | "$ref"
                | "properties"
                | "required"
                | "allOf"
                | "oneOf"
                | "anyOf"
                | "items"
                | "additionalProperties"
        ) {
            continue;
        }
        constraints.insert(k.clone(), v.clone());
    }
    // Include the allowed enum explicitly as a constraint for callers that do
    // not read the top-level allowedValues field.
    let values = enum_values(schema);
    if !values.is_empty() {
        constraints.insert("enum".into(), json!(values));
    }
    Value::Object(constraints)
}

pub fn collect_refs(schema: &Value) -> Vec<String> {
    let mut refs = BTreeSet::new();
    collect_refs_into(schema, &mut refs);
    refs.into_iter().collect()
}

fn collect_refs_into(schema: &Value, out: &mut BTreeSet<String>) {
    match schema {
        Value::Object(map) => {
            if let Some(r) = map.get("$ref").and_then(Value::as_str) {
                out.insert(r.to_string());
            }
            for (k, v) in map {
                if k == "$ref" {
                    continue;
                }
                collect_refs_into(v, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_refs_into(item, out);
            }
        }
        _ => {}
    }
}

pub fn describe(index: &FormIndex) -> Value {
    let reference = registry::references().remove(0);
    json!({
        "id": reference.id,
        "displayName": reference.display_name,
        "description": reference.description,
        "format": reference.format,
        "provider": reference.provider,
        "authority": reference.authority,
        "purpose": "Reference for reading and validating 4D .4DForm source files",
        "artifactType": ".4DForm",
        "supported4dVersions": reference.supported_4d_versions,
        "version": reference.version,
        "source": reference.source,
        "checksum": { "algorithm": "sha256", "value": reference.checksum },
        "availableOperations": reference.operations,
        "objectTypes": object_names(index),
        "topLevelProperties": form_root_properties(index),
    })
}

pub fn describe_summary(index: &FormIndex) -> String {
    let d = describe(index);
    let objects = object_names(index);
    format!(
        "form — 4D Form JSON Schema\nformat: json-schema\nartifact: .4DForm\nauthority: {}\nsupported 4D versions: unknown\nsource: {} (snapshot {})\nchecksum: sha256 {}\nroot properties: {}\nobject types ({}): {}\noperations: schema inspect, schema get, schema extract, schema validate, form properties, form property, form object, form enum, search form",
        d["authority"].as_str().unwrap_or("unknown"),
        d["source"]["repository"].as_str().unwrap_or("unknown"),
        d["source"]["snapshot"].as_str().unwrap_or("unknown"),
        d["checksum"]["value"].as_str().unwrap_or("unknown"),
        d["topLevelProperties"].as_array().map(|a| a.len()).unwrap_or(0),
        objects.len(),
        objects.join(", ")
    )
}

pub fn inspect(index: &FormIndex) -> Value {
    let reference = registry::references().remove(0);
    let mut refs = BTreeSet::new();
    collect_refs_into(&index.root, &mut refs);
    let mut extraction_points = vec![];
    for key in index.root_flat.properties.keys() {
        extraction_points.push(format!("properties.{key}"));
    }
    for object in index.objects.keys() {
        extraction_points.push(format!("definitions.{object}"));
    }
    if let Some(types) = &index.types {
        for key in types.keys() {
            extraction_points.push(format!("definitions.types.{key}"));
        }
    }
    let defs: Vec<&String> = index.objects.keys().collect();
    json!({
        "reference": "form",
        "schemaDialect": index.root.get("$schema").cloned().unwrap_or(Value::Null),
        "title": index.root.get("title").cloned().unwrap_or(Value::Null),
        "description": index.root.get("description").cloned().unwrap_or(Value::Null),
        "rootType": "object",
        "requiredTopLevelProperties": index.root_flat.required.iter().collect::<Vec<_>>(),
        "topLevelProperties": index.root_flat.properties.keys().collect::<Vec<_>>(),
        "definitions": {
            "objectTypes": defs,
            "objectCount": index.objects.len(),
            "typeGroups": index.types.as_ref().map(|t| t.keys().cloned().collect::<Vec<_>>()).unwrap_or_default(),
        },
        "objectTypes": object_names(index),
        "references": refs.iter().collect::<Vec<_>>(),
        "dependencies": refs.iter().filter_map(|r| r.strip_prefix("#/definitions/")).map(|r| r.split('/').next().unwrap_or(r)).collect::<BTreeSet<_>>(),
        "constraints": {
            "allOfBranches": index.root.get("allOf").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0),
            "additionalPropertiesAtRoot": index.root_flat.additional_properties,
        },
        "extractionPoints": extraction_points,
        "advertisedObjectTypes": index.objects.keys().collect::<Vec<_>>(),
        "tokenBudgetAdvice": "Use form properties <object>, form property <object>.<name>, or schema extract form --at definitions.<name> for narrow results.",
        "source": reference.source,
        "authority": reference.authority,
        "version": reference.version,
    })
}

pub fn inspect_summary(index: &FormIndex) -> String {
    let objects = object_names(index);
    let mut out = String::new();
    out.push_str("form — JSON Schema (draft-04)\n");
    out.push_str("root: object\n");
    out.push_str(&format!(
        "top-level properties ({}): {}\n",
        index.root_flat.properties.len(),
        index
            .root_flat
            .properties
            .keys()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    ));
    if index.root_flat.required.is_empty() {
        out.push_str("required top-level properties: none\n");
    } else {
        out.push_str(&format!(
            "required top-level properties: {}\n",
            index
                .root_flat
                .required
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    out.push_str(&format!(
        "object types ({}): {}\n",
        objects.len(),
        objects.join(", ")
    ));
    if let Some(types) = &index.types {
        out.push_str(&format!(
            "type groups ({}): {}\n",
            types.len(),
            types.keys().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    out.push_str("extract with: 4dref schema extract form --at definitions.<ObjectType>\n");
    out.push_str("query with: 4dref form property <object>.<property>\n");
    out
}

pub fn enumerate_property(index: &FormIndex, query: &str) -> Result<Value> {
    let m = index.property(query)?;
    let resolved = resolve_for_read(index, &m.schema, &mut BTreeSet::new());
    let values = enum_values(&resolved);
    if values.is_empty() {
        return Err(AppError::unsupported(format!(
            "Property '{}.{}' does not declare an enum in the bundled schema. Its type is {}.",
            m.object,
            m.name,
            resolved.get("type").map(Value::to_string).unwrap_or_else(|| "unspecified".into())
        ))
        .with_suggestion("Use 4dref form property <object>.<property> to inspect the constraints that are declared."));
    }
    Ok(json!({
        "object": m.object,
        "property": m.name,
        "values": values,
        "kind": "declared-enum",
        "source": { "reference": "form", "pointer": format!("#/definitions/{}/.../{}", m.object, m.name) }
    }))
}

pub fn extract(index: &FormIndex, at: &str) -> Result<Value> {
    let pointer = to_pointer(at);
    if let Some(value) = index.root.pointer(&pointer) {
        return Ok(json!({
            "reference": "form",
            "at": at,
            "pointer": pointer,
            "kind": "complete-json-value",
            "completeness": "exact subtree of the bundled JSON Schema; not a standalone schema unless it contains its own $schema and all references",
            "value": value,
        }));
    }
    // Case-insensitive fallback for definition names (e.g. ListBox -> listbox).
    let segments: Vec<String> = pointer
        .trim_start_matches('/')
        .split('/')
        .map(|s| s.replace("~1", "/").replace("~0", "~"))
        .collect();
    let mut cursor = &index.root;
    let mut actual = Vec::new();
    for segment in &segments {
        match cursor {
            Value::Object(map) => {
                if let Some((key, value)) =
                    map.iter().find(|(k, _)| k.eq_ignore_ascii_case(segment))
                {
                    actual.push(key.clone());
                    cursor = value;
                } else {
                    return Err(extract_not_found(
                        at,
                        index,
                        segment,
                        map.keys().cloned().collect(),
                    ));
                }
            }
            Value::Array(array) => {
                if let Ok(i) = segment.parse::<usize>() {
                    if let Some(value) = array.get(i) {
                        actual.push(i.to_string());
                        cursor = value;
                    } else {
                        return Err(extract_not_found(at, index, segment, vec![]));
                    }
                } else {
                    return Err(extract_not_found(at, index, segment, vec![]));
                }
            }
            _ => return Err(extract_not_found(at, index, segment, vec![])),
        }
    }
    let actual_pointer = format!("/{}", actual.join("/"));
    Ok(json!({
        "reference": "form",
        "at": at,
        "pointer": actual_pointer,
        "kind": "complete-json-value",
        "completeness": "exact subtree of the bundled JSON Schema; not a standalone schema unless it contains its own $schema and all references",
        "value": cursor,
    }))
}

fn extract_not_found(
    at: &str,
    index: &FormIndex,
    segment: &str,
    available: Vec<String>,
) -> AppError {
    let hint = if available.is_empty() {
        format!(
            "No value at '{at}'. For object definitions use: 4dref schema extract form --at definitions.<object>"
        )
    } else {
        let list = available.join(", ");
        format!("No value at '{at}' (missing segment '{segment}'). Available here: {list}")
    };
    let mut e = AppError::new(
        EXIT_MISSING_REFERENCE,
        "unknown_extraction_point",
        format!("Form schema has no extraction point '{at}'"),
    );
    e.suggestion = Some(hint);
    let _ = index;
    e
}

/// Accept both JSON Pointer (`/definitions/listbox`) and the documented dotted
/// convenience form (`definitions.listbox`). Dots are only separators; callers
/// holding a key that contains a dot should use JSON Pointer syntax.
pub fn to_pointer(at: &str) -> String {
    if at.starts_with('/') {
        at.to_string()
    } else {
        format!(
            "/{}",
            at.split('.')
                .map(escape_pointer)
                .collect::<Vec<_>>()
                .join("/")
        )
    }
}

fn escape_pointer(segment: &str) -> String {
    segment.replace('~', "~0").replace('/', "~1")
}

pub fn value_to_summary(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_string())
}
