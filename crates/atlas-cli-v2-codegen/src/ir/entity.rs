use std::collections::BTreeMap;

use atlas_cli_v2_models::hierarchy;
use atlas_cli_v2_models::non_empty_string::NonEmptyString;
use atlas_cli_v2_models::spec::Spec;

use super::{
    CommandName, Component, ComponentFromHierarchyError, Crud, CrudError, Operation, OperationError,
};
use crate::from_hierarchy::{
    CommandsError, DescriptionError, TryFromHierarchy, commands, description,
};

/// A resource and everything that can be done with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    description: NonEmptyString,
    crud: Crud,
    actions: BTreeMap<CommandName, Operation>,
    components: BTreeMap<CommandName, Component>,
}

impl Entity {
    pub fn try_new(
        description: NonEmptyString,
        crud: Crud,
        actions: BTreeMap<CommandName, Operation>,
        components: BTreeMap<CommandName, Component>,
    ) -> Result<Self, EntityError> {
        let entity = Self {
            description,
            crud,
            actions,
            components,
        };
        if entity.command_names().is_empty() {
            return Err(EntityError::NoCommands);
        }
        match entity.clashing_name() {
            Some(name) => Err(EntityError::NameClash(name.clone())),
            None => Ok(entity),
        }
    }

    pub fn description(&self) -> &NonEmptyString {
        &self.description
    }

    pub fn crud(&self) -> &Crud {
        &self.crud
    }

    pub fn actions(&self) -> &BTreeMap<CommandName, Operation> {
        &self.actions
    }

    pub fn components(&self) -> &BTreeMap<CommandName, Component> {
        &self.components
    }

    /// The names of all direct subcommands of this entity.
    pub(super) fn command_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.crud.command_names();
        names.extend(self.actions.keys().map(AsRef::as_ref));
        names.extend(self.components.keys().map(AsRef::as_ref));
        names
    }

    /// An action or component name that another command already has. Every
    /// clash involves one, because the CRUD verbs differ from each other.
    fn clashing_name(&self) -> Option<&CommandName> {
        let verbs = self.crud.command_names();
        let is_verb = |name: &CommandName| verbs.iter().any(|verb| *verb == name.as_ref());
        let action = self.actions.keys().find(|name| is_verb(name));
        action.or_else(|| {
            self.components
                .keys()
                .find(|name| is_verb(name) || self.actions.contains_key(*name))
        })
    }
}

impl TryFromHierarchy for Entity {
    type Node = hierarchy::Entity;
    type Error = EntityFromHierarchyError;

    fn try_from_hierarchy(spec: &Spec, entity: &Self::Node) -> Result<Self, Self::Error> {
        let description = description(entity.description.as_deref())?;
        let crud = Crud::try_from_hierarchy(spec, &entity.crud)?;
        let actions = commands(spec, &entity.actions).map_err(EntityFromHierarchyError::Action)?;
        let components =
            commands(spec, &entity.components).map_err(EntityFromHierarchyError::Component)?;
        Ok(Self::try_new(description, crud, actions, components)?)
    }
}

/// Why an [`Entity`] could not be built.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum EntityError {
    /// CRUD operations, actions and components are all subcommands of the
    /// entity, so their names have to differ.
    #[error("more than one command is named `{0}`")]
    NameClash(CommandName),
    /// The entity would be a command that cannot do anything.
    #[error("the entity has no commands")]
    NoCommands,
}

/// Why a hierarchy entity could not become an [`Entity`].
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum EntityFromHierarchyError {
    #[error(transparent)]
    Description(#[from] DescriptionError),
    #[error(transparent)]
    Crud(#[from] CrudError),
    #[error("invalid action")]
    Action(#[source] CommandsError<OperationError>),
    #[error("invalid component")]
    Component(#[source] CommandsError<ComponentFromHierarchyError>),
    #[error(transparent)]
    Invalid(#[from] EntityError),
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::ir::test_support::{description, name, operation};

    fn entity(action: &str, component: &str) -> Result<Entity, EntityError> {
        let crud = Crud {
            read: Some(operation()),
            ..Crud::default()
        };
        let component_value =
            Component::try_new(description(), BTreeMap::from([(name("get"), operation())]))
                .unwrap();
        Entity::try_new(
            description(),
            crud,
            BTreeMap::from([(name(action), operation())]),
            BTreeMap::from([(name(component), component_value)]),
        )
    }

    #[test]
    fn accepts_an_action_named_like_an_unused_crud_verb() {
        assert!(entity("list", "sample-dataset").is_ok());
    }

    #[rstest]
    #[case::action_and_crud("read", "sample-dataset", "read")]
    #[case::component_and_crud("status", "read", "read")]
    #[case::component_and_action("status", "status", "status")]
    fn rejects_two_commands_with_one_name(
        #[case] action: &str,
        #[case] component: &str,
        #[case] clash: &str,
    ) {
        assert_eq!(
            entity(action, component),
            Err(EntityError::NameClash(name(clash)))
        );
    }

    #[test]
    fn rejects_an_entity_without_commands() {
        assert_eq!(
            Entity::try_new(
                description(),
                Crud::default(),
                BTreeMap::new(),
                BTreeMap::new()
            ),
            Err(EntityError::NoCommands)
        );
    }
}
