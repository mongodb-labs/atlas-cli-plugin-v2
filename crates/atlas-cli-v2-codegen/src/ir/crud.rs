use super::Operation;

/// The create/delete/list/read/update operations of an entity.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Crud {
    pub create: Option<Operation>,
    pub delete: Option<Operation>,
    pub list: Option<Operation>,
    pub read: Option<Operation>,
    pub update: Option<Operation>,
}
