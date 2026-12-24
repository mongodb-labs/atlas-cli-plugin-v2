//! Intermediate representation of the generated CLI.
//!
//! The emitter reads only this, never the spec or the hierarchy. It is free of
//! proc-macro machinery, so building it from the spec is easy to test.

mod body;
mod body_flag;
mod cli;
mod component;
mod crud;
mod entity;
mod enum_values;
mod flag_kind;
mod group;
mod operation;
mod operation_child;
mod operation_versions;
mod property_path;
#[cfg(test)]
mod test_support;
mod value_count;

pub use crate::command_name::{CommandName, CommandNameError};
pub use crate::from_hierarchy::{CommandsError, DescriptionError};
pub use body::{Body, BodyError};
pub use body_flag::BodyFlag;
pub use cli::{Cli, CliError, ValidationError};
pub use component::{Component, ComponentError, ComponentFromHierarchyError};
pub use crud::{Crud, CrudError, CrudVerb};
pub use entity::{Entity, EntityError, EntityFromHierarchyError};
pub use enum_values::{EnumValues, EnumValuesError};
pub use flag_kind::FlagKind;
pub use group::{Group, GroupError, GroupFromHierarchyError};
pub use operation::{Operation, OperationError, OperationFromSpecError};
pub use operation_child::OperationChild;
pub use operation_versions::{OperationVersions, OperationVersionsError};
pub use property_path::{PropertyPath, PropertyPathError};
pub use value_count::ValueCount;
