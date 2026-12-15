//! Places where the MongoDB OpenAPI spec purposely diverges from the `OpenAPI`
//! specification.
//!
//! `foascli filter`, the tool that produces the published spec, changes the spec in
//! ways that are not equivalent to the spec before filtering. A code generator reads
//! the published spec, so the quirks are reproduced here to get the same result from
//! the raw spec. Each quirk names the code of `foascli` it copies.

mod unused_schemas;

use crate::cleanup::Fix;

pub use unused_schemas::RemoveUnusedSchemas;

/// All quirks. They run before every other fix, so those only see the spec the way
/// `foascli filter` leaves it.
pub fn all() -> Vec<Box<dyn Fix>> {
    vec![Box::new(RemoveUnusedSchemas)]
}
