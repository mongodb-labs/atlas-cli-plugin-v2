use std::collections::BTreeMap;

use atlas_cli_v2_models::hierarchy;
use atlas_cli_v2_models::non_empty_string::NonEmptyString;
use atlas_cli_v2_models::spec::Spec;

use super::{CommandName, Operation, OperationError};
use crate::from_hierarchy::{
    CommandsError, DescriptionError, TryFromHierarchy, commands, description,
};

/// A part of an entity with commands of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Component {
    description: NonEmptyString,
    actions: BTreeMap<CommandName, Operation>,
}

impl Component {
    pub fn try_new(
        description: NonEmptyString,
        actions: BTreeMap<CommandName, Operation>,
    ) -> Result<Self, ComponentError> {
        if actions.is_empty() {
            return Err(ComponentError::NoCommands);
        }
        Ok(Self {
            description,
            actions,
        })
    }

    pub fn description(&self) -> &NonEmptyString {
        &self.description
    }

    pub fn actions(&self) -> &BTreeMap<CommandName, Operation> {
        &self.actions
    }
}

impl TryFromHierarchy for Component {
    type Node = hierarchy::Component;
    type Error = ComponentFromHierarchyError;

    fn try_from_hierarchy(spec: &Spec, component: &Self::Node) -> Result<Self, Self::Error> {
        let description = description(component.description.as_deref())?;
        let actions =
            commands(spec, &component.actions).map_err(ComponentFromHierarchyError::Action)?;
        Ok(Self::try_new(description, actions)?)
    }
}

/// Why a [`Component`] could not be built.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ComponentError {
    /// The component would be a command that cannot do anything.
    #[error("the component has no commands")]
    NoCommands,
}

/// Why a hierarchy component could not become a [`Component`].
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ComponentFromHierarchyError {
    #[error(transparent)]
    Description(#[from] DescriptionError),
    #[error("invalid action")]
    Action(#[source] CommandsError<OperationError>),
    #[error(transparent)]
    Invalid(#[from] ComponentError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::test_support::description;
    use crate::test_support::{spec, yaml};

    #[test]
    fn rejects_a_component_without_commands() {
        assert_eq!(
            Component::try_new(description(), BTreeMap::new()),
            Err(ComponentError::NoCommands)
        );
    }

    #[test]
    fn rejects_a_hierarchy_component_without_a_description() {
        let component = yaml("actions: { get: getGroupCluster }");

        assert_eq!(
            Component::try_from_hierarchy(&spec(), &component),
            Err(ComponentFromHierarchyError::Description(
                DescriptionError::Missing
            ))
        );
    }
}
