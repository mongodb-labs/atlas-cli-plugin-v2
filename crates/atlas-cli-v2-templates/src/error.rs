use std::fmt;

use nickel_lang_core::{
    deserialize::RustDeserializationError,
    error::{
        Error as NickelCoreError,
        report::{ColorOpt, report_as_str},
    },
    files::Files,
    program::BuilderError,
};

/// A Nickel error returned while parsing or rendering a template, formatted as
/// a diagnostic pointing into the template source.
#[derive(Debug)]
pub struct NickelProgramError {
    error: NickelCoreError,
    files: Files,
}

impl NickelProgramError {
    pub(crate) fn new(error: NickelCoreError, files: Files) -> Self {
        Self { error, files }
    }
}

impl fmt::Display for NickelProgramError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut files = self.files.clone();
        let message = report_as_str(&mut files, self.error.clone(), ColorOpt::Never);
        f.write_str(message.trim())
    }
}

impl std::error::Error for NickelProgramError {}

/// An error produced while parsing and validating a template.
#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    /// The Nickel program could not be built.
    #[error("could not build the Nickel program")]
    Build(#[source] BuilderError),
    /// Nickel rejected or could not evaluate the template.
    #[error("invalid Nickel template `{operation_id}`")]
    Nickel {
        /// Operation ID used in diagnostics, or `<unknown>` before it is known.
        operation_id: String,
        /// The original Nickel error.
        #[source]
        source: NickelProgramError,
    },
    /// The template does not satisfy the required contract.
    #[error("invalid template `{operation_id}`: {source}")]
    Validation {
        /// Operation ID used in diagnostics, or `<unknown>` before it is known.
        operation_id: String,
        /// The contract validation failure.
        #[source]
        source: ParseValidationError,
    },
    /// A default value could not be converted to JSON.
    #[error("failed to serialize a default for template `{operation_id}`")]
    Json {
        /// Operation ID used in diagnostics.
        operation_id: String,
        /// The original JSON serialization error.
        #[source]
        source: serde_json::Error,
    },
}

impl ParseError {
    pub(crate) fn validation(
        operation_id: impl Into<String>,
        source: impl Into<ParseValidationError>,
    ) -> Self {
        Self::Validation {
            operation_id: operation_id.into(),
            source: source.into(),
        }
    }
}

/// A template contract violation found after the Nickel source has parsed.
#[derive(Debug, thiserror::Error)]
pub enum ParseValidationError {
    /// A required template metadata or output field is missing.
    #[error("missing required `{0}` field")]
    MissingField(&'static str),
    /// A metadata field must not be exported.
    #[error("`{0}` must be marked `not_exported`")]
    NotExported(&'static str),
    /// An output field must be exported.
    #[error("`{0}` must be exported")]
    MustBeExported(&'static str),
    /// A required field must evaluate to a record.
    #[error("`{0}` must be a record")]
    MustBeRecord(&'static str),
    /// A required field must evaluate to a string.
    #[error("`{0}` must be a string")]
    MustBeString(&'static str),
    /// The operation ID is not a valid ASCII operation identifier.
    #[error("operation_id must be an ASCII alphanumeric operation identifier")]
    InvalidOperationId,
    /// The same input field was declared more than once.
    #[error("duplicate input field `{0}`")]
    DuplicateInputField(String),
    /// An input field does not satisfy its metadata contract.
    #[error("invalid input field: {0}")]
    InputField(#[from] InputFieldValidationError),
}

/// A violation of the metadata contract for one input field.
#[derive(Debug, thiserror::Error)]
pub enum InputFieldValidationError {
    /// Input field names must be non-empty and trimmed.
    #[error("input field names must be non-empty and trimmed")]
    InvalidName,
    /// The field needs documentation for CLI help output.
    #[error("input field `{0}` needs a doc string")]
    MissingDoc(String),
    /// The field needs a type annotation.
    #[error("input field `{0}` needs a type annotation")]
    MissingTypeAnnotation(String),
    /// The annotation is not supported for input fields.
    #[error("unsupported input type annotation `{0}`")]
    UnsupportedType(String),
    /// Only string arrays are supported because CLI values are strings.
    #[error("only `Array String` is supported")]
    UnsupportedArrayType,
    /// The default annotation has no field value.
    #[error("input field `{0}` has a default annotation but no value")]
    MissingDefaultValue(String),
    /// The default value does not match the annotated input type.
    #[error("input field `{0}` default does not match its type")]
    DefaultTypeMismatch(String),
}

/// An error produced while converting one named input value.
#[derive(Debug, thiserror::Error)]
pub enum InputValueError {
    /// A scalar input was supplied zero or multiple times.
    #[error("expected exactly one value")]
    ExpectedSingleValue,
    /// The value is not a valid number.
    #[error("not a number")]
    Number(#[source] std::num::ParseFloatError),
    /// The value parses as a number but is NaN or infinity, which JSON cannot
    /// carry; they would silently become `null` in the rendered request.
    #[error("not a finite number")]
    NotFinite,
    /// The value is not a valid integer.
    #[error("not an integer")]
    Integer(#[source] std::num::ParseIntError),
    /// The value is not a valid boolean.
    #[error("not a boolean")]
    Boolean(#[source] std::str::ParseBoolError),
    /// The value is not one of the allowed enum variants.
    #[error("must be one of {allowed:?}")]
    Enum { allowed: Vec<String> },
}

/// An error produced while parsing and validating named template inputs.
#[derive(Debug, thiserror::Error)]
pub enum InputError {
    /// A raw input is not in `key=value` form or has an empty key.
    #[error("invalid input `{input}` for `{operation_id}`: expected key=value")]
    InvalidPair {
        /// Operation ID used in diagnostics.
        operation_id: String,
        /// Invalid raw input.
        input: String,
    },
    /// An input name is not declared by the template.
    #[error("unknown input `{field}` for `{operation_id}`")]
    UnknownInput {
        /// Operation ID used in diagnostics.
        operation_id: String,
        /// Unknown input field name.
        field: String,
    },
    /// A required input was not supplied and has no default.
    #[error("missing required input `{field}` for `{operation_id}`")]
    MissingInput {
        /// Operation ID used in diagnostics.
        operation_id: String,
        /// Missing input field name.
        field: String,
    },
    /// A named input could not be converted to its declared type.
    #[error("invalid input `{field}` for `{operation_id}`")]
    InvalidInput {
        /// Operation ID used in diagnostics.
        operation_id: String,
        /// Input field name.
        field: String,
        /// The original input conversion error.
        #[source]
        source: InputValueError,
    },
}

/// An error produced while rendering a parsed template with typed inputs.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// The Nickel program could not be built.
    #[error("could not build the Nickel program")]
    Build(#[source] BuilderError),
    /// Nickel rejected or could not evaluate the rendered template.
    #[error("failed to evaluate Nickel template `{operation_id}`")]
    Nickel {
        /// Operation ID used in diagnostics.
        operation_id: String,
        /// The original Nickel error.
        #[source]
        source: NickelProgramError,
    },
    /// Input or output data could not be converted to or from JSON.
    #[error("failed to convert template data for `{operation_id}`")]
    Json {
        /// Operation ID used in diagnostics.
        operation_id: String,
        /// The original JSON conversion error.
        #[source]
        source: serde_json::Error,
    },
    /// The Nickel result could not be converted to JSON.
    #[error("failed to deserialize output for `{operation_id}`")]
    Deserialization {
        /// Operation ID used in diagnostics.
        operation_id: String,
        /// The original Nickel deserialization error.
        #[source]
        source: RustDeserializationError,
    },
    /// A required output field is not an object.
    #[error("template `{operation_id}` output `{field}` must be an object")]
    InvalidOutput {
        /// Operation ID used in diagnostics.
        operation_id: String,
        /// Output field name.
        field: &'static str,
    },
    /// The command input is not a JSON object, so it cannot carry the
    /// canonical sections.
    #[error("command input for `{operation_id}` must be a JSON object")]
    InvalidCommandInput {
        /// Operation ID used in diagnostics.
        operation_id: String,
    },
}
