//! Embedded reference registry.
//!
//! The registry deliberately exposes semantic identifiers, never file paths.
//! Paths below are implementation details used by embedded providers.

use crate::error::{AppError, Result, EXIT_CORRUPT};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const FORM_SCHEMA: &[u8] = include_bytes!("../data/form/formsSchema.json");
pub const CATALOG_BASE_DTD: &[u8] = include_bytes!("../data/catalog/base.dtd");
pub const CATALOG_CORE_DTD: &[u8] = include_bytes!("../data/catalog/base_core.dtd");
pub const CATALOG_COMMON_DTD: &[u8] = include_bytes!("../data/catalog/common.dtd");

pub const FORM_CHECKSUM: &str = "224245452f73194e786419e3efe48c1712d8ac555d55d582ad64bbc64163d608";
pub const CATALOG_BASE_CHECKSUM: &str =
    "32c158e1706c6bc59847ba7198fd480e080e40d1808c69c5d16159954d08f2aa";
pub const CATALOG_CORE_CHECKSUM: &str =
    "39eafde17b88a631c4b3c00d4062019f51505e91f9733c83aa251a07ac690859";
pub const CATALOG_COMMON_CHECKSUM: &str =
    "c097dfde3ac1d2362222003cfec6be1ae5237ddc11f28bbe483836976bda890f";

pub const FORM_SOURCE: &str = "miyako/skills 4d-skills/schemas/4dform/formsSchema.json";
pub const CATALOG_SOURCE: &str = "miyako/skills 4d-skills/schemas/4dcatalog";
pub const DATA_SNAPSHOT: &str = "2026-12-25";
pub const SKILLS_COMMIT: &str = "d58e1e6f5bbea9f93bca7d31f6d741b49011ca72";

#[derive(Debug, Clone, Serialize)]
pub struct Reference {
    pub id: &'static str,
    pub display_name: &'static str,
    pub description: &'static str,
    pub format: &'static str,
    pub provider: &'static str,
    pub authority: &'static str,
    pub version: &'static str,
    pub supported_4d_versions: Vec<&'static str>,
    pub checksum: &'static str,
    pub checksum_algorithm: &'static str,
    pub dependencies: Vec<&'static str>,
    pub operations: Vec<&'static str>,
    pub source: Source,
}

#[derive(Debug, Clone, Serialize)]
pub struct Source {
    pub repository: &'static str,
    pub path: &'static str,
    pub snapshot: &'static str,
    pub upstream_commit: &'static str,
    pub note: &'static str,
}

impl Reference {
    pub fn checksum_matches(&self) -> bool {
        match self.id {
            "form" => sha256_hex(FORM_SCHEMA) == FORM_CHECKSUM,
            "catalog" => {
                sha256_hex(CATALOG_BASE_DTD) == CATALOG_BASE_CHECKSUM
                    && sha256_hex(CATALOG_CORE_DTD) == CATALOG_CORE_CHECKSUM
                    && sha256_hex(CATALOG_COMMON_DTD) == CATALOG_COMMON_CHECKSUM
            }
            _ => false,
        }
    }

    pub fn provenance(&self) -> Value {
        json!({
            "reference": self.id,
            "authority": self.authority,
            "version": self.version,
            "checksum": { "algorithm": "sha256", "value": self.checksum },
            "source": self.source,
        })
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn references() -> Vec<Reference> {
    vec![
        Reference {
            id: "form",
            display_name: "4D Form JSON Schema",
            description: "JSON Schema describing 4D .4DForm source files, including form-level properties and per-object definitions.",
            format: "json-schema",
            provider: "json-schema",
            authority: "project-vendored-official-style-schema",
            version: "current",
            supported_4d_versions: vec!["unknown"],
            checksum: FORM_CHECKSUM,
            checksum_algorithm: "sha256",
            dependencies: vec![],
            operations: vec!["describe", "inspect", "get", "extract", "validate", "search"],
            source: Source {
                repository: "miyako/skills",
                path: "4d-skills/schemas/4dform/formsSchema.json",
                snapshot: DATA_SNAPSHOT,
                upstream_commit: SKILLS_COMMIT,
                note: "Schema is redistributed verbatim from the skills reference snapshot. Its supported 4D versions are not recorded in the source and are therefore reported as unknown.",
            },
        },
        Reference {
            id: "catalog",
            display_name: "4D Catalog DTD",
            description: "Document Type Definition for 4D .4DCatalog XML files, composed from base.dtd, base_core.dtd and common.dtd.",
            format: "dtd",
            provider: "dtd",
            authority: "project-vendored-official-style-dtd",
            version: "current",
            supported_4d_versions: vec!["unknown"],
            checksum: CATALOG_BASE_CHECKSUM,
            checksum_algorithm: "sha256",
            dependencies: vec!["common.dtd", "base_core.dtd"],
            operations: vec!["describe", "inspect", "get", "extract", "validate", "search"],
            source: Source {
                repository: "miyako/skills",
                path: "4d-skills/schemas/4dcatalog",
                snapshot: DATA_SNAPSHOT,
                upstream_commit: SKILLS_COMMIT,
                note: "DTD is redistributed verbatim. DTD validity is syntactic XML validity, not 4D runtime acceptance. Supported 4D versions are not recorded in the source.",
            },
        },
    ]
}

pub const PROVIDERS: &[(&str, &str, &str)] = &[
    (
        "json-schema",
        "available",
        "Inspect, extract and validate JSON Schemas",
    ),
    (
        "dtd",
        "available",
        "Inspect DTD elements, attributes, entities and dependency-closed fragments",
    ),
    (
        "grammar",
        "not-applicable",
        "No formal grammar reference is bundled in this release",
    ),
    (
        "registry",
        "available",
        "Query embedded reference metadata and enumerations",
    ),
    (
        "language-reference",
        "external",
        "Adapter for installed 4d-language-classic and 4d-language-oop executables",
    ),
    (
        "compatibility",
        "unavailable",
        "No authoritative compatibility records are bundled in this release",
    ),
    (
        "calculator",
        "available",
        "Deterministic 4D form geometry calculations ported from the 4dform skill",
    ),
    (
        "validator",
        "available",
        "JSON Schema validation; Catalog DTD validation requires xmllint",
    ),
];

pub fn find_reference(id: &str) -> Option<Reference> {
    let (base, requested_version) = split_id(id);
    let reference = references().into_iter().find(|r| r.id == base)?;
    match requested_version {
        None => Some(reference),
        Some(v) if v == "current" || v == reference.version => Some(reference),
        Some(v) => {
            // Return the reference only after the caller has been told that the
            // explicitly requested version does not exist.
            let _ = v;
            None
        }
    }
}

pub fn resolve_reference(id: &str) -> Result<Reference> {
    let (base, requested_version) = split_id(id);
    let Some(reference) = references().into_iter().find(|r| r.id == base) else {
        let all: Vec<&str> = references().iter().map(|r| r.id).collect();
        return Err(AppError::unknown_reference(id, &all));
    };
    if let Some(v) = requested_version {
        if v != "current" && v != reference.version {
            return Err(AppError::missing_version(base, v, &["current".to_string()]));
        }
    }
    Ok(reference)
}

pub fn split_id(id: &str) -> (&str, Option<&str>) {
    match id.split_once('@') {
        Some((base, version)) => (base, Some(version)),
        None => (id, None),
    }
}

pub fn get_reference(id: &str) -> Result<Reference> {
    resolve_reference(id)
}

pub fn verify_embedded_integrity() -> Result<()> {
    for r in references() {
        if !r.checksum_matches() {
            return Err(AppError::new(
                EXIT_CORRUPT,
                "corrupt_source",
                format!("Embedded checksum mismatch for reference '{}'", r.id),
            )
            .with_suggestion("Reinstall 4dref from a verified release archive."));
        }
    }
    Ok(())
}

pub fn list_references_value() -> Value {
    references()
        .into_iter()
        .map(|r| {
            json!({
                "id": r.id,
                "displayName": r.display_name,
                "description": r.description,
                "format": r.format,
                "provider": r.provider,
                "authority": r.authority,
                "version": r.version,
                "supported4dVersions": r.supported_4d_versions,
                "dependencies": r.dependencies,
                "operations": r.operations,
                "source": r.source,
            })
        })
        .collect()
}
