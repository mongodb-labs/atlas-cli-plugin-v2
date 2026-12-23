use schemars::Schema;

use super::BodyFlag;

/// The request body of one API version.
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    /// Validates `--file` input and flag-built bodies.
    pub schema: Schema,
    /// The properties that can be set with a flag. The others can only be set
    /// with `--file`.
    pub flags: Vec<BodyFlag>,
}
