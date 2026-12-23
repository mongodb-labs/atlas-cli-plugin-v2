use super::EnumValues;

/// The JSON type of a flag's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlagKind {
    String,
    /// A string that must be one of these values.
    Enum(EnumValues),
    Integer,
    Double,
    Boolean,
}
