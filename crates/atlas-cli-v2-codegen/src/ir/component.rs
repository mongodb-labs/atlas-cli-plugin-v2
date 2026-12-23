use std::collections::BTreeMap;

use atlas_cli_v2_models::non_empty_string::NonEmptyString;

use super::{CommandName, Operation};

/// A part of an entity with commands of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Component {
    pub description: NonEmptyString,
    pub actions: BTreeMap<CommandName, Operation>,
}
