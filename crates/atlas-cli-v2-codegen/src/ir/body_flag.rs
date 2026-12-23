use atlas_cli_v2_models::non_empty_string::NonEmptyString;

use super::{FlagKind, PropertyPath, ValueCount};

/// A flag that sets one property of a request body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyFlag {
    pub path: PropertyPath,
    pub description: Option<NonEmptyString>,
    pub required: bool,
    pub kind: FlagKind,
    pub value_count: ValueCount,
}
