use atlas_cli_v2_templates::{InputError, Template};
use serde_json::{Value, json};

const EXAMPLE: &str = include_str!("fixtures/example.ncl");

fn template() -> Template {
    Template::parse(EXAMPLE).unwrap()
}

fn render(raw_inputs: &[&str]) -> Value {
    let template = template();
    let raw_inputs = raw_inputs
        .iter()
        .map(|input| (*input).to_owned())
        .collect::<Vec<_>>();
    let inputs = template.parse_inputs(&raw_inputs).unwrap();
    template.render(&inputs).unwrap()
}

#[test]
fn key_value_inputs_render_exact_output() {
    let template = template();
    let inputs = template
        .parse_inputs(&[
            "example=example-override".to_owned(),
            "groupId=my-special-group".to_owned(),
            "limit=42".to_owned(),
            "count=3".to_owned(),
            "backup=true".to_owned(),
            "tags=a".to_owned(),
            "tags=b".to_owned(),
            "tier=M5".to_owned(),
        ])
        .unwrap();
    let output = template.render(&inputs).unwrap();

    assert_eq!(
        output["url_parameters"],
        json!({"groupId": "my-special-group"})
    );
    assert_eq!(output["query_parameters"], json!({"limit": 42.0}));
    assert_eq!(
        output["request"],
        json!({
            "example": "example-override",
            "count": 3.0,
            "tags": ["a", "b"],
            "tier": "M5",
            "backupEnabled": true,
            "pitEnabled": true,
        })
    );
}

#[test]
fn typed_input_applies_defaults_and_optional_fields() {
    let output = render(&["example=example", "groupId=my-special-group"]);
    assert!(output["query_parameters"].as_object().unwrap().is_empty());
    assert_eq!(output["request"]["example"], "example");
    assert_eq!(output["request"]["count"], 1.0);
    assert_eq!(output["request"]["tags"], json!([]));
    assert_eq!(output["request"]["tier"], "M2");
    assert!(output["request"].get("backupEnabled").is_none());
}

#[test]
fn enum_values_are_validated_by_nickel() {
    let error = template()
        .parse_inputs(&["groupId=g".to_owned(), "tier=M42".to_owned()])
        .unwrap_err();
    assert!(matches!(error, InputError::InvalidInput { .. }));
}

#[test]
fn unknown_inputs_are_rejected() {
    let error = template()
        .parse_inputs(&["unknown=a".to_owned()])
        .unwrap_err();
    assert!(matches!(error, InputError::UnknownInput { .. }));
}

#[test]
fn argument_text_cannot_escape_into_nickel_source() {
    let injected = "group\"; let escaped = 1; #";
    let output = render(&[&format!("groupId={injected}")]);
    assert_eq!(
        output["url_parameters"]["groupId"],
        Value::String(injected.to_owned())
    );
}
