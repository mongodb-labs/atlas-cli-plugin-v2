//! Building blocks to convert hierarchy nodes into IR nodes.

use std::collections::BTreeMap;

use atlas_cli_v2_models::non_empty_string::{NonEmptyString, NonEmptyStringError};
use atlas_cli_v2_models::spec::Spec;

use crate::command_name::{CommandName, CommandNameError};

/// An IR node that is built from a hierarchy node and the spec.
pub(crate) trait TryFromHierarchy: Sized {
    type Node;
    type Error: std::error::Error + 'static;

    fn try_from_hierarchy(spec: &Spec, node: &Self::Node) -> Result<Self, Self::Error>;
}

/// Converts the named hierarchy nodes into commands.
pub(crate) fn commands<'a, T: TryFromHierarchy>(
    spec: &Spec,
    nodes: impl IntoIterator<Item = (impl AsRef<str>, &'a T::Node)>,
) -> Result<BTreeMap<CommandName, T>, CommandsError<T::Error>>
where
    T::Node: 'a,
{
    let mut commands = BTreeMap::new();
    for (name, node) in nodes {
        let name = name.as_ref();
        let command = CommandName::from_hierarchy_name(name).map_err(|source| {
            CommandsError::InvalidName {
                name: name.to_owned(),
                source,
            }
        })?;
        let value =
            T::try_from_hierarchy(spec, node).map_err(|source| CommandsError::InvalidNode {
                name: name.to_owned(),
                source: Box::new(source),
            })?;
        if commands.insert(command.clone(), value).is_some() {
            return Err(CommandsError::Duplicate(command));
        }
    }
    Ok(commands)
}

pub(crate) fn description(text: Option<&str>) -> Result<NonEmptyString, DescriptionError> {
    let text = text.ok_or(DescriptionError::Missing)?;
    Ok(NonEmptyString::try_new(text)?)
}

/// Why a description in the hierarchy cannot be used.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum DescriptionError {
    /// The description is the command's `--help` text, so every command needs one.
    #[error("the description is missing")]
    Missing,
    #[error("the description is empty")]
    Empty(#[from] NonEmptyStringError),
}

/// Why hierarchy nodes could not be converted into commands.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CommandsError<E: std::error::Error + 'static> {
    #[error("`{name}` cannot be turned into a command name")]
    InvalidName {
        name: String,
        #[source]
        source: CommandNameError,
    },
    /// Different names can be spelled the same as commands, `getIt` and
    /// `get it` for example. One would silently replace the other.
    #[error("more than one name becomes the command `{0}`")]
    Duplicate(CommandName),
    #[error("`{name}` is invalid")]
    InvalidNode {
        name: String,
        /// Boxed, because the errors of nested nodes add up to a large type.
        #[source]
        source: Box<E>,
    },
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::ir::Operation;
    use crate::test_support::{slot, spec};

    #[test]
    fn rejects_two_names_that_become_one_command() {
        let node = slot("getGroupCluster");

        let result = commands::<Operation>(&spec(), [("getIt", &node), ("get it", &node)]);

        assert_eq!(
            result,
            Err(CommandsError::Duplicate("get-it".parse().unwrap()))
        );
    }

    #[test]
    fn reports_the_name_that_is_not_a_command_name() {
        let node = slot("getGroupCluster");

        let result = commands::<Operation>(&spec(), [("help", &node)]);

        assert!(matches!(
            result,
            Err(CommandsError::InvalidName { name, .. }) if name == "help"
        ));
    }

    #[test]
    fn reports_the_name_of_an_invalid_node() {
        let node = slot("getGroupMissing");

        let result = commands::<Operation>(&spec(), [("Get It", &node)]);

        assert!(matches!(
            result,
            Err(CommandsError::InvalidNode { name, .. }) if name == "Get It"
        ));
    }

    #[rstest]
    #[case::missing(None)]
    #[case::empty(Some(""))]
    fn rejects_an_unusable_description(#[case] text: Option<&str>) {
        assert!(description(text).is_err());
    }
}
