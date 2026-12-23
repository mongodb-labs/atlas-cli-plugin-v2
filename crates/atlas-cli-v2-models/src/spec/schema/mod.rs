//! Turns an OpenAPI 3.0 schema into a self-contained JSON Schema 2020-12.
//!
//! An OpenAPI schema only makes sense inside its document: it points at
//! `#/components/schemas/...` and uses keywords of OpenAPI's own. The CLI needs
//! one schema per request and per response that works on its own. For a request,
//! this input:
//!
//! ```yaml
//! schema:
//!   $ref: "#/components/schemas/Cluster"
//! components:
//!   schemas:
//!     Cluster:
//!       type: object
//!       required: [id, name]
//!       properties:
//!         id: { type: string, readOnly: true }
//!         name: { type: string }
//!         comment: { type: string, nullable: true, example: "my cluster" }
//! ```
//!
//! becomes:
//!
//! ```yaml
//! type: object
//! required: [name]
//! properties:
//!   name: { type: string }
//!   comment: { type: [string, "null"] }
//! ```
//!
//! The steps, one per module, in the order they run:
//!
//! 1. [`bundle`]: copy the referenced components into `$defs`.
//! 2. [`discriminator`]: write the tag of each union variant into its branch.
//! 3. [`visibility`]: drop the properties this direction does not have.
//! 4. [`inline`]: replace each reference with the component.
//! 5. [`dialect`]: translate the keywords OpenAPI 3.0 spells differently.
//! 6. [`trim`]: delete what the CLI never reads.
//!
//! # Order
//!
//! Each step relies on what the earlier ones left in place:
//!
//! - `bundle` runs first. It is the only step that reads the OpenAPI document,
//!   and the later ones work on the `$defs` it fills. It also rewrites the
//!   targets of `discriminator.mapping`, so that they match the `$ref`s.
//! - `discriminator` runs after `bundle`, because it matches those targets
//!   against the `$ref` of each branch, and then removes `mapping`.
//! - `discriminator` runs before `inline`, because it needs the component names
//!   in the references.
//! - `visibility` runs before `inline`. A component that only contains itself
//!   through a hidden property would otherwise be left in `$defs`, unused.
//! - `discriminator` runs before `visibility`, so that a tag property that is
//!   hidden in this direction is removed again.
//! - `dialect` runs after `visibility`. It moves a nullable reference into an
//!   `anyOf` with a `null` branch, and `visibility` would no longer see what the
//!   component hides.
//! - `trim` runs after `visibility`, because it deletes `readOnly` and
//!   `writeOnly`.

use openapiv3_resolve::openapiv3::{self, OpenAPI, ReferenceOr};
use schemars::Schema;
use schemars::transform::Transform;

mod bundle;
mod dialect;
mod discriminator;
mod inline;
mod trim;
mod visibility;

pub use bundle::BundleError;

use visibility::Direction;

/// Converts `schema`, one of the schemas of `openapi`, for a request: it has
/// no read-only properties.
pub(super) fn convert_request(
    schema: &ReferenceOr<openapiv3::Schema>,
    openapi: &OpenAPI,
) -> Result<Schema, BundleError> {
    convert(schema, openapi, Direction::Request)
}

/// Converts `schema`, one of the schemas of `openapi`, for a response: it has
/// no write-only properties.
pub(super) fn convert_response(
    schema: &ReferenceOr<openapiv3::Schema>,
    openapi: &OpenAPI,
) -> Result<Schema, BundleError> {
    convert(schema, openapi, Direction::Response)
}

/// Converts `schema`, one of the schemas of `openapi`, for the given
/// direction: a request has no read-only properties and a response has no
/// write-only ones.
fn convert(
    schema: &ReferenceOr<openapiv3::Schema>,
    openapi: &OpenAPI,
    direction: Direction,
) -> Result<Schema, BundleError> {
    // The order matters, see the module documentation.
    let mut schema = bundle::bundle(schema, openapi)?;
    discriminator::TagBranches.transform(&mut schema);
    visibility::hide(&mut schema, direction);
    inline::inline(&mut schema);
    dialect::OpenApi30.transform(&mut schema);
    trim::Trim.transform(&mut schema);
    Ok(schema)
}

/// These tests enforce the order of the steps in [`convert`], as described in
/// the module documentation. Each one has an input that only converts correctly
/// when two steps run in the right order. **If one of them fails, a step was
/// moved**: restore the order instead of changing the expected schema.
#[cfg(test)]
mod ensure_order {
    use rstest::rstest;
    use serde_json::{Value, json};

    use super::*;

    #[rstest]
    #[case::discriminator_before_inline(
        json!({
            "Root": {
                "oneOf": [{"$ref": "#/components/schemas/Cat"}],
                "discriminator": {"propertyName": "kind"}
            },
            "Cat": {"type": "object"}
        }),
        json!({
            "oneOf": [{
                "allOf": [{"type": "object"}],
                "properties": {"kind": {"type": "string", "enum": ["Cat"]}},
                "required": ["kind"]
            }],
            "discriminator": {"propertyName": "kind"}
        })
    )]
    #[case::discriminator_before_visibility(
        json!({
            "Root": {
                "oneOf": [{"$ref": "#/components/schemas/Cat"}],
                "discriminator": {"propertyName": "kind"}
            },
            "Cat": {"type": "object", "properties": {"kind": {"type": "string", "readOnly": true}}}
        }),
        json!({
            "oneOf": [{
                "allOf": [{"type": "object", "properties": {}}],
                "properties": {},
                "required": []
            }],
            "discriminator": {"propertyName": "kind"}
        })
    )]
    #[case::visibility_before_inline(
        json!({
            "Root": {"type": "object", "properties": {"parent": {"$ref": "#/components/schemas/Parent"}}},
            "Parent": {
                "readOnly": true,
                "properties": {"child": {"$ref": "#/components/schemas/Root"}}
            }
        }),
        // Inlining first would leave `Root` behind in `$defs`.
        json!({"type": "object", "properties": {}})
    )]
    #[case::visibility_before_dialect(
        json!({
            "Root": {
                "type": "object",
                "properties": {"id": {"nullable": true, "allOf": [{"$ref": "#/components/schemas/Id"}]}}
            },
            "Id": {"type": "string", "readOnly": true}
        }),
        json!({"type": "object", "properties": {}})
    )]
    #[case::visibility_before_trim(
        json!({"Root": {"type": "object", "properties": {"id": {"type": "string", "readOnly": true}}}}),
        json!({"type": "object", "properties": {}})
    )]
    fn converts_a_request_only_in_this_order(#[case] components: Value, #[case] expected: Value) {
        let openapi: OpenAPI = serde_json::from_value(json!({
            "openapi": "3.0.1",
            "info": {"title": "order", "version": "1"},
            "paths": {},
            "components": {"schemas": components}
        }))
        .unwrap();
        let root = serde_json::from_value(json!({"$ref": "#/components/schemas/Root"})).unwrap();

        let schema = convert_request(&root, &openapi).unwrap();

        assert_eq!(schema.to_value(), expected);
    }
}
