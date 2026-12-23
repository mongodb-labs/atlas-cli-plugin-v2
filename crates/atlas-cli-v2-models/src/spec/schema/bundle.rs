//! Copies everything a schema points at into the schema itself.
//!
//! A reference such as `#/components/schemas/Cluster` points into the OpenAPI
//! document, which the converted schema does not carry. Every component reached
//! from the schema, also through another component, is copied into `$defs`, and
//! the references are pointed there. Components nothing reaches are left out.
//!
//! The targets of `discriminator.mapping` are references too: they are copied
//! and rewritten the same way, including a bare component name.
//! [`discriminator`](super::discriminator) relies on that.
//!
//! Before:
//!
//! ```yaml
//! $ref: "#/components/schemas/Cluster"
//! ```
//!
//! After:
//!
//! ```yaml
//! $ref: "#/$defs/Cluster"
//! $defs:
//!   Cluster:
//!     properties:
//!       tag: { $ref: "#/$defs/Tag" }
//!   Tag:
//!     type: string
//! ```

use openapiv3_resolve::openapiv3::{self, OpenAPI, ReferenceOr};
use openapiv3_resolve::{Resolve, ResolveError};
use schemars::Schema;
use schemars::transform::{Transform, transform_subschemas};
use serde::Serialize;
use serde_json::{Map, Value};

const COMPONENT_PREFIX: &str = "#/components/schemas/";
const DEFINITION_PREFIX: &str = "#/$defs/";

/// The component a reference into `$defs` names.
pub(super) fn definition_name(reference: &str) -> Option<&str> {
    reference.strip_prefix(DEFINITION_PREFIX)
}

/// Serializes `schema` and copies every component it references, directly or
/// through another component, into `$defs`. References keep pointing at the
/// component by name, so recursive schemas stay finite.
pub(super) fn bundle(
    schema: &ReferenceOr<openapiv3::Schema>,
    openapi: &OpenAPI,
) -> Result<Schema, BundleError> {
    let mut references = References::default();
    let mut root = to_json_schema(schema)?;
    references.transform(&mut root);

    let mut definitions = Map::new();
    while let Some(reference) = references.pending.pop() {
        let Some(name) = reference.strip_prefix(COMPONENT_PREFIX) else {
            return Err(BundleError::UnsupportedReference(reference));
        };
        if definitions.contains_key(name) {
            continue;
        }
        let component = openapi.resolve_ref::<openapiv3::Schema>(&reference)?;
        let mut component = to_json_schema(component)?;
        references.transform(&mut component);
        definitions.insert(name.to_owned(), component.to_value());
    }

    if !definitions.is_empty() {
        root.insert("$defs".to_owned(), Value::Object(definitions));
    }
    Ok(root)
}

fn to_json_schema(schema: &impl Serialize) -> Result<Schema, serde_json::Error> {
    Schema::try_from(serde_json::to_value(schema)?)
}

/// Points the references of a schema at `$defs`, and remembers the components
/// they named. Only visits subschemas, so a `$ref` inside an example or a
/// default is left alone.
#[derive(Default)]
struct References {
    pending: Vec<String>,
}

impl References {
    fn point_to_definition(&mut self, reference: &mut String) {
        self.pending.push(reference.clone());
        if let Some(name) = reference.strip_prefix(COMPONENT_PREFIX) {
            *reference = format!("{DEFINITION_PREFIX}{name}");
        }
    }
}

impl Transform for References {
    fn transform(&mut self, schema: &mut Schema) {
        if let Some(object) = schema.as_object_mut() {
            if let Some(Value::String(reference)) = object.get_mut("$ref") {
                self.point_to_definition(reference);
            }
            let mapping = object
                .get_mut("discriminator")
                .and_then(|discriminator| discriminator.get_mut("mapping"))
                .and_then(Value::as_object_mut);
            for target in mapping.into_iter().flat_map(Map::values_mut) {
                if let Value::String(target) = target {
                    // OpenAPI also allows a bare component name here.
                    if !target.contains('/') {
                        target.insert_str(0, COMPONENT_PREFIX);
                    }
                    self.point_to_definition(target);
                }
            }
        }
        transform_subschemas(self, schema);
    }
}

/// Why an OpenAPI schema could not be bundled with the components it references.
#[derive(Debug, thiserror::Error)]
pub enum BundleError {
    #[error("`{0}` does not reference a component schema")]
    UnsupportedReference(String),
    #[error(transparent)]
    Resolve(#[from] ResolveError),
    #[error("failed to represent the schema as JSON")]
    Json(#[from] serde_json::Error),
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;

    use super::*;

    fn bundled(schema: Value, components: Value) -> Result<Value, BundleError> {
        let openapi: OpenAPI = serde_json::from_value(json!({
            "openapi": "3.0.1",
            "info": {"title": "Atlas", "version": "2.0"},
            "paths": {},
            "components": {"schemas": components}
        }))
        .unwrap();
        let schema = serde_json::from_value(schema).unwrap();
        bundle(&schema, &openapi).map(Schema::to_value)
    }

    fn reference(name: &str) -> Value {
        json!({"$ref": format!("#/components/schemas/{name}")})
    }

    #[test]
    fn copies_direct_and_transitive_components_into_defs() {
        let components = json!({
            "A": {"type": "array", "items": reference("B")},
            "B": {"type": "string", "description": "A name."},
            "Unused": {"type": "string"}
        });

        assert_eq!(
            bundled(reference("A"), components).unwrap(),
            json!({
                "$ref": "#/$defs/A",
                "$defs": {
                    "A": {"type": "array", "items": {"$ref": "#/$defs/B"}},
                    "B": {"type": "string", "description": "A name."}
                }
            })
        );
    }

    #[test]
    fn keeps_a_recursive_component_as_a_reference_to_itself() {
        let node = json!({"type": "object", "properties": {"child": reference("Node")}});

        let schema = bundled(reference("Node"), json!({"Node": node})).unwrap();

        assert_eq!(
            schema["$defs"]["Node"]["properties"]["child"],
            json!({"$ref": "#/$defs/Node"})
        );
    }

    #[rstest]
    #[case::pointer("#/components/schemas/Cat")]
    #[case::bare_name("Cat")]
    fn points_a_discriminator_mapping_at_defs(#[case] target: &str) {
        let pet = json!({
            "oneOf": [reference("Cat")],
            "discriminator": {"propertyName": "kind", "mapping": {"cat": target}}
        });

        let schema = bundled(pet, json!({"Cat": {"type": "object"}})).unwrap();

        assert_eq!(schema["discriminator"]["mapping"]["cat"], "#/$defs/Cat");
    }

    #[test]
    fn leaves_a_ref_inside_an_example_alone() {
        let example = json!({"$ref": "#/components/schemas/Missing"});
        let schema = json!({"type": "object", "example": example});

        assert_eq!(bundled(schema.clone(), json!({})).unwrap(), schema);
    }

    #[test]
    fn rejects_an_unknown_component() {
        assert!(matches!(
            bundled(reference("Missing"), json!({})),
            Err(BundleError::Resolve(_))
        ));
    }

    #[test]
    fn rejects_a_reference_outside_the_component_schemas() {
        assert!(matches!(
            bundled(json!({"$ref": "#/components/responses/Ok"}), json!({})),
            Err(BundleError::UnsupportedReference(_))
        ));
    }
}
