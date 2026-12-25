use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_4dref"))
        .args(args)
        .output()
        .expect("4dref should start")
}

#[test]
fn version_json_is_machine_readable() {
    let output = run(&["version", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["ok"], true);
    assert_eq!(value["name"], "4dref");
    assert_eq!(value["references"], serde_json::json!(["form", "catalog"]));
}

#[test]
fn unknown_reference_uses_stable_exit_code() {
    let output = run(&["form", "object", "does-not-exist", "--format", "json"]);
    assert_eq!(output.status.code(), Some(3));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["code"], 3);
    assert_eq!(value["error"]["kind"], "unknown_object");
}

#[test]
fn form_property_includes_declared_enum() {
    let output = run(&[
        "form",
        "property",
        "listbox.selectionMode",
        "--format",
        "json",
    ]);
    assert_eq!(output.status.code(), Some(0));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        value["allowedValues"],
        serde_json::json!(["multiple", "none", "single"])
    );
    assert_eq!(value["object"], "listbox");
}

#[test]
fn catalog_element_reports_constraints() {
    let output = run(&["catalog", "element", "table", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["name"], "table");
    assert!(value["attributes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| { a["name"] == "name" && a["required"] == true }));
}

#[test]
fn token_budget_fails_without_partial_output() {
    let output = run(&[
        "schema",
        "get",
        "form",
        "--format",
        "raw",
        "--max-tokens",
        "1",
    ]);
    assert_eq!(output.status.code(), Some(11));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("token"), "{stderr}");
}

#[test]
fn invalid_form_json_is_a_validation_failure() {
    let directory = std::env::temp_dir().join(format!("4dref-test-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("broken.4DForm");
    std::fs::write(&path, "{").unwrap();
    let output = run(&[
        "schema",
        "validate",
        "form",
        path.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(output.status.code(), Some(6));
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn version_explicit_variant_is_not_silently_substituted() {
    let output = run(&["schema", "describe", "form@1999", "--format", "json"]);
    assert_eq!(output.status.code(), Some(4));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["details"]["requestedVersion"], "1999");
}
