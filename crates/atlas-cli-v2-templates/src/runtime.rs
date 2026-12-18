use nickel_lang_core::{cache::InputFormat, eval::cache::CacheImpl, program::ProgramBuilder};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::{NickelProgramError, RenderError};

const RENDER_PROGRAM: &str = include_str!("render.ncl");

/// Virtual file templates import to receive the JSON collected from the
/// command's flags and file. Programs that evaluate a template outside of
/// rendering register an empty record under this name; render registers the
/// real JSON.
pub(crate) const COMMAND_INPUT_FILE: &str = "command_input.json";

/// Import URL templates use to opt into the command input.
pub(crate) const COMMAND_INPUT_URL: &str = "nickelfs://command_input.json";

/// Renders a validated Nickel template source with JSON input values and the JSON
/// collected from the command's flags and file.
///
/// The template, input values, enum field names, and command input are registered
/// as separate in-memory virtual files. The wrapper program is fixed Nickel
/// source, so no user data is interpolated into executable code.
///
/// `Value::Null` is registered as an empty record so templates can merge
/// `command_input` without null guards.
pub(crate) fn render_source(
    operation_id: &str,
    source: &str,
    enum_fields: &[&str],
    input: &Map<String, Value>,
    command_input: &Value,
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
    let command_input = if command_input.is_null() {
        &Value::Object(Map::new())
    } else {
        command_input
    };
    let command_input_json =
        serde_json::to_string(command_input).map_err(|error| RenderError::Json {
            operation_id: operation_id.to_owned(),
            source: error,
        })?;
    let mut program = ProgramBuilder::new()
        .add_source_string(RENDER_PROGRAM, operation_id)
        .add_virtual_file(source, "template.ncl", InputFormat::Nickel)
        .add_virtual_file(input_json, "input.json", InputFormat::Json)
        .add_virtual_file(enum_fields_json, "enum_fields.json", InputFormat::Json)
        .add_virtual_file(command_input_json, COMMAND_INPUT_FILE, InputFormat::Json)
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
        let error = render_source("badOperation", "{", &[], &Map::new(), &Value::Null).unwrap_err();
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
        let error =
            render_source("scalarOperation", source, &[], &Map::new(), &Value::Null).unwrap_err();
        assert!(
            matches!(error, RenderError::InvalidOutput { .. }),
            "{error:?}"
        );
    }
}
