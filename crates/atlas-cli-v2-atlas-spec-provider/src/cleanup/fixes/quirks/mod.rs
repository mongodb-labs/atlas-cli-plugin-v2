//! Places where the MongoDB OpenAPI spec purposely diverges from the `OpenAPI`
//! specification.
//!
//! `foascli filter`, the tool that produces the published spec, changes the spec in
//! ways that are not equivalent to the spec before filtering. A code generator reads
//! the published spec, so the quirks are reproduced here to get the same result from
//! the raw spec. Each quirk names the code it copies.
//!
//! A quirk can also remove something the spec describes but a client cannot use.

mod envelope_pretty_parameters;
mod overlapping_string_enum_one_of;
mod unused_schemas;

use crate::cleanup::Fix;

pub use envelope_pretty_parameters::RemoveEnvelopeAndPrettyParameters;
pub use overlapping_string_enum_one_of::OverlappingStringEnumOneOf;
pub use unused_schemas::RemoveUnusedSchemas;

/// All quirks. They run before every other fix, so those only see the spec with the
/// quirks applied.
pub fn all() -> Vec<Box<dyn Fix>> {
    vec![
        Box::new(RemoveUnusedSchemas),
        Box::new(RemoveEnvelopeAndPrettyParameters),
        Box::new(OverlappingStringEnumOneOf),
    ]
}
