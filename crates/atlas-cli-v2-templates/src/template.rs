use std::collections::{BTreeSet, HashMap};

use nickel_lang_core::{eval::value::Container, term::record::RecordData};
use serde_json::Value;

use crate::{
    InputError, InputField, NickelProgramError, ParseError, ParseValidationError, RenderError,
    TemplateInput,
    input::{
        InputType, default_values, parse_input_field, parse_input_value, validate_input_declaration,
    },
};

/// A parsed Nickel request template.
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    operation_id: String,
    api_version: String,
    input: Vec<InputField>,
    uses_command_input: bool,
    source: String,
}

impl Template {
    pub fn operation_id(&self) -> &str {
        &self.operation_id
    }

    pub fn api_version(&self) -> &str {
        &self.api_version
    }

    /// Returns input metadata in template declaration order.
    ///
    /// Raw `key=value` strings passed to [`Template::parse_inputs`] are matched to these
    /// fields by name.
    pub fn input(&self) -> &[InputField] {
        &self.input
    }

    /// Whether the template imports `nickelfs://command_input.json` and so
    /// consumes the JSON collected from the command's flags and file.
    ///
    /// Determined by a literal scan of the source: importing requires the exact
    /// URL, so this never misses an import; a comment mentioning the URL also
    /// counts, which only means command input is offered when it may be unused.
    #[must_use]
    pub fn uses_command_input(&self) -> bool {
        self.uses_command_input
    }

    pub fn parse(source: &str) -> Result<Self, ParseError> {
        let source_name = "<unknown>";
        let mut program =
            crate::runtime::template_program(source, source_name).map_err(ParseError::Build)?;
        let value = match program.eval_record_spine() {
            Ok(value) => value,
            Err(error) => {
                return Err(ParseError::Nickel {
                    operation_id: source_name.to_owned(),
                    source: NickelProgramError::new(error, program.files()),
                });
            }
        };
        let record = match value.as_record() {
            Some(Container::Alloc(record)) => record,
            _ => {
                return Err(ParseError::validation(
                    source_name,
                    ParseValidationError::MustBeRecord("template"),
                ));
            }
        };

        let operation_id = required_string(
            record.fields.get(&ident("operation_id")),
            source_name,
            "operation_id",
        )?;
        let operation_name = operation_id.as_str();
        if !operation_id
            .chars()
            .all(|character| character.is_ascii_alphanumeric())
            || !operation_id
                .chars()
                .next()
                .is_some_and(|character| character.is_ascii_alphabetic())
        {
            return Err(ParseError::validation(
                operation_name,
                ParseValidationError::InvalidOperationId,
            ));
        }
        let api_version = required_string(
            record.fields.get(&ident("api_version")),
            operation_name,
            "api_version",
        )?;
        let input_field = record.fields.get(&ident("input")).ok_or_else(|| {
            ParseError::validation(operation_name, ParseValidationError::MissingField("input"))
        })?;
        if !input_field.metadata.not_exported() {
            return Err(ParseError::validation(
                operation_name,
                ParseValidationError::NotExported("input"),
            ));
        }

        let input_value = input_field
            .value
            .as_ref()
            .and_then(|value| value.as_record())
            .ok_or_else(|| {
                ParseError::validation(operation_name, ParseValidationError::MustBeRecord("input"))
            })?;
        let mut inputs = Vec::new();
        if let Container::Alloc(input_record) = input_value {
            // Declaration checks are pure metadata inspections, so they report
            // before the defaults probe can preempt them. (Scalar defaults are
            // already evaluated by the spine at this point, so an eval error in
            // one of those surfaces before these checks.)
            for (field_name, field) in &input_record.fields {
                validate_input_declaration(operation_name, field_name.label(), field)?;
            }
            // Scalar defaults are already evaluated by the spine and read
            // directly; only structured defaults pay the probe program.
            let defaults = default_values(operation_name, source, input_record)?;
            inputs.reserve(input_record.fields.len());
            for (field_name, field) in &input_record.fields {
                inputs.push(parse_input_field(
                    operation_name,
                    field_name.label(),
                    field,
                    &defaults,
                )?);
            }
        }

        let mut names = BTreeSet::new();
        for input in &inputs {
            if !names.insert(&input.name) {
                return Err(ParseError::validation(
                    operation_name,
                    ParseValidationError::DuplicateInputField(input.name.clone()),
                ));
            }
        }

        validate_outputs(record, operation_name)?;

        Ok(Self {
            operation_id,
            api_version,
            input: inputs,
            uses_command_input: source.contains(crate::runtime::COMMAND_INPUT_URL),
            source: source.to_owned(),
        })
    }

    /// Parses raw `key=value` inputs into typed values for [`Template::render`].
    ///
    /// Each string is split on its first `=`. Repeating a key supplies multiple values
    /// to an `Array String` field in occurrence order; scalar fields require exactly one
    /// value. Missing fields use their defaults, and optional fields without defaults are
    /// omitted. Unknown keys and scalar keys supplied multiple times are rejected.
    pub fn parse_inputs(&self, inputs: &[impl AsRef<str>]) -> Result<TemplateInput, InputError> {
        let mut raw_values: HashMap<&str, Vec<&str>> = HashMap::new();
        for input in inputs.iter().map(AsRef::as_ref) {
            let Some((name, value)) = input.split_once('=') else {
                return Err(InputError::InvalidPair {
                    operation_id: self.operation_id.clone(),
                    input: input.to_owned(),
                });
            };
            if name.is_empty() {
                return Err(InputError::InvalidPair {
                    operation_id: self.operation_id.clone(),
                    input: input.to_owned(),
                });
            }
            if !self.input.iter().any(|field| field.name == name) {
                return Err(InputError::UnknownInput {
                    operation_id: self.operation_id.clone(),
                    field: name.to_owned(),
                });
            }
            raw_values.entry(name).or_default().push(value);
        }

        let mut values = serde_json::Map::new();
        for field in &self.input {
            if let Some(raw) = raw_values.get(field.name.as_str()) {
                let value =
                    parse_input_value(field, raw).map_err(|source| InputError::InvalidInput {
                        operation_id: self.operation_id.clone(),
                        field: field.name.clone(),
                        source,
                    })?;
                values.insert(field.name.clone(), value);
            } else if let Some(default) = &field.default {
                values.insert(field.name.clone(), default.clone());
            } else if field.required {
                return Err(InputError::MissingInput {
                    operation_id: self.operation_id.clone(),
                    field: field.name.clone(),
                });
            }
        }
        Ok(TemplateInput { values })
    }

    /// Renders the template with typed values returned by [`Template::parse_inputs`]
    /// and the JSON collected from the command's flags and file.
    ///
    /// The JSON is registered as the `nickelfs://command_input.json` virtual file,
    /// which templates import directly. Pass `None` when the command collected
    /// nothing; it is registered as the empty canonical sections, so templates
    /// can merge `command_input` without guards. A supplied value keeps its
    /// content verbatim - including JSON null, which is data, not the absence
    /// of it - gaining only its missing sections; any other non-object is
    /// rejected.
    pub fn render(
        &self,
        input: &TemplateInput,
        command_input: Option<&Value>,
    ) -> Result<Value, RenderError> {
        let enum_fields = self
            .input
            .iter()
            .filter(|field| matches!(field.value_type, InputType::Enum(_)))
            .map(|field| field.name.as_str())
            .collect::<Vec<_>>();
        crate::runtime::render_source(
            &self.operation_id,
            &self.source,
            &enum_fields,
            &input.values,
            command_input,
        )
    }
}

/// Validates that every output field is present, exported, and a record.
fn validate_outputs(record: &RecordData, source_name: &str) -> Result<(), ParseError> {
    for output in ["url_parameters", "query_parameters", "request"] {
        let field = record.fields.get(&ident(output)).ok_or_else(|| {
            ParseError::validation(source_name, ParseValidationError::MissingField(output))
        })?;
        if field.metadata.not_exported() {
            return Err(ParseError::validation(
                source_name,
                ParseValidationError::MustBeExported(output),
            ));
        }
        // Some operations POST an array of objects (access-list entries), so
        // the request output may be a record or such an array; the parameter
        // outputs must be records. Only the shape is checked here: at spine
        // time an array's items are unevaluated, so the render-time validation
        // checks they are records.
        let allows_array = output == "request";
        let value_kind_ok = field.value.as_ref().is_some_and(|value| {
            value.as_record().is_some() || (allows_array && value.as_array().is_some())
        });
        if !value_kind_ok {
            return Err(ParseError::validation(
                source_name,
                ParseValidationError::MustBeRecord(output),
            ));
        }
    }
    Ok(())
}

fn required_string(
    field: Option<&nickel_lang_core::term::record::Field>,
    source_name: &str,
    name: &'static str,
) -> Result<String, ParseError> {
    let field = field.ok_or_else(|| {
        ParseError::validation(source_name, ParseValidationError::MissingField(name))
    })?;
    if !field.metadata.not_exported() {
        return Err(ParseError::validation(
            source_name,
            ParseValidationError::NotExported(name),
        ));
    }
    field
        .value
        .as_ref()
        .and_then(|value| serde_json::to_value(value).ok())
        .and_then(|value| value.as_str().map(ToOwned::to_owned))
        .ok_or_else(|| {
            ParseError::validation(source_name, ParseValidationError::MustBeString(name))
        })
}

fn ident(name: &str) -> nickel_lang_core::identifier::LocIdent {
    nickel_lang_core::identifier::Ident::new(name).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InputFieldValidationError;

    const VALID: &str = include_str!("../tests/fixtures/valid.ncl");
    const MINIMAL: &str = include_str!("../tests/fixtures/minimal.ncl");

    /// Replaces `from` with `to` in `source`, asserting the pattern exists so a
    /// fixture edit cannot silently turn a mutation into a no-op.
    fn replacing(source: &str, from: &str, to: &str) -> String {
        assert!(source.contains(from), "fixture no longer contains `{from}`");
        source.replace(from, to)
    }

    fn with_input(field: &str) -> String {
        replacing(
            MINIMAL,
            "  input | not_exported = {},",
            &format!("  input | not_exported = {{ {field} }},"),
        )
    }

    fn without_line(source: &str, line: &str) -> String {
        assert!(source.contains(line), "fixture no longer contains `{line}`");
        source
            .lines()
            .filter(|current| *current != line)
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn parses_metadata_in_declaration_order() {
        let template = Template::parse(VALID).unwrap();
        assert_eq!(template.operation_id(), "createCluster");
        assert_eq!(template.api_version(), "2023-02-01");
        let names: Vec<_> = template
            .input()
            .iter()
            .map(|field| field.name.as_str())
            .collect();
        assert_eq!(
            names,
            ["groupId", "limit", "count", "backup", "tags", "tier"]
        );
    }

    #[test]
    fn allows_empty_input() {
        let template = Template::parse(MINIMAL).unwrap();
        assert!(template.input().is_empty());
    }

    #[test]
    fn reports_whether_the_template_uses_command_input() {
        // the example fixture imports the command input
        let template = Template::parse(EXAMPLE).unwrap();
        assert!(template.uses_command_input());
        // the minimal fixture does not
        let template = Template::parse(MINIMAL).unwrap();
        assert!(!template.uses_command_input());
    }

    #[test]
    fn rejects_malformed_template() {
        assert!(matches!(
            Template::parse("{"),
            Err(ParseError::Nickel { .. })
        ));
    }

    #[test]
    fn formats_nickel_program_errors_as_diagnostics() {
        let error = Template::parse("{").unwrap_err();
        let ParseError::Nickel { source, .. } = error else {
            panic!("expected a Nickel parse error");
        };
        let message = source.to_string();
        assert!(message.contains("error"), "{message}");
        assert!(!message.contains("ParseErrors"), "{message}");
    }

    #[test]
    fn rejects_template_evaluation_failure() {
        let source = replacing(MINIMAL, "\"createCluster\"", "1 + \"bad\"");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Nickel { .. })
        ));
    }

    #[test]
    fn rejects_non_record_template() {
        assert!(matches!(
            Template::parse("1"),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_missing_operation_id() {
        let source = without_line(
            MINIMAL,
            "  operation_id | not_exported = \"createCluster\",",
        );
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_missing_operation_id_with_windows_line_endings() {
        // Normalize to LF before converting to CRLF: on Windows checkouts the
        // fixture already has CRLF endings, and converting those again would
        // produce `\r\r\n`, whose lines `without_line` cannot match. The
        // normalization step is load-bearing, not redundant.
        let source = MINIMAL.replace("\r\n", "\n").replace('\n', "\r\n");
        let source = without_line(
            &source,
            "  operation_id | not_exported = \"createCluster\",",
        );
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_non_string_operation_id() {
        let source = replacing(MINIMAL, "\"createCluster\"", "1");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_unexported_operation_id() {
        let source = replacing(MINIMAL, "operation_id | not_exported", "operation_id");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_invalid_operation_id() {
        let source = replacing(MINIMAL, "createCluster", "get_cluster");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_unexported_api_version() {
        let source = replacing(MINIMAL, "api_version | not_exported", "api_version");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_missing_api_version() {
        let source = without_line(MINIMAL, "  api_version | not_exported = \"2023-02-01\",");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_missing_input() {
        let source = without_line(MINIMAL, "  input | not_exported = {},");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_unexported_input() {
        let source = replacing(MINIMAL, "input | not_exported", "input");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_non_record_input() {
        let source = replacing(
            MINIMAL,
            "  input | not_exported = {},",
            "  input | not_exported = 1,",
        );
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn accepts_quoted_field_names() {
        // Nickel validates field names; anything it parses, including quoted
        // names, is accepted and usable as a template parameter.
        let source = with_input("\"foo-bar\" | String | doc \"foo\"");
        let template = Template::parse(&source).unwrap();
        assert_eq!(template.input()[0].name, "foo-bar");
        let inputs = template.parse_inputs(&["foo-bar=bar"]).unwrap();
        assert!(template.render(&inputs, None).is_ok());
    }

    #[test]
    fn probe_handles_field_names_that_need_escaping() {
        // Structured defaults go through a probe that interpolates field names
        // into Nickel source; a name with a quote, a backslash, or one that is
        // a Nickel keyword must round-trip through that interpolation.
        for name in ["\"a\\\"b\"", "\"if\"", "\"\\\"\""] {
            let source = with_input(&format!(
                "{name} | Array String | doc \"x\" | default = [\"a\"]"
            ));
            let template = Template::parse(&source).unwrap();
            assert!(
                template.input()[0].default.is_some(),
                "default for {name} should be probed"
            );
            assert_eq!(template.input()[0].default, Some(serde_json::json!(["a"])));
        }
    }

    #[test]
    fn rejects_missing_doc() {
        let source = with_input("foo | String");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_missing_annotation() {
        let source = with_input("foo | doc \"foo\"");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_dyn_annotation() {
        let source = with_input("foo | Dyn | doc \"foo\"");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_unsupported_annotation() {
        let source = replacing(VALID, "Array String", "Array Number");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_empty_input_field_name() {
        let source = with_input("\"\" | String | doc \"foo\"");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_default_type_mismatch() {
        let source = with_input("foo | String | doc \"foo\" | default = { a = 1 }");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation {
                source: ParseValidationError::InputField(
                    InputFieldValidationError::DefaultTypeMismatch(_)
                ),
                ..
            })
        ));
    }

    #[test]
    fn rejects_default_annotation_without_value() {
        let source = with_input("foo | String | doc \"foo\" | default");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_default_evaluation_failure() {
        let source = with_input("foo | String | doc \"foo\" | default = input.missing");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Nickel { .. })
        ));
    }

    #[test]
    fn rejects_default_serialization_failure() {
        let source = with_input("foo | String | doc \"foo\" | default = { a = fun x => x }");
        assert!(Template::parse(&source).is_err());
    }

    #[test]
    fn rejects_missing_output() {
        let source = without_line(MINIMAL, "  request = {},");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn rejects_unexported_output() {
        let source = replacing(MINIMAL, "  request = {},", "  request | not_exported = {},");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    #[test]
    fn accepts_array_request_output() {
        let source = r#"
{
  operation_id | not_exported = "createAccess",
  api_version | not_exported = "2023-01-01",
  input | not_exported = {},
  url_parameters = {},
  query_parameters = {},
  request = [{ ipAddress = "192.168.1.15" }],
}
"#;
        assert!(Template::parse(source).is_ok());
    }

    #[test]
    fn rejects_array_parameter_outputs() {
        // Review feedback: the array allowance is for request bodies only;
        // url and query parameters must be records at parse time too.
        for field in ["url_parameters", "query_parameters"] {
            let source = replacing(
                MINIMAL,
                &format!("  {field} = {{}},"),
                &format!("  {field} = [1],"),
            );
            assert!(
                Template::parse(&source).is_err(),
                "{field} accepted an array"
            );
        }
    }

    #[test]
    fn rejects_non_record_output() {
        let source = replacing(MINIMAL, "  request = {},", "  request = 1,");
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Validation { .. })
        ));
    }

    const EXAMPLE: &str = include_str!("../tests/fixtures/example.ncl");

    fn raw_inputs(inputs: &[(&str, &str)]) -> Vec<String> {
        inputs
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect()
    }

    fn parse(template: &Template, inputs: &[(&str, &str)]) -> Result<TemplateInput, InputError> {
        template.parse_inputs(&raw_inputs(inputs))
    }

    fn render(template: &Template, inputs: &[(&str, &str)]) -> Result<Value, RenderError> {
        render_with_command_input(template, inputs, None)
    }

    fn render_with_command_input(
        template: &Template,
        inputs: &[(&str, &str)],
        command_input: Option<&Value>,
    ) -> Result<Value, RenderError> {
        let inputs = parse(template, inputs).unwrap();
        template.render(&inputs, command_input)
    }

    #[test]
    fn renders_named_values_and_defaults() {
        let template = Template::parse(EXAMPLE).unwrap();
        let output = render(&template, &[("example", "example"), ("groupId", "group")]).unwrap();
        assert_eq!(output["url_parameters"]["groupId"], "group");
        assert_eq!(output["request"]["example"], "example");
        assert_eq!(output["request"]["count"], 1.0);
        assert_eq!(output["request"]["tags"], serde_json::json!([]));
        assert_eq!(output["request"]["tier"], "M2");
    }

    #[test]
    fn renders_command_input_json() {
        let source = r#"
let command_input = import "nickelfs://command_input.json" in
{
  operation_id | not_exported = "createCluster",
  api_version | not_exported = "2023-02-01",
  input | not_exported = {
    example | String | doc "a parameter used as an example" | default = "sensible-default",
  },
  url_parameters = {},
  query_parameters = {},
  request = command_input.request & { example | default = input.example },
}
"#;
        let template = Template::parse(source).unwrap();
        let command_input = serde_json::json!({
            "request": { "priority": "high", "options": { "sparse": true } }
        });
        let output = render_with_command_input(&template, &[], Some(&command_input)).unwrap();
        assert_eq!(output["request"]["example"], "sensible-default");
        assert_eq!(output["request"]["priority"], "high");
        assert_eq!(output["request"]["options"]["sparse"], true);
    }

    #[test]
    fn renders_command_input_placeholder_when_not_provided() {
        let source = r#"
let command_input = import "nickelfs://command_input.json" in
{
  operation_id | not_exported = "createCluster",
  api_version | not_exported = "2023-02-01",
  input | not_exported = {
    example | String | doc "a parameter used as an example" | default = "sensible-default",
  },
  url_parameters = {},
  query_parameters = {},
  request = command_input.request & { example | default = input.example },
}
"#;
        let template = Template::parse(source).unwrap();
        let output = render_with_command_input(&template, &[], None).unwrap();
        assert_eq!(
            output["request"],
            serde_json::json!({ "example": "sensible-default" })
        );
    }

    #[test]
    fn rejects_unknown_nickelfs_imports() {
        let source = replacing(
            MINIMAL,
            "{",
            r#"let leak = import "nickelfs://input.json" in {"#,
        );
        assert!(matches!(
            Template::parse(&source),
            Err(ParseError::Nickel { .. })
        ));
    }

    #[test]
    fn rejects_missing_required_and_unknown_inputs() {
        let template = Template::parse(EXAMPLE).unwrap();
        assert!(matches!(
            parse(&template, &[]),
            Err(InputError::MissingInput { .. })
        ));
        assert!(matches!(
            parse(&template, &[("unknown", "a")]),
            Err(InputError::UnknownInput { .. })
        ));
    }

    #[test]
    fn parses_numbers_booleans_arrays_and_enums() {
        let template = Template::parse(EXAMPLE).unwrap();
        let output = render(
            &template,
            &[
                ("example", "example"),
                ("groupId", "group"),
                ("limit", "42"),
                ("count", "3"),
                ("backup", "true"),
                ("tags", "a"),
                ("tags", "b"),
                ("tier", "M5"),
            ],
        )
        .unwrap();
        assert_eq!(output["query_parameters"]["limit"], 42.0);
        assert_eq!(output["request"]["count"], 3.0);
        assert_eq!(output["request"]["backupEnabled"], true);
        assert_eq!(output["request"]["tags"], serde_json::json!(["a", "b"]));
        assert_eq!(output["request"]["tier"], "M5");
    }

    #[test]
    fn preserves_empty_string_array_items() {
        let template = Template::parse(EXAMPLE).unwrap();
        let output = render(&template, &[("groupId", "group"), ("tags", "")]).unwrap();
        assert_eq!(output["request"]["tags"], serde_json::json!([""]));
    }

    #[test]
    fn splits_raw_inputs_only_on_the_first_equals_sign() {
        let template = Template::parse(EXAMPLE).unwrap();
        let output = render(&template, &[("groupId", "group=with=equals")]).unwrap();
        assert_eq!(output["url_parameters"]["groupId"], "group=with=equals");
    }

    #[test]
    fn rejects_malformed_raw_inputs() {
        let template = Template::parse(EXAMPLE).unwrap();
        assert!(matches!(
            template.parse_inputs(&["groupId".to_owned()]),
            Err(InputError::InvalidPair { .. })
        ));
        assert!(matches!(
            template.parse_inputs(&["=group".to_owned()]),
            Err(InputError::InvalidPair { .. })
        ));
    }

    #[test]
    fn rejects_duplicate_scalar_inputs() {
        let template = Template::parse(EXAMPLE).unwrap();
        assert!(matches!(
            parse(&template, &[("groupId", "a"), ("groupId", "b")]),
            Err(InputError::InvalidInput {
                source: crate::InputValueError::ExpectedSingleValue,
                ..
            })
        ));
    }

    #[test]
    fn rejects_invalid_typed_values() {
        let template = Template::parse(EXAMPLE).unwrap();
        assert!(matches!(
            parse(
                &template,
                &[("groupId", "group"), ("limit", "not-a-number")]
            ),
            Err(InputError::InvalidInput { .. })
        ));
        assert!(matches!(
            parse(&template, &[("groupId", "group"), ("tier", "M42")]),
            Err(InputError::InvalidInput { .. })
        ));
    }

    #[test]
    fn rejects_non_finite_numbers() {
        let template = Template::parse(EXAMPLE).unwrap();
        for bad in ["nan", "NaN", "inf", "-inf", "infinity"] {
            assert!(
                matches!(
                    parse(&template, &[("groupId", "g"), ("limit", bad)]),
                    Err(InputError::InvalidInput { .. })
                ),
                "limit={bad} should not parse"
            );
        }
    }

    #[test]
    fn rejects_invalid_integer_and_boolean_inputs() {
        let template = Template::parse(EXAMPLE).unwrap();
        assert!(matches!(
            parse(
                &template,
                &[("groupId", "group"), ("count", "not-an-integer")]
            ),
            Err(InputError::InvalidInput { .. })
        ));
        assert!(matches!(
            parse(
                &template,
                &[("groupId", "group"), ("backup", "not-a-boolean")]
            ),
            Err(InputError::InvalidInput { .. })
        ));
    }
}
