use std::collections::{BTreeMap, BTreeSet};

use atlas_cli_v2_models::non_empty_string::NonEmptyString;

use super::{CommandName, Component, Crud, Operation};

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
        let mut seen = BTreeSet::new();
        match entity
            .command_names()
            .into_iter()
            .find(|name| !seen.insert(*name))
        {
            Some(clash) => Err(EntityError::NameClash(clash.to_owned())),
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
        let Crud {
            create,
            delete,
            list,
            read,
            update,
        } = &self.crud;
        let crud = [
            ("create", create),
            ("delete", delete),
            ("list", list),
            ("read", read),
            ("update", update),
        ];
        crud.into_iter()
            .filter_map(|(verb, operation)| operation.as_ref().map(|_| verb))
            .chain(self.actions.keys().map(AsRef::as_ref))
            .chain(self.components.keys().map(AsRef::as_ref))
            .collect()
    }
}

/// Why an [`Entity`] could not be built.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum EntityError {
    #[error("more than one command is named `{0}`")]
    NameClash(String),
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
        let component_value = Component {
            description: description(),
            actions: BTreeMap::new(),
        };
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
            Err(EntityError::NameClash(clash.to_owned()))
        );
    }
}
