use atlas_cli_v2_templates::{InputError, Template};
use serde_json::{Value, json};

const EXAMPLE: &str = include_str!("fixtures/example.ncl");

fn template() -> Template {
    Template::parse(EXAMPLE).unwrap()
}

fn render(raw_inputs: &[&str]) -> Value {
    render_with_command_input(raw_inputs, None)
}

fn render_with_command_input(raw_inputs: &[&str], command_input: Option<&Value>) -> Value {
    let template = template();
    let inputs = template.parse_inputs(raw_inputs).unwrap();
    template.render(&inputs, command_input).unwrap()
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
    let output = template.render(&inputs, None).unwrap();

    insta::assert_json_snapshot!(output);
}

#[test]
fn typed_input_applies_defaults_and_optional_fields() {
    let output = render(&["example=example", "groupId=my-special-group"]);
    insta::assert_json_snapshot!(output);
}

#[test]
fn command_input_json_reaches_the_request() {
    let output = render_with_command_input(
        &["example=example", "groupId=my-special-group"],
        Some(&json!({ "request": { "priority": "high", "options": { "sparse": true } } })),
    );
    insta::assert_json_snapshot!(output);
}

#[test]
fn command_input_and_typed_inputs_compose_the_request() {
    let output = render_with_command_input(
        &["example=example", "groupId=my-special-group"],
        Some(&json!({ "request": { "db": "sample_airbnb", "collection": "listings" } })),
    );
    insta::assert_json_snapshot!(output);
}

#[test]
fn command_input_overrides_typed_inputs_and_defaults() {
    // a flag-supplied typed value loses to the command input
    let output = render_with_command_input(
        &["example=flag-value", "groupId=g"],
        Some(&json!({ "request": { "example": "from-command-input" } })),
    );
    assert_eq!(output["request"]["example"], "from-command-input");
    // so does a typed default, with no flag supplied
    let output = render_with_command_input(
        &["groupId=g"],
        Some(&json!({ "request": { "example": "from-command-input" } })),
    );
    assert_eq!(output["request"]["example"], "from-command-input");
    // without command input, the typed value fills the gap
    let output = render(&["example=flag-value", "groupId=g"]);
    assert_eq!(output["request"]["example"], "flag-value");
}

#[test]
fn rejects_non_object_command_input() {
    let template = template();
    let inputs = template.parse_inputs(&["groupId=g"]).unwrap();
    let error = template.render(&inputs, Some(&json!([1, 2]))).unwrap_err();
    assert!(matches!(
        error,
        atlas_cli_v2_templates::RenderError::InvalidCommandInput { .. }
    ));
}

#[test]
fn null_command_input_reaches_the_template_as_data() {
    let source = r#"
let command_input = import "nickelfs://command_input.json" in
{
  operation_id | not_exported = "createCluster",
  api_version | not_exported = "2023-02-01",
  input | not_exported = {},
  url_parameters = {},
  query_parameters = {},
  request = (if command_input == null then { from = "is-null" } else command_input.request),
}
"#;
    let template = Template::parse(source).unwrap();
    let no_inputs: [&str; 0] = [];
    let inputs = template.parse_inputs(&no_inputs).unwrap();
    let output = template.render(&inputs, Some(&Value::Null)).unwrap();
    assert_eq!(output["request"]["from"], "is-null");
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
