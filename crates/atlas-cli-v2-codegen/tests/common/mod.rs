//! Builds body flags, for the integration tests and for the unit tests of
//! `src/ir/body.rs`.

use atlas_cli_v2_codegen::ir::{BodyFlag, EnumValues, Parameter, ValueCount, ValueKind};
use atlas_cli_v2_models::non_empty_string::NonEmptyString;

/// An optional flag without a description, for a single value.
pub fn one(path: &str, kind: ValueKind) -> BodyFlag {
    let mut parent: Vec<_> = path.split('.').map(non_empty).collect();
    let name = parent.pop().unwrap();
    BodyFlag {
        parent,
        parameter: Parameter {
            name,
            description: None,
            required: false,
            kind,
        },
        value_count: ValueCount::One,
    }
}

pub fn required(mut flag: BodyFlag) -> BodyFlag {
    flag.parameter.required = true;
    flag
}

pub fn enum_of(values: &[&str]) -> ValueKind {
    let values = values.iter().copied().map(non_empty).collect();
    ValueKind::Enum {
        values: EnumValues::try_new(values).unwrap(),
        default: None,
    }
}

pub fn non_empty(text: &str) -> NonEmptyString {
    NonEmptyString::try_new(text).unwrap()
}
