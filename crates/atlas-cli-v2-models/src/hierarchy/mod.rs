mod operation_config;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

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

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    entities: BTreeMap<String, Entity>,
}

impl Group {
    pub fn entities(&self) -> impl Iterator<Item = (&String, &Entity)> {
        self.entities.iter()
    }
}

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
                        entities: convert_args!(
                            keys = String::from,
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
}
