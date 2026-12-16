use nickel_lang_core::{cache::InputFormat, eval::cache::CacheImpl, program::ProgramBuilder};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::{NickelProgramError, RenderError};

const RENDER_PROGRAM: &str = include_str!("render.ncl");

/// Renders a validated Nickel template source with JSON input values.
///
/// The template, input values, and enum field names are registered as separate
/// in-memory virtual files. The wrapper program is fixed Nickel source, so no user
/// data is interpolated into executable code.
pub(crate) fn render_source(
    operation_id: &str,
    source: &str,
    enum_fields: &[&str],
    input: &Map<String, Value>,
) -> Result<Value, RenderError> {
    let input_json = serde_json::to_string(input).map_err(|error| RenderError::Json {
        operation_id: operation_id.to_owned(),
        source: error,
    })?;
    let enum_fields_json =
        serde_json::to_string(enum_fields).map_err(|error| RenderError::Json {
            operation_id: operation_id.to_owned(),
            source: error,
        })?;
    let mut program = ProgramBuilder::new()
        .add_source_string(RENDER_PROGRAM, operation_id)
        .add_virtual_file(source, "template.ncl", InputFormat::Nickel)
        .add_virtual_file(input_json, "input.json", InputFormat::Json)
        .add_virtual_file(enum_fields_json, "enum_fields.json", InputFormat::Json)
        .build::<CacheImpl>()
        .map_err(RenderError::Build)?;
    let value = match program.eval_full_for_export() {
        Ok(value) => value,
        Err(error) => {
            return Err(RenderError::Nickel {
                operation_id: operation_id.to_owned(),
                source: NickelProgramError::new(error, program.files()),
            });
        }
    };
    let value = Value::deserialize(value).map_err(|error| RenderError::Deserialization {
        operation_id: operation_id.to_owned(),
        source: error,
    })?;
    for field in ["url_parameters", "query_parameters", "request"] {
        if !value.get(field).is_some_and(Value::is_object) {
            return Err(RenderError::InvalidOutput {
                operation_id: operation_id.to_owned(),
                field,
            });
        }
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_nickel_is_an_evaluation_error() {
        let error = render_source("badOperation", "{", &[], &Map::new()).unwrap_err();
        assert!(matches!(error, RenderError::Nickel { .. }));
    }

    #[test]
    fn scalar_output_is_rejected_by_output_validation() {
        let source = r#"
{
  url_parameters = 1,
  query_parameters = {},
  request = {},
}
"#;
        let error = render_source("scalarOperation", source, &[], &Map::new()).unwrap_err();
        assert!(
            matches!(error, RenderError::InvalidOutput { .. }),
            "{error:?}"
        );
    }
}
