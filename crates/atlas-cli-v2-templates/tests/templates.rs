use atlas_cli_v2_templates::create_cluster::{ExampleInput, render_example};
use serde_json::{Value, json};

fn input() -> ExampleInput {
    ExampleInput {
        example: "example-override".to_owned(),
        group_id: "my-special-group".to_owned(),
        limit: Some(42.0),
        count: 3,
        backup: true,
        tags: vec!["a".to_owned(), "b".to_owned()],
        tier: "M5".to_owned(),
    }
}

fn input_with_defaults() -> ExampleInput {
    serde_json::from_value(json!({"groupId": "my-special-group"})).unwrap()
}

#[test]
fn typed_template_renders_exact_output() {
    let output = render_example(input()).unwrap();
    assert_eq!(
        output.url_parameters,
        json!({"groupId": "my-special-group"})
            .as_object()
            .cloned()
            .unwrap()
    );
    assert_eq!(
        output.query_parameters,
        json!({"limit": 42.0}).as_object().cloned().unwrap()
    );
    assert_eq!(
        output.request,
        json!({
            "example": "example-override",
            "count": 3.0,
            "tags": ["a", "b"],
            "tier": "M5",
            "backupEnabled": true,
            "pitEnabled": true,
        })
        .as_object()
        .cloned()
        .unwrap()
    );
}

#[test]
fn typed_input_applies_defaults_and_optional_fields() {
    let output = render_example(input_with_defaults()).unwrap();
    assert!(output.query_parameters.is_empty());
    assert_eq!(
        output.request.get("example"),
        Some(&json!("sensible-default"))
    );
    assert_eq!(output.request.get("count"), Some(&json!(1.0)));
    assert_eq!(output.request.get("tier"), Some(&json!("M2")));
    assert!(!output.request.contains_key("backupEnabled"));
}

#[test]
fn enum_values_are_validated_by_nickel() {
    let mut input = input_with_defaults();
    input.tier = "M42".to_owned();
    assert!(render_example(input).is_err());
}

#[test]
fn unknown_fields_are_rejected_by_input_deserialization() {
    assert!(
        serde_json::from_value::<ExampleInput>(json!({
            "groupId": "g",
            "surprise": true
        }))
        .is_err()
    );
}

#[test]
fn argument_text_cannot_escape_into_nickel_source() {
    let injected = "group\"; let escaped = 1; #";
    let mut input = input_with_defaults();
    input.group_id = injected.to_owned();
    let output = render_example(input).unwrap();
    assert_eq!(
        output.url_parameters.get("groupId"),
        Some(&Value::String(injected.to_owned()))
    );
}
