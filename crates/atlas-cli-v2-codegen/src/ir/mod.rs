//! Intermediate representation of the generated CLI.
//!
//! It holds what the help text and the emitter cannot derive. It is free of
//! proc-macro machinery, so building it from the spec is easy to test.

mod body;
mod body_flag;
mod cli;
mod command_name;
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

pub use body::Body;
pub use body_flag::BodyFlag;
pub use cli::Cli;
pub use command_name::{CommandName, CommandNameError};
pub use component::Component;
pub use crud::Crud;
pub use entity::{Entity, EntityError};
pub use enum_values::{EnumValues, EnumValuesError};
pub use flag_kind::FlagKind;
pub use group::{Group, GroupError};
pub use operation::Operation;
pub use operation_child::OperationChild;
pub use operation_versions::{OperationVersions, OperationVersionsError};
pub use property_path::{PropertyPath, PropertyPathError};
pub use value_count::ValueCount;
