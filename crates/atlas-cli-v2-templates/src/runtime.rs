use crate::TemplateOutput;
use nickel_lang::Context;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::TemplateError;

pub(crate) fn input_to_map<T: Serialize>(
    source: &str,
    input: &T,
) -> Result<Map<String, Value>, TemplateError> {
    match serde_json::to_value(input).map_err(|error| TemplateError::Json {
        template: source.to_owned(),
        message: error.to_string(),
    })? {
        Value::Object(input) => Ok(input),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Err(TemplateError::Json {
                template: source.to_owned(),
                message: "serialized input was not an object".to_owned(),
            })
        }
    }
}

pub(crate) fn render_source(
    source_name: &str,
    source: &str,
    enum_fields: &[&str],
    input: &Map<String, Value>,
) -> Result<TemplateOutput, TemplateError> {
    let input_json = serde_json::to_string(input).map_err(|error| TemplateError::Json {
        template: source_name.to_owned(),
        message: error.to_string(),
    })?;
    let input_literal =
        serde_json::to_string(&input_json).map_err(|error| TemplateError::Json {
            template: source_name.to_owned(),
            message: error.to_string(),
        })?;
    let provided_adjustment = enum_conversions(enum_fields);
    let program = format!(
        "let template = ({source}) in\n\
         let provided = std.deserialize 'Json {input_literal} in\n\
         {provided_adjustment}\
         let configured = template & {{ input = template.input & provided }} in\n\
         {{\n\
           url_parameters = configured.url_parameters,\n\
           query_parameters = configured.query_parameters,\n\
           request = configured.request,\n\
         }}\n"
    );
    let mut context = Context::new().with_source_name(source_name.to_owned());
    let expression =
        context
            .eval_deep_for_export(&program)
            .map_err(|error| TemplateError::Evaluation {
                template: source_name.to_owned(),
                message: format!("{error:?}"),
            })?;
    expression.to_serde().map_err(|error| TemplateError::Json {
        template: source_name.to_owned(),
        message: error.to_string(),
    })
}

fn enum_conversions(fields: &[&str]) -> String {
    fields
        .iter()
        .map(|name| {
            format!(
                "let provided = if std.record.has_field \"{name}\" provided then\n\
                 std.record.remove \"{name}\" provided \
                 & {{ {name} = (provided.{name} | std.enum.TagOrString) }}\n\
                 else provided in\n"
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde::ser::Error as _;

    use super::*;

    struct AlwaysFails;

    impl Serialize for AlwaysFails {
        fn serialize<S: serde::Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
            Err(S::Error::custom("serialization failed"))
        }
    }

    #[test]
    fn input_to_map_rejects_non_object_values() {
        let error = input_to_map("primitive.ncl", &1_u8).unwrap_err();
        assert!(matches!(error, TemplateError::Json { .. }));
    }

    #[test]
    fn input_to_map_reports_serialization_errors() {
        let error = input_to_map("failure.ncl", &AlwaysFails).unwrap_err();
        assert!(matches!(error, TemplateError::Json { .. }));
    }

    #[test]
    fn malformed_nickel_is_an_evaluation_error() {
        let error = render_source("bad.ncl", "{", &[], &Map::new()).unwrap_err();
        assert!(matches!(error, TemplateError::Evaluation { .. }));
    }

    #[test]
    fn scalar_output_is_rejected_by_deserialization() {
        let source = r#"
{
  url_parameters = 1,
  query_parameters = {},
  request = {},
}
"#;
        let error = render_source("scalar.ncl", source, &[], &Map::new()).unwrap_err();
        assert!(matches!(error, TemplateError::Json { .. }), "{error:?}");
    }
}
