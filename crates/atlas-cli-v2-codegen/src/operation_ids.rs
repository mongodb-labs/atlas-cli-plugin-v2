use atlas_cli_v2_models::hierarchy::{Component, Crud, Entity, Group, Hierarchy};
use atlas_cli_v2_models::operation_id::OperationId;

/// The operations a hierarchy node has commands for, repeats included.
pub(crate) trait GetOperationIds {
    fn operation_ids(&self) -> impl Iterator<Item = &OperationId>;
}

impl GetOperationIds for Hierarchy {
    fn operation_ids(&self) -> impl Iterator<Item = &OperationId> {
        self.groups().flat_map(|(_, group)| group.operation_ids())
    }
}

impl GetOperationIds for Group {
    fn operation_ids(&self) -> impl Iterator<Item = &OperationId> {
        self.entities()
            .flat_map(|(_, entity)| entity.operation_ids())
    }
}

impl GetOperationIds for Entity {
    fn operation_ids(&self) -> impl Iterator<Item = &OperationId> {
        let actions = self.actions.values().map(|config| &config.operation_id);
        let components = self.components.values();
        self.crud
            .operation_ids()
            .chain(actions)
            .chain(components.flat_map(GetOperationIds::operation_ids))
    }
}

impl GetOperationIds for Crud {
    fn operation_ids(&self) -> impl Iterator<Item = &OperationId> {
        let Crud {
            create,
            read,
            update,
            delete,
            list,
        } = self;
        [create, read, update, delete, list]
            .into_iter()
            .flatten()
            .map(|config| &config.operation_id)
    }
}

impl GetOperationIds for Component {
    fn operation_ids(&self) -> impl Iterator<Item = &OperationId> {
        self.actions.values().map(|config| &config.operation_id)
    }
}
