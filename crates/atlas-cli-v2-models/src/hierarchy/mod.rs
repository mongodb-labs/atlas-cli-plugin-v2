mod entity_name;
mod operation_config;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use entity_name::{EntityName, EntityNameError};
pub use operation_config::OperationConfig;

/// The CLI hierarchy: group -> entities -> operations.
///
/// `Deserialize` lets a manual `cli.yaml` drive code generation instead of
/// inferring the structure from the spec (see `/atlas-cli-codegen`).
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hierarchy {
    #[serde(default)]
    groups: BTreeMap<String, Group>,
}

impl Hierarchy {
    pub fn groups(&self) -> impl Iterator<Item = (&String, &Group)> {
        self.groups.iter()
    }
}

/// A set of related entities, one of which may be the main one.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "UncheckedGroup")]
pub struct Group {
    pub description: Option<String>,
    #[serde(rename = "mainEntity")]
    main_entity: Option<EntityName>,
    entities: BTreeMap<EntityName, Entity>,
}

impl Group {
    /// The main entity, which is always one of [`Group::entities`].
    pub fn main_entity(&self) -> Option<&EntityName> {
        self.main_entity.as_ref()
    }

    pub fn entities(&self) -> impl Iterator<Item = (&EntityName, &Entity)> {
        self.entities.iter()
    }
}

impl TryFrom<UncheckedGroup> for Group {
    type Error = UnknownMainEntity;

    fn try_from(group: UncheckedGroup) -> Result<Self, Self::Error> {
        if let Some(name) = &group.main_entity
            && !group.entities.contains_key(name)
        {
            return Err(UnknownMainEntity(name.clone()));
        }
        Ok(Self {
            description: group.description,
            main_entity: group.main_entity,
            entities: group.entities,
        })
    }
}

/// A [`Group`] as written, before `mainEntity` is checked against `entities`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UncheckedGroup {
    #[serde(default)]
    description: Option<String>,
    #[serde(default, rename = "mainEntity")]
    main_entity: Option<EntityName>,
    #[serde(default)]
    entities: BTreeMap<EntityName, Entity>,
}

#[derive(Debug, thiserror::Error)]
#[error("main entity `{0}` is not one of the group's entities")]
struct UnknownMainEntity(EntityName);

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entity {
    #[serde(default)]
    pub description: Option<String>,

    #[serde(default)]
    pub crud: Crud,

    #[serde(default)]
    pub actions: BTreeMap<String, OperationConfig>,

    // components
    #[serde(default)]
    pub components: BTreeMap<String, Component>,
}

/// The create/read/update/delete/list operations of an entity.
#[derive(Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crud {
    pub create: Option<OperationConfig>,
    pub read: Option<OperationConfig>,
    pub update: Option<OperationConfig>,
    pub delete: Option<OperationConfig>,
    pub list: Option<OperationConfig>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub actions: BTreeMap<String, OperationConfig>,
}

#[cfg(test)]
mod tests {
    use maplit::{btreemap, btreeset, convert_args};

    use super::*;

    #[test]
    fn crud_is_grouped_and_optional() {
        let yaml = include_str!("../../tests/fixtures/crud.yaml");
        let h: Hierarchy = serde_saphyr::from_str(yaml).unwrap();

        let entity = |crud| Entity {
            description: None,
            crud,
            actions: btreemap! {},
            components: btreemap! {},
        };
        let expected = Hierarchy {
            groups: convert_args!(
                keys = String::from,
                btreemap!(
                    "G" => Group {
                        description: None,
                        main_entity: None,
                        entities: convert_args!(
                            keys = |name: &str| name.parse::<EntityName>().unwrap(),
                            btreemap!(
                                "E" => entity(Crud {
                                    read: Some(OperationConfig { operation_id: "getGroupCluster".parse().unwrap(), template: btreeset! {} }),
                                    list: Some(OperationConfig { operation_id: "listClusterDetails".parse().unwrap(), template: btreeset! {"./l.ncl".into()} }),
                                    ..Crud::default()
                                }),
                                "Empty" => entity(Crud::default()),
                            )
                        ),
                    },
                )
            ),
        };
        assert_eq!(h, expected);
    }

    #[test]
    fn crud_fields_at_entity_level_are_rejected() {
        let yaml = include_str!("../../tests/fixtures/invalid/crud_at_entity_level.yaml");
        assert!(serde_saphyr::from_str::<Hierarchy>(yaml).is_err());
    }

    #[test]
    fn main_entity_that_is_not_an_entity_is_rejected() {
        let yaml = include_str!("../../tests/fixtures/invalid/unknown_main_entity.yaml");
        let error = serde_saphyr::from_str::<Hierarchy>(yaml).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("main entity `Missing` is not one of the group's entities"),
            "{error}"
        );
    }
}
