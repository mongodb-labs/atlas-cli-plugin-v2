use atlas_cli_v2_models::non_empty_string::NonEmptyString;

use super::{Parameter, PropertyPath, ValueCount};

/// A flag that sets one property of a request body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyFlag {
    /// The names of the objects the property is in, outermost first.
    pub parent: Vec<NonEmptyString>,
    /// The property itself.
    pub parameter: Parameter,
    pub value_count: ValueCount,
}

impl BodyFlag {
    pub fn path(&self) -> PropertyPath {
        PropertyPath::new(self.parent.clone(), self.parameter.name.clone())
    }
}
