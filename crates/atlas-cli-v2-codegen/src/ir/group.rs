use std::collections::BTreeMap;

use atlas_cli_v2_models::hierarchy;
use atlas_cli_v2_models::non_empty_string::NonEmptyString;
use atlas_cli_v2_models::spec::Spec;

use super::{CommandName, CommandNameError, Entity, EntityFromHierarchyError};
use crate::from_hierarchy::{
    CommandsError, DescriptionError, TryFromHierarchy, commands, description,
};

/// A top-level command and the entities under it.
///
/// Every entity is a subcommand of the group. The commands of the main entity
/// are also available directly on the group, so `clusters read` and
/// `clusters cluster read` run the same operation.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    description: NonEmptyString,
    main_entity: Option<CommandName>,
    entities: BTreeMap<CommandName, Entity>,
}

impl Group {
    pub fn try_new(
        description: NonEmptyString,
        main_entity: Option<CommandName>,
        entities: BTreeMap<CommandName, Entity>,
    ) -> Result<Self, GroupError> {
        if entities.is_empty() {
            return Err(GroupError::NoEntities);
        }
        if let Some(name) = &main_entity {
            let main = entities
                .get(name)
                .ok_or_else(|| GroupError::UnknownMainEntity(name.clone()))?;
            let commands = main.command_names();
            if let Some(clash) = entities
                .keys()
                .find(|entity| commands.contains(&entity.as_ref()))
            {
                return Err(GroupError::NameClash(clash.clone()));
            }
        }
        Ok(Self {
            description,
            main_entity,
            entities,
        })
    }

    pub fn description(&self) -> &NonEmptyString {
        &self.description
    }

    /// The main entity, which is always one of [`Group::entities`].
    pub fn main_entity(&self) -> Option<&CommandName> {
        self.main_entity.as_ref()
    }

    pub fn entities(&self) -> &BTreeMap<CommandName, Entity> {
        &self.entities
    }
}

impl TryFromHierarchy for Group {
    type Node = hierarchy::Group;
    type Error = GroupFromHierarchyError;

    fn try_from_hierarchy(spec: &Spec, group: &Self::Node) -> Result<Self, Self::Error> {
        let description = description(group.description.as_deref())?;
        let main_entity = group
            .main_entity()
            .map(|name| {
                CommandName::from_hierarchy_name(name.as_ref()).map_err(|source| {
                    GroupFromHierarchyError::MainEntityName {
                        name: name.to_string(),
                        source,
                    }
                })
            })
            .transpose()?;
        let entities = commands(spec, group.entities()).map_err(GroupFromHierarchyError::Entity)?;
        Ok(Self::try_new(description, main_entity, entities)?)
    }
}

/// Why a [`Group`] could not be built.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum GroupError {
    #[error("main entity `{0}` is not one of the group's entities")]
    UnknownMainEntity(CommandName),
    /// The entities and the main entity's commands are all subcommands of the
    /// group, so their names have to differ.
    #[error("`{0}` is both an entity and a command of the main entity")]
    NameClash(CommandName),
    /// The group would be a command that cannot do anything.
    #[error("the group has no entities")]
    NoEntities,
}

/// Why a hierarchy group could not become a [`Group`].
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum GroupFromHierarchyError {
    #[error(transparent)]
    Description(#[from] DescriptionError),
    #[error("main entity `{name}` cannot be turned into a command name")]
    MainEntityName {
        name: String,
        #[source]
        source: CommandNameError,
    },
    #[error("invalid entity")]
    Entity(#[source] CommandsError<EntityFromHierarchyError>),
    #[error(transparent)]
    Invalid(#[from] GroupError),
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::ir::test_support::{
        description, entity_with_action, entity_with_component, entity_with_read, name,
    };
    use crate::test_support::{spec, yaml};

    fn group(main_entity: &str, action: &str) -> Result<Group, GroupError> {
        let entities = BTreeMap::from([
            (name("cluster"), entity_with_action(action)),
            (name("snapshot"), entity_with_action("restore")),
        ]);
        Group::try_new(description(), Some(name(main_entity)), entities)
    }

    #[test]
    fn accepts_a_main_entity_without_clashes() {
        assert!(group("cluster", "upgrade").is_ok());
    }

    #[test]
    fn rejects_an_unknown_main_entity() {
        assert_eq!(
            group("missing", "upgrade"),
            Err(GroupError::UnknownMainEntity(name("missing")))
        );
    }

    #[rstest]
    #[case::another_entity("snapshot")]
    #[case::itself("cluster")]
    fn rejects_a_main_entity_command_named_like_an_entity(#[case] action: &str) {
        assert_eq!(
            group("cluster", action),
            Err(GroupError::NameClash(name(action)))
        );
    }

    #[rstest]
    #[case::crud(entity_with_read())]
    #[case::component(entity_with_component("read"))]
    fn rejects_every_kind_of_main_entity_command_named_like_an_entity(#[case] main: Entity) {
        let entities = BTreeMap::from([
            (name("cluster"), main),
            (name("read"), entity_with_action("restore")),
        ]);

        assert_eq!(
            Group::try_new(description(), Some(name("cluster")), entities),
            Err(GroupError::NameClash(name("read")))
        );
    }

    #[test]
    fn rejects_a_group_without_entities() {
        assert_eq!(
            Group::try_new(description(), None, BTreeMap::new()),
            Err(GroupError::NoEntities)
        );
    }

    #[test]
    fn turns_the_main_entity_into_its_command_name() {
        let group = yaml(
            "{ description: About, mainEntity: Cloud Cluster, entities: {
               Cloud Cluster: { description: About, crud: { read: getGroupCluster } } } }",
        );

        let group = Group::try_from_hierarchy(&spec(), &group).unwrap();

        assert_eq!(group.main_entity(), Some(&name("cloud-cluster")));
    }

    #[test]
    fn reports_a_main_entity_that_is_not_a_command_name() {
        let group = yaml(
            "{ description: About, mainEntity: Help, entities: {
               Help: { description: About, crud: { read: getGroupCluster } } } }",
        );

        assert!(matches!(
            Group::try_from_hierarchy(&spec(), &group),
            Err(GroupFromHierarchyError::MainEntityName { name, .. }) if name == "Help"
        ));
    }
}
