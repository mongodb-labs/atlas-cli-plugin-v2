use serde::{Deserialize, Serialize};

use super::EnumValues;

/// The JSON type of the value of a flag or parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValueKind {
    String,
    /// A string that must be one of these values.
    Enum(EnumValues),
    Integer,
    Double,
    Boolean,
}
