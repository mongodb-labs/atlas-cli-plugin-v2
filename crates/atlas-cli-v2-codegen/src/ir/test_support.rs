use std::collections::BTreeMap;

use atlas_cli_v2_models::non_empty_string::NonEmptyString;

use super::{
    CommandName, Component, Crud, Entity, Headers, Operation, OperationChild, OperationVersions,
    ParameterizedPath, Verb,
};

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

pub(super) fn entity_with_read() -> Entity {
    let crud = Crud {
        read: Some(operation()),
        ..Crud::default()
    };
    Entity::try_new(description(), crud, BTreeMap::new(), BTreeMap::new()).unwrap()
}

pub(super) fn entity_with_component(component: &str) -> Entity {
    let actions = BTreeMap::from([(name("get"), operation())]);
    Entity::try_new(
        description(),
        Crud::default(),
        BTreeMap::new(),
        BTreeMap::from([(
            name(component),
            Component::try_new(description(), actions).unwrap(),
        )]),
    )
    .unwrap()
}
