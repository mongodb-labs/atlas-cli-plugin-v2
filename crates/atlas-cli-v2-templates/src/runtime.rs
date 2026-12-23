use nickel_lang_core::{
    cache::InputFormat,
    eval::cache::CacheImpl,
    program::{Program, ProgramBuilder},
};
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

/// Placeholder command input for programs that evaluate a template outside of
/// rendering: the canonical sections, all empty, so template code can access
/// them without guards.
pub(crate) const COMMAND_INPUT_PLACEHOLDER: &str =
    r#"{"url_parameters":{},"query_parameters":{},"request":{}}"#;

/// The canonical command input sections.
const SECTIONS: [&str; 3] = ["url_parameters", "query_parameters", "request"];

/// Builds a Nickel program for a template source with the command input
/// registered as the empty canonical sections, so the source's import of
/// `nickelfs://command_input.json` resolves outside of rendering. Both
/// `Template::parse` and the input-default probe evaluate through this.
pub(crate) fn template_program(
    source: &str,
    source_name: &str,
) -> Result<Program<CacheImpl>, nickel_lang_core::program::BuilderError> {
    ProgramBuilder::new()
        .add_source_string(source, source_name)
        .add_virtual_file(
            COMMAND_INPUT_PLACEHOLDER.to_owned(),
            COMMAND_INPUT_FILE,
            InputFormat::Json,
        )
        .build::<CacheImpl>()
}

/// Normalizes the command input to the contract templates rely on: the three
/// canonical sections always present, so `command_input.request` and friends
/// are accessible without guards.
///
/// This stands in for the CLI, which will build the command input by merging
/// the file content with the flags (flags winning) and will guarantee the same
/// shape. `None` means nothing was collected and becomes the empty sections.
/// A supplied object gains its missing sections; JSON null is data, not the
/// absence of it, and is passed through verbatim for the template to handle.
/// Any other value violates the section contract and is rejected here.
fn normalize_command_input(
    operation_id: &str,
    command_input: Option<&Value>,
) -> Result<Value, RenderError> {
    let Some(command_input) = command_input else {
        return Ok(serde_json::json!({
            "url_parameters": {},
            "query_parameters": {},
            "request": {},
        }));
    };
    if !command_input.is_object() && !command_input.is_null() {
        return Err(RenderError::InvalidCommandInput {
            operation_id: operation_id.to_owned(),
        });
    }
    let mut normalized = command_input.clone();
    if let Some(sections) = normalized.as_object_mut() {
        for section in SECTIONS {
            sections
                .entry(section.to_owned())
                .or_insert_with(|| Value::Object(Map::new()));
        }
    }
    Ok(normalized)
}

/// Renders a validated Nickel template source with JSON input values and the JSON
/// collected from the command's flags and file.
///
/// The template, input values, enum field names, and command input are registered
/// as separate in-memory virtual files. The wrapper program is fixed Nickel
/// source, so no user data is interpolated into executable code.
///
/// `None` means the command collected nothing and is registered as the empty
/// canonical sections, so templates can merge `command_input` without guards.
/// A supplied value keeps its content verbatim, gaining only its missing
/// sections.
pub(crate) fn render_source(
    operation_id: &str,
    source: &str,
    enum_fields: &[&str],
    input: &Map<String, Value>,
    command_input: Option<&Value>,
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
    let command_input = normalize_command_input(operation_id, command_input)?;
    let command_input_json =
        serde_json::to_string(&command_input).map_err(|error| RenderError::Json {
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
    // Serialize rather than deserialize: Nickel's serializer emits integral
    // numbers as JSON integers, while its deserializer forwards every number
    // as f64, which rendered integers as floats (3.0 instead of 3).
    let value = serde_json::to_value(&value).map_err(|error| RenderError::Json {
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
        let error = render_source("badOperation", "{", &[], &Map::new(), None).unwrap_err();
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
        let error = render_source("scalarOperation", source, &[], &Map::new(), None).unwrap_err();
        assert!(
            matches!(error, RenderError::InvalidOutput { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn non_object_command_input_is_rejected_at_the_boundary() {
        let source = r#"
{
  url_parameters = {},
  query_parameters = {},
  request = {},
}
"#;
        let error = render_source(
            "boundaryOperation",
            source,
            &[],
            &Map::new(),
            Some(&serde_json::json!([1, 2])),
        )
        .unwrap_err();
        assert!(
            matches!(error, RenderError::InvalidCommandInput { .. }),
            "{error:?}"
        );
    }
}
