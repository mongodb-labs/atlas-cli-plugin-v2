use serde_json::{Map, Value};

use crate::cleanup::{Fix, pointer::pointers};

/// Moves a `discriminator` from an `allOf` into the member that holds the `oneOf`.
///
/// A base class that could not be turned into a pure `oneOf` ends up with its fields
/// and its `oneOf` in separate `allOf` members, and the `discriminator` on the outer
/// schema. A `discriminator` selects one of the `oneOf` schemas, so it belongs next to
/// the `oneOf` it selects from:
///
/// ```yaml
/// discriminator: { ... }          allOf:
/// allOf:                            - type: object
///   - type: object                    properties: { ... }
///     properties: { ... }           - discriminator: { ... }
///   - oneOf: [A, B]                   oneOf: [A, B]
/// ```
///
/// Only acts when the outer schema has a `discriminator` and an `allOf`, but no
/// `oneOf` or `anyOf` of its own, and exactly one `allOf` member is a bare `oneOf`
/// without a `discriminator`. Keys other than the `discriminator` stay where they are.
/// Run it after `BaseClassUnion`, which reads the `discriminator` from the outer
/// schema.
pub struct AllOfDiscriminator;

impl Fix for AllOfDiscriminator {
    fn name(&self) -> &'static str {
        "discriminator next to allOf"
    }

    fn apply(&self, spec: &mut Value) {
        for pointer in pointers(spec, |schema| {
            schema.contains_key("allOf") && schema.contains_key("discriminator")
        }) {
            if let Some(Value::Object(schema)) = spec.pointer_mut(&pointer) {
                move_discriminator_into_one_of(schema);
            }
        }
    }
}

fn move_discriminator_into_one_of(schema: &mut Map<String, Value>) {
    if schema.contains_key("oneOf") || schema.contains_key("anyOf") {
        return;
    }
    let Some(discriminator) = schema.get("discriminator").cloned() else {
        return;
    };
    let Some(Value::Array(members)) = schema.get_mut("allOf") else {
        return;
    };
    let mut bare_one_ofs = members.iter_mut().filter_map(bare_one_of);
    let (Some(one_of), None) = (bare_one_ofs.next(), bare_one_ofs.next()) else {
        return;
    };
    one_of.insert("discriminator".to_owned(), discriminator);
    schema.remove("discriminator");
}

/// The member if it is nothing but a non-empty `oneOf`.
fn bare_one_of(member: &mut Value) -> Option<&mut Map<String, Value>> {
    let member = member.as_object_mut()?;
    let is_bare = member.len() == 1
        && member
            .get("oneOf")
            .and_then(Value::as_array)
            .is_some_and(|members| !members.is_empty());
    is_bare.then_some(member)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn apply(mut spec: Value) -> Value {
        AllOfDiscriminator.apply(&mut spec);
        spec
    }

    #[test]
    fn moves_the_discriminator_into_the_one_of_member() {
        let spec = json!({"components": {"schemas": {"A": {
            "title": "t",
            "discriminator": {"propertyName": "kind", "mapping": {"b": "#/x"}},
            "allOf": [
                {"type": "object", "properties": {"kind": {"type": "string"}}},
                {"oneOf": [{"$ref": "#/x"}]},
            ],
        }}}});

        assert_eq!(
            apply(spec),
            json!({"components": {"schemas": {"A": {
                "title": "t",
                "allOf": [
                    {"type": "object", "properties": {"kind": {"type": "string"}}},
                    {
                        "discriminator": {"propertyName": "kind", "mapping": {"b": "#/x"}},
                        "oneOf": [{"$ref": "#/x"}],
                    },
                ],
            }}}})
        );
    }

    #[test]
    fn moves_the_discriminator_in_nested_schemas() {
        let spec = json!({"components": {"schemas": {"A": {"type": "object", "properties": {
            "p": {
                "discriminator": {"propertyName": "kind"},
                "allOf": [{"type": "object"}, {"oneOf": [{"$ref": "#/x"}]}],
            }
        }}}}});

        let cleaned = apply(spec);

        assert_eq!(
            cleaned.pointer("/components/schemas/A/properties/p"),
            Some(&json!({"allOf": [
                {"type": "object"},
                {"discriminator": {"propertyName": "kind"}, "oneOf": [{"$ref": "#/x"}]},
            ]}))
        );
    }

    #[test]
    fn leaves_schemas_that_must_not_change() {
        let must_not_change = [
            // no oneOf member
            json!({"discriminator": {"propertyName": "k"}, "allOf": [{"$ref": "#/x"}]}),
            json!({"discriminator": {"propertyName": "k"}, "allOf": [{"oneOf": []}]}),
            // the oneOf member has more than the oneOf
            json!({"discriminator": {"propertyName": "k"},
                "allOf": [{"type": "object", "oneOf": [{"$ref": "#/x"}]}]}),
            // more than one oneOf member, so it is unclear which one is meant
            json!({"discriminator": {"propertyName": "k"},
                "allOf": [{"oneOf": [{"$ref": "#/x"}]}, {"oneOf": [{"$ref": "#/y"}]}]}),
            // the member has a discriminator already
            json!({"discriminator": {"propertyName": "k"},
                "allOf": [{"discriminator": {"propertyName": "j"}, "oneOf": [{"$ref": "#/x"}]}]}),
            // the outer schema is a union itself
            json!({"discriminator": {"propertyName": "k"}, "oneOf": [{"$ref": "#/x"}],
                "allOf": [{"oneOf": [{"$ref": "#/y"}]}]}),
            json!({"discriminator": {"propertyName": "k"}, "anyOf": [{"$ref": "#/x"}],
                "allOf": [{"oneOf": [{"$ref": "#/y"}]}]}),
            // no discriminator
            json!({"allOf": [{"oneOf": [{"$ref": "#/x"}]}]}),
            // a property that is called discriminator
            json!({"properties": {"discriminator": {"type": "string"}},
                "allOf": [{"oneOf": [{"$ref": "#/x"}]}]}),
        ];

        for schema in must_not_change {
            assert_eq!(apply(schema.clone()), schema);
        }
    }
}
