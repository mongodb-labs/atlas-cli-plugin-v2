//! Writes the tag of each variant of a discriminated union into its branch.
//!
//! OpenAPI's `discriminator` says which property tells the variants of a `oneOf`
//! or `anyOf` apart, and its `mapping` says which value belongs to which
//! component. JSON Schema has no `discriminator`, and the component names that
//! `mapping` points at are gone after inlining. So each branch states its own tag,
//! and `mapping` is dropped. Without this, nothing says that `"AWS"` goes with the
//! AWS variant.
//!
//! Runs after [`bundle`](super::bundle), which has already pointed the `$ref`s
//! and the `mapping` targets at `$defs`.
//!
//! Before:
//!
//! ```yaml
//! oneOf:
//!   - $ref: "#/$defs/AwsProvider"
//!   - $ref: "#/$defs/GcpProvider"
//! discriminator:
//!   propertyName: providerName
//!   mapping:
//!     AWS: "#/$defs/AwsProvider"
//! ```
//!
//! After:
//!
//! ```yaml
//! oneOf:
//!   - $ref: "#/$defs/AwsProvider"
//!     properties:
//!       providerName: { type: string, enum: [AWS] }
//!     required: [providerName]
//!   - $ref: "#/$defs/GcpProvider"
//!     properties:
//!       providerName: { type: string, enum: [GcpProvider] } # not in `mapping`
//!     required: [providerName]
//! discriminator:
//!   propertyName: providerName
//! ```

use schemars::Schema;
use schemars::transform::{Transform, transform_subschemas};
use serde_json::{Map, Value, json};

use super::bundle::definition_name;

/// Makes each branch of a discriminated union state its own tag values, and
/// drops the `mapping`: it names references, which do not survive inlining.
pub(super) struct TagBranches;

impl Transform for TagBranches {
    fn transform(&mut self, schema: &mut Schema) {
        transform_subschemas(self, schema);
        let Some(object) = schema.as_object_mut() else {
            return;
        };
        let Some(Value::Object(discriminator)) = object.get_mut("discriminator") else {
            return;
        };
        let mapping = discriminator.remove("mapping");
        let Some(property) = discriminator
            .get("propertyName")
            .and_then(Value::as_str)
            .map(str::to_owned)
        else {
            return;
        };
        for keyword in ["oneOf", "anyOf"] {
            if let Some(Value::Array(branches)) = object.get_mut(keyword) {
                for branch in branches.iter_mut().filter_map(Value::as_object_mut) {
                    tag(branch, &property, mapping.as_ref());
                }
            }
        }
    }
}

/// A branch that the mapping does not mention is tagged with its component
/// name, as OpenAPI defines it.
fn tag(branch: &mut Map<String, Value>, property: &str, mapping: Option<&Value>) {
    let Some(reference) = branch.get("$ref").and_then(Value::as_str) else {
        return;
    };
    let mut tags: Vec<&str> = mapping
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(_, target)| target.as_str() == Some(reference))
        .map(|(tag, _)| tag.as_str())
        .collect();
    if tags.is_empty() {
        tags.extend(definition_name(reference));
    }
    let tag_schema = json!({"type": "string", "enum": tags});
    branch.insert("properties".to_owned(), json!({property: tag_schema}));
    branch.insert("required".to_owned(), json!([property]));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_each_branch_with_its_mapping_keys_or_component_name() {
        let mut schema = Schema::try_from(json!({
            "oneOf": [{"$ref": "#/$defs/Cat"}, {"$ref": "#/$defs/Dog"}],
            "discriminator": {
                "propertyName": "kind",
                "mapping": {"cat": "#/$defs/Cat", "lion": "#/$defs/Cat"}
            }
        }))
        .unwrap();

        TagBranches.transform(&mut schema);

        let tagged = |name: &str, tags: Value| {
            json!({
                "$ref": format!("#/$defs/{name}"),
                "properties": {"kind": {"type": "string", "enum": tags}},
                "required": ["kind"]
            })
        };
        assert_eq!(
            schema.to_value(),
            json!({
                "oneOf": [tagged("Cat", json!(["cat", "lion"])), tagged("Dog", json!(["Dog"]))],
                "discriminator": {"propertyName": "kind"}
            })
        );
    }
}
