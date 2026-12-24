use atlas_cli_v2_models::non_empty_string::NonEmptyString;

/// Where a property sits in a request body: `person`, then `firstName`.
/// Never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyPath(Vec<NonEmptyString>);

impl PropertyPath {
    /// The path of the property `name` of the object at `parent`, which is
    /// empty for a property of the body itself.
    pub fn new(mut parent: Vec<NonEmptyString>, name: NonEmptyString) -> Self {
        parent.push(name);
        Self(parent)
    }

    /// The names of the path, outermost first.
    pub fn names(&self) -> &[NonEmptyString] {
        &self.0
    }
}
