use std::collections::BTreeMap;

use atlas_cli_v2_models::http_verb::Verb;
use atlas_cli_v2_models::non_empty_string::NonEmptyString;
use atlas_cli_v2_models::spec::{Headers, ParameterizedPath};

use super::{CommandName, Crud, Entity, Operation, OperationChild, OperationVersions};

pub(super) fn name(name: &str) -> CommandName {
    name.parse().unwrap()
}

pub(super) fn description() -> NonEmptyString {
    NonEmptyString::try_new("About").unwrap()
}

pub(super) fn operation() -> Operation {
    Operation {
        id: "getGroupCluster".parse().unwrap(),
        description: description(),
        method: "get".parse::<Verb>().unwrap(),
        path: ParameterizedPath {
            parts: Vec::new(),
            suffix: None,
            query_parameters: Vec::new(),
        },
        headers: Headers {
            parameters: BTreeMap::new(),
        },
        versions: OperationVersions::try_new(BTreeMap::from([(
            "2024-10-23".parse().unwrap(),
            OperationChild {
                request: None,
                responses: BTreeMap::new(),
            },
        )]))
        .unwrap(),
    }
}

pub(super) fn entity_with_action(action: &str) -> Entity {
    Entity::try_new(
        description(),
        Crud::default(),
        BTreeMap::from([(name(action), operation())]),
        BTreeMap::new(),
    )
    .unwrap()
}
