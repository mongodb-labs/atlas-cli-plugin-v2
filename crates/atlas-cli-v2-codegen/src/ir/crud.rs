use std::fmt::{self, Display, Formatter};

use atlas_cli_v2_models::hierarchy::{self, OperationConfig};
use atlas_cli_v2_models::spec::Spec;

use crate::from_hierarchy::TryFromHierarchy;

use super::{Operation, OperationError};

/// The create/delete/list/read/update operations of an entity.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Crud {
    pub create: Option<Operation>,
    pub delete: Option<Operation>,
    pub list: Option<Operation>,
    pub read: Option<Operation>,
    pub update: Option<Operation>,
}

impl Crud {
    /// The commands of the slots that have an operation.
    pub(super) fn command_names(&self) -> Vec<&'static str> {
        let Self {
            create,
            delete,
            list,
            read,
            update,
        } = self;
        [
            (CrudVerb::Create, create),
            (CrudVerb::Delete, delete),
            (CrudVerb::List, list),
            (CrudVerb::Read, read),
            (CrudVerb::Update, update),
        ]
        .into_iter()
        .filter_map(|(verb, operation)| operation.as_ref().map(|_| verb.as_str()))
        .collect()
    }
}

impl TryFromHierarchy for Crud {
    type Node = hierarchy::Crud;
    type Error = CrudError;

    fn try_from_hierarchy(spec: &Spec, crud: &Self::Node) -> Result<Self, Self::Error> {
        let operation = |verb, config: &Option<OperationConfig>| {
            config
                .as_ref()
                .map(|config| Operation::try_from_hierarchy(spec, config))
                .transpose()
                .map_err(|source| CrudError { verb, source })
        };
        Ok(Self {
            create: operation(CrudVerb::Create, &crud.create)?,
            delete: operation(CrudVerb::Delete, &crud.delete)?,
            list: operation(CrudVerb::List, &crud.list)?,
            read: operation(CrudVerb::Read, &crud.read)?,
            update: operation(CrudVerb::Update, &crud.update)?,
        })
    }
}

/// Why the CRUD slots of an entity could not become a [`Crud`].
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("invalid `{verb}` operation")]
pub struct CrudError {
    pub verb: CrudVerb,
    #[source]
    pub source: OperationError,
}

/// The verbs a [`Crud`] has a slot for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrudVerb {
    Create,
    Delete,
    List,
    Read,
    Update,
}

impl CrudVerb {
    /// How the verb is spelled as a command.
    fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Delete => "delete",
            Self::List => "list",
            Self::Read => "read",
            Self::Update => "update",
        }
    }
}

impl Display for CrudVerb {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::ir::test_support::operation;
    use crate::test_support::{spec, yaml};

    #[test]
    fn names_a_command_for_each_filled_slot() {
        let crud = Crud {
            create: Some(operation()),
            update: Some(operation()),
            ..Crud::default()
        };

        assert_eq!(crud.command_names(), ["create", "update"]);
    }

    #[rstest]
    #[case("create", CrudVerb::Create)]
    #[case("delete", CrudVerb::Delete)]
    #[case("list", CrudVerb::List)]
    #[case("read", CrudVerb::Read)]
    #[case("update", CrudVerb::Update)]
    fn reports_the_verb_of_an_invalid_slot(#[case] slot: &str, #[case] verb: CrudVerb) {
        let crud = yaml(&format!("{slot}: getSystemStatus"));

        let error = Crud::try_from_hierarchy(&spec(), &crud).unwrap_err();

        assert_eq!(error.verb, verb);
        assert!(matches!(error.source, OperationError::NoVersions { .. }));
    }
}
