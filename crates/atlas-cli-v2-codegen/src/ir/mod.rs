//! Intermediate representation of the generated CLI.
//!
//! The emitter reads only this, never the spec or the hierarchy. It is free of
//! proc-macro machinery, so building it from the spec is easy to test.

mod body;
mod body_flag;
mod cli;
mod component;
mod coverage;
mod crud;
mod entity;
mod group;
mod operation;
mod operation_child;
mod operation_versions;
mod property_path;
#[cfg(test)]
mod test_support;

pub use crate::command_name::{CommandName, CommandNameError};
pub use crate::from_hierarchy::{CommandsError, DescriptionError};
pub use atlas_cli_v2_models::http_verb::Verb;
pub use atlas_cli_v2_models::spec::{
    EnumValues, HeaderName, Headers, Parameter, ParameterizedPath, Part, QueryParameter, Suffix,
    ValueCount, ValueKind,
};
pub use atlas_cli_v2_models::versioned_mediatype::MediaType;
pub use body::{Body, BodyError};
pub use body_flag::BodyFlag;
pub use cli::{Cli, CliError};
pub use component::{Component, ComponentError, ComponentFromHierarchyError};
pub use coverage::ValidationError;
pub use crud::{Crud, CrudError, CrudVerb};
pub use entity::{Entity, EntityError, EntityFromHierarchyError};
pub use group::{Group, GroupError, GroupFromHierarchyError};
pub use operation::{Operation, OperationError, OperationFromSpecError};
pub use operation_child::OperationChild;
pub use operation_versions::{OperationVersions, OperationVersionsError};
pub use property_path::PropertyPath;
pub use schemars::Schema;
