use serde::{Deserialize, Serialize};
use serde_json::Number;

use crate::non_empty_string::NonEmptyString;

use super::EnumValues;

/// The type of the value of a flag or parameter, with what the API says about
/// that type: the value it uses when none is given, and the bounds of a number.
///
/// A `default` only says what the server does when the value is absent. The CLI
/// does not send it when the flag is not set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValueKind {
    String {
        default: Option<String>,
    },
    /// A string that must be one of these values.
    Enum {
        values: EnumValues,
        /// One of the values.
        default: Option<NonEmptyString>,
    },
    Integer {
        default: Option<i64>,
        minimum: Option<i64>,
        maximum: Option<i64>,
    },
    Double {
        default: Option<Number>,
        minimum: Option<Number>,
        maximum: Option<Number>,
    },
    Boolean {
        default: Option<bool>,
    },
}

/// The kinds of which the API says nothing but the type.
impl ValueKind {
    pub const STRING: Self = Self::String { default: None };
    pub const INTEGER: Self = Self::Integer {
        default: None,
        minimum: None,
        maximum: None,
    };
    pub const DOUBLE: Self = Self::Double {
        default: None,
        minimum: None,
        maximum: None,
    };
    pub const BOOLEAN: Self = Self::Boolean { default: None };
}
