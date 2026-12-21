use nickel_lang_core::{
    cache::InputFormat,
    eval::cache::CacheImpl,
    program::ProgramBuilder,
    term::{
        MergePriority,
        record::{Field, RecordData},
    },
    typ::{EnumRows, EnumRowsF, Type, TypeF},
};
use serde_json::Value;

use crate::{InputFieldValidationError, InputValueError, NickelProgramError, ParseError};

/// The type accepted for a template input field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputType {
    String,
    Number,
    Integer,
    Boolean,
    StringArray,
    Enum(Vec<String>),
}

impl InputType {
    fn matches_json(&self, value: &Value) -> bool {
        match self {
            Self::String => value.is_string(),
            Self::Number => value.is_number(),
            Self::Integer => value.as_i64().is_some(),
            Self::Boolean => value.is_boolean(),
            Self::StringArray => value
                .as_array()
                .is_some_and(|items| items.iter().all(Value::is_string)),
            Self::Enum(values) => value
                .as_str()
                .is_some_and(|item| values.iter().any(|allowed| allowed.as_str() == item)),
        }
    }
}

/// Metadata for one declared template input field.
#[derive(Debug, Clone, PartialEq)]
pub struct InputField {
    pub name: String,
    pub description: String,
    pub value_type: InputType,
    /// Whether render requires a value; optional fields and fields with defaults are not required.
    pub required: bool,
    pub default: Option<Value>,
}

/// Typed input values produced by [`Template::parse_inputs`](crate::Template::parse_inputs).
///
/// The values are stored in a `serde_json::Map` because they are already typed JSON
/// values: strings, numbers, booleans, or arrays. The renderer serializes this map
/// directly to JSON, so a string-only map would lose type information and a
/// `HashMap<String, Value>` would duplicate `serde_json::Map`.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateInput {
    pub(crate) values: serde_json::Map<String, Value>,
}

/// Validates an input field's declaration: its name, doc, and type annotation.
/// These are pure metadata checks, so they run before any default evaluation
/// and their diagnostics win over Nickel evaluation errors. Returns the doc
/// string and the input type.
pub(crate) fn validate_input_declaration(
    source_name: &str,
    name: &str,
    field: &Field,
) -> Result<(String, InputType), ParseError> {
    if name != name.trim() || name.is_empty() {
        return Err(ParseError::validation(
            source_name,
            InputFieldValidationError::InvalidName,
        ));
    }
    if !is_valid_identifier(name) {
        return Err(ParseError::validation(
            source_name,
            InputFieldValidationError::InvalidIdentifier(name.to_owned()),
        ));
    }
    let description = field
        .metadata
        .doc()
        .filter(|doc| !doc.trim().is_empty())
        .ok_or_else(|| {
            ParseError::validation(
                source_name,
                InputFieldValidationError::MissingDoc(name.to_owned()),
            )
        })?
        .to_owned();
    let annotation = field.metadata.iter_annots().next().ok_or_else(|| {
        ParseError::validation(
            source_name,
            InputFieldValidationError::MissingTypeAnnotation(name.to_owned()),
        )
    })?;
    let value_type = input_type(source_name, &annotation.typ)?;
    Ok((description, value_type))
}

pub(crate) fn parse_input_field(
    source_name: &str,
    name: &str,
    field: &Field,
    defaults: &serde_json::Map<String, Value>,
) -> Result<InputField, ParseError> {
    let (description, value_type) = validate_input_declaration(source_name, name, field)?;
    let default = if matches!(field.metadata.priority(), MergePriority::Bottom) {
        if field.value.is_none() {
            return Err(ParseError::validation(
                source_name,
                InputFieldValidationError::MissingDefaultValue(name.to_owned()),
            ));
        }
        // `default_values` evaluated exactly the defaulted fields that reach
        // this point, so the entry is present.
        defaults.get(name).cloned()
    } else {
        None
    };
    if let Some(default) = &default
        && !value_type.matches_json(default)
    {
        return Err(ParseError::validation(
            source_name,
            InputFieldValidationError::DefaultTypeMismatch(name.to_owned()),
        ));
    }

    let optional = field.metadata.opt();
    Ok(InputField {
        name: name.to_owned(),
        description,
        value_type,
        required: !optional && default.is_none(),
        default,
    })
}

pub(crate) fn parse_input_value(
    field: &InputField,
    raw_values: &[&str],
) -> Result<Value, InputValueError> {
    match &field.value_type {
        InputType::String => single_value(raw_values).map(|raw| Value::String(raw.to_owned())),
        InputType::Number => single_value(raw_values).and_then(|raw| {
            let number = raw.parse::<f64>().map_err(InputValueError::Number)?;
            if number.is_finite() {
                Ok(Value::from(number))
            } else {
                Err(InputValueError::NotFinite)
            }
        }),
        InputType::Integer => single_value(raw_values).and_then(|raw| {
            raw.parse::<i64>()
                .map(Value::from)
                .map_err(InputValueError::Integer)
        }),
        InputType::Boolean => single_value(raw_values).and_then(|raw| {
            raw.parse::<bool>()
                .map(Value::Bool)
                .map_err(InputValueError::Boolean)
        }),
        InputType::StringArray => Ok(Value::Array(
            raw_values
                .iter()
                .map(|value| Value::String((*value).to_owned()))
                .collect(),
        )),
        InputType::Enum(allowed) => single_value(raw_values).and_then(|raw| {
            if allowed.iter().any(|allowed| allowed == raw) {
                Ok(Value::String(raw.to_owned()))
            } else {
                Err(InputValueError::Enum {
                    allowed: allowed.clone(),
                })
            }
        }),
    }
}

fn single_value<'a>(raw_values: &[&'a str]) -> Result<&'a str, InputValueError> {
    match raw_values {
        [raw] => Ok(*raw),
        _ => Err(InputValueError::ExpectedSingleValue),
    }
}

fn input_type(source_name: &str, typ: &Type) -> Result<InputType, ParseError> {
    match &typ.typ {
        TypeF::String => Ok(InputType::String),
        TypeF::Number => Ok(InputType::Number),
        TypeF::Bool => Ok(InputType::Boolean),
        TypeF::Array(inner) => match &inner.typ {
            TypeF::String => Ok(InputType::StringArray),
            TypeF::Dyn
            | TypeF::Number
            | TypeF::Bool
            | TypeF::Symbol
            | TypeF::ForeignId
            | TypeF::Contract(_)
            | TypeF::Arrow(..)
            | TypeF::Var(_)
            | TypeF::Forall { .. }
            | TypeF::Enum(_)
            | TypeF::Record(_)
            | TypeF::Dict { .. }
            | TypeF::Array(_)
            | TypeF::Wildcard(_) => Err(ParseError::validation(
                source_name,
                InputFieldValidationError::UnsupportedArrayType,
            )),
        },
        TypeF::Contract(_) if is_integer_contract(typ) => Ok(InputType::Integer),
        TypeF::Enum(rows) => Ok(InputType::Enum(enum_values(rows))),
        TypeF::Dyn
        | TypeF::Symbol
        | TypeF::ForeignId
        | TypeF::Contract(_)
        | TypeF::Arrow(..)
        | TypeF::Var(_)
        | TypeF::Forall { .. }
        | TypeF::Record(_)
        | TypeF::Dict { .. }
        | TypeF::Wildcard(_) => Err(ParseError::validation(
            source_name,
            InputFieldValidationError::UnsupportedType(typ.to_string()),
        )),
    }
}

fn is_integer_contract(typ: &Type) -> bool {
    let rendered = typ.to_string();
    rendered == "Integer" || rendered.ends_with(".Integer")
}

fn enum_values(rows: &EnumRows) -> Vec<String> {
    let mut values = Vec::new();
    let mut current = rows;
    loop {
        match &current.0 {
            EnumRowsF::Empty | EnumRowsF::TailVar(_) => break,
            EnumRowsF::Extend { row, tail } => {
                values.push(row.id.label().to_owned());
                current = tail;
            }
        }
    }
    values
}

/// Names of the input fields whose defaults need evaluation. Names that fail
/// identifier validation are skipped: [`parse_input_field`] rejects them with
/// a precise diagnostic before their defaults matter.
pub(crate) fn defaulted_field_names(record: &RecordData) -> Vec<&str> {
    record
        .fields
        .iter()
        .filter(|(name, field)| {
            matches!(field.metadata.priority(), MergePriority::Bottom)
                && field.value.is_some()
                && is_valid_identifier(name.label())
        })
        .map(|(name, _)| name.label())
        .collect()
}

/// Evaluates the defaults of the given input fields in one Nickel program,
/// instead of a full program build per field.
///
/// Defaults are evaluated once, here, with the command input registered as an
/// empty record: they must not depend on the command's flags or file content,
/// which is only known at render time. The names are validated identifiers, so
/// they interpolate safely into the probe.
pub(crate) fn default_values(
    source_name: &str,
    source: &str,
    names: &[&str],
) -> Result<serde_json::Map<String, Value>, ParseError> {
    if names.is_empty() {
        return Ok(serde_json::Map::new());
    }
    // Full paths instead of a shared `let` binding: a binding could share its
    // name with an input field, and record literals are recursive in Nickel.
    let fields = names
        .iter()
        .map(|name| format!("{name} = (({source}).input).{name}"))
        .collect::<Vec<_>>()
        .join(", ");
    let probe = format!("{{ {fields} }}");
    let mut program = ProgramBuilder::new()
        .add_source_string(probe, source_name)
        // The probe re-evaluates the template source, whose imports of the
        // command input virtual file must resolve; an empty record stands in.
        .add_virtual_file(
            "{}".to_owned(),
            crate::runtime::COMMAND_INPUT_FILE,
            InputFormat::Json,
        )
        .build::<CacheImpl>()
        .map_err(ParseError::Build)?;
    let value = match program.eval_full_for_export() {
        Ok(value) => value,
        Err(error) => {
            return Err(ParseError::Nickel {
                operation_id: source_name.to_owned(),
                source: NickelProgramError::new(error, program.files()),
            });
        }
    };
    let value = serde_json::to_value(value).map_err(|error| ParseError::Json {
        operation_id: source_name.to_owned(),
        source: error,
    })?;
    serde_json::from_value(value).map_err(|error| ParseError::Json {
        operation_id: source_name.to_owned(),
        source: error,
    })
}

fn is_valid_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first == '_' || first.is_ascii_alphabetic()) {
        return false;
    }
    if !chars.all(|character| character == '_' || character.is_ascii_alphanumeric()) {
        return false;
    }
    !matches!(
        value,
        "as" | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "async"
            | "await"
            | "dyn"
            | "abstract"
            | "become"
            | "box"
            | "do"
            | "final"
            | "macro"
            | "override"
            | "priv"
            | "typeof"
            | "unsized"
            | "virtual"
            | "yield"
            | "try"
            | "gen"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(value_type: InputType) -> InputField {
        InputField {
            name: "value".to_owned(),
            description: String::new(),
            value_type,
            required: true,
            default: None,
        }
    }

    #[test]
    fn matches_all_input_types_against_json_values() {
        assert!(InputType::String.matches_json(&serde_json::json!("value")));
        assert!(InputType::Number.matches_json(&serde_json::json!(1.5)));
        assert!(InputType::Integer.matches_json(&serde_json::json!(1)));
        assert!(InputType::Boolean.matches_json(&serde_json::json!(true)));
        assert!(InputType::StringArray.matches_json(&serde_json::json!(["a"])));
        assert!(InputType::Enum(vec!["A".into()]).matches_json(&serde_json::json!("A")));
        assert!(!InputType::String.matches_json(&serde_json::json!(1)));
        assert!(!InputType::Integer.matches_json(&serde_json::json!(1.5)));
        assert!(!InputType::StringArray.matches_json(&serde_json::json!([1])));
        assert!(!InputType::Enum(vec!["A".into()]).matches_json(&serde_json::json!("B")));
    }

    #[test]
    fn validates_identifier_edges() {
        assert!(is_valid_identifier("value"));
        assert!(is_valid_identifier("_value"));
        assert!(!is_valid_identifier(""));
        assert!(!is_valid_identifier("1value"));
        assert!(!is_valid_identifier("value-name"));
        assert!(!is_valid_identifier("type"));
    }

    #[test]
    fn string_array_values_preserve_order_and_empty_items() {
        let output = parse_input_value(&field(InputType::StringArray), &["a", "", "b"]).unwrap();
        assert_eq!(output, serde_json::json!(["a", "", "b"]));
    }
}
