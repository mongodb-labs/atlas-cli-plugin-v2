use std::mem;

use openapiv3::AnySchema;
use serde_json::{Map, Value, json};

use super::object_rest::object_all_of_rest;
use crate::cleanup::{Fix, pointer::pointers};

/// Handles the outer `required` of a schema that is an `allOf` of a single `$ref`.
///
/// `openapiv3` cannot combine a `required` with an `allOf` and falls back to
/// `SchemaKind::Any`. There is no inline member to move the list into, so:
///
/// - if the referenced schema already requires every name, the outer `required` is
///   redundant and is removed;
/// - otherwise the outer `required` becomes a member of its own,
///   `{type: object, required: [...]}`, which means the same thing:
///
/// ```yaml
/// type: object              type: object
/// required: [b]             allOf: [B]        # the base requires every name
/// allOf: [B]
///
/// type: object              type: object
/// required: [a, b]          allOf:
/// allOf: [B]                  - B
///                             - type: object
///                               required: [a, b]
/// ```
///
/// Only acts when `type: object`, the `allOf` and a non-empty `required` are the only
/// content of the schema, and the `allOf` has exactly one member, a `$ref`. Run it
/// before `AllOfRedundantType`, which removes the outer `type` once `required` is
/// gone.
pub struct AllOfRefRequired;

impl Fix for AllOfRefRequired {
    fn name(&self) -> &'static str {
        "allOf of a single $ref with outer required"
    }

    fn apply(&self, spec: &mut Value) {
        for pointer in pointers(spec, |schema| schema.contains_key("allOf")) {
            let Some(Value::Object(schema)) = spec.pointer(&pointer) else {
                continue;
            };
            if !has_ref_only_with_required(schema) {
                continue;
            }
            let is_redundant = base_requires_all(spec, schema);

            if let Some(Value::Object(schema)) = spec.pointer_mut(&pointer) {
                replace_required(schema, is_redundant);
            }
        }
    }
}

/// An object whose only content is `type: object`, an `allOf` of a single `$ref`
/// and a `required`.
fn has_ref_only_with_required(schema: &Map<String, Value>) -> bool {
    let has_required_only = object_all_of_rest(schema).is_some_and(|mut rest| {
        let has_required = !mem::take(&mut rest.required).is_empty();
        has_required && rest == AnySchema::default()
    });
    has_required_only && reference(schema).is_some()
}

/// The `$ref` of the only member of the `allOf`.
fn reference(schema: &Map<String, Value>) -> Option<&str> {
    let [member] = schema.get("allOf")?.as_array()?.as_slice() else {
        return None;
    };
    let object = member.as_object()?;
    if object.len() != 1 {
        return None;
    }
    object.get("$ref")?.as_str()
}

/// Whether the referenced schema lists every name of the outer `required`.
fn base_requires_all(spec: &Value, schema: &Map<String, Value>) -> bool {
    let base = reference(schema)
        .and_then(|reference| reference.strip_prefix('#'))
        .and_then(|pointer| spec.pointer(pointer))
        .and_then(|base| base.get("required"))
        .and_then(Value::as_array);
    let required = schema.get("required").and_then(Value::as_array);

    match (base, required) {
        (Some(base), Some(required)) => required.iter().all(|name| base.contains(name)),
        _ => false,
    }
}

fn replace_required(schema: &mut Map<String, Value>, is_redundant: bool) {
    let Some(required) = schema.remove("required") else {
        return;
    };
    if is_redundant {
        return;
    }
    if let Some(Value::Array(members)) = schema.get_mut("allOf") {
        members.push(json!({"type": "object", "required": required}));
    }
}

#[cfg(test)]
mod tests {
    use openapiv3::{Schema, SchemaKind};

    use super::*;
    use crate::cleanup::fixes::AllOfRedundantType;

    fn apply(mut spec: Value) -> Value {
        AllOfRefRequired.apply(&mut spec);
        spec
    }

    fn spec_with(base: Value) -> Value {
        json!({"components": {"schemas": {
            "Base": base,
            "A": {
                "type": "object",
                "description": "d",
                "required": ["a", "b"],
                "allOf": [{"$ref": "#/components/schemas/Base"}],
            },
        }}})
    }

    #[test]
    fn removes_required_when_the_base_requires_every_name() {
        for base_required in [json!(["a", "b"]), json!(["b", "c", "a"])] {
            let spec = spec_with(json!({"type": "object", "required": base_required}));

            let cleaned = apply(spec);

            assert_eq!(
                cleaned["components"]["schemas"]["A"],
                json!({
                    "type": "object",
                    "description": "d",
                    "allOf": [{"$ref": "#/components/schemas/Base"}],
                })
            );
        }
    }

    #[test]
    fn adds_a_member_when_the_base_does_not_require_every_name() {
        let must_add_member = [
            json!({"type": "object", "required": ["a"]}),
            json!({"type": "object", "required": []}),
            json!({"type": "object"}),
        ];

        for base in must_add_member {
            let cleaned = apply(spec_with(base));

            assert_eq!(
                cleaned["components"]["schemas"]["A"],
                json!({
                    "type": "object",
                    "description": "d",
                    "allOf": [
                        {"$ref": "#/components/schemas/Base"},
                        {"type": "object", "required": ["a", "b"]},
                    ],
                })
            );
        }
    }

    #[test]
    fn adds_a_member_when_the_reference_cannot_be_resolved() {
        let spec = json!({"components": {"schemas": {"A": {
            "type": "object",
            "required": ["a"],
            "allOf": [{"$ref": "other.yaml#/Base"}],
        }}}});

        let cleaned = apply(spec);

        assert_eq!(
            cleaned["components"]["schemas"]["A"]["allOf"],
            json!([{"$ref": "other.yaml#/Base"}, {"type": "object", "required": ["a"]}])
        );
    }

    #[test]
    fn both_outcomes_are_no_longer_parsed_as_any_once_the_type_is_removed() {
        let dropped = spec_with(json!({"type": "object", "required": ["a", "b"]}));
        let added = spec_with(json!({"type": "object"}));

        for mut spec in [dropped, added] {
            AllOfRefRequired.apply(&mut spec);
            AllOfRedundantType.apply(&mut spec);

            let schema: Schema =
                serde_json::from_value(spec["components"]["schemas"]["A"].clone()).unwrap();
            assert!(matches!(schema.schema_kind, SchemaKind::AllOf { .. }));
        }
    }

    #[test]
    fn leaves_schemas_that_must_not_change() {
        let must_not_change = [
            // no outer required, or an empty one
            json!({"type": "object", "allOf": [{"$ref": "#/x"}]}),
            json!({"type": "object", "required": [], "allOf": [{"$ref": "#/x"}]}),
            // more than one member
            json!({"type": "object", "required": ["a"], "allOf": [{"$ref": "#/x"}, {"$ref": "#/y"}]}),
            // the member is inline, which AllOfOuterRequired handles
            json!({"type": "object", "required": ["a"], "allOf": [{"type": "object"}]}),
            // the member has more than a $ref
            json!({"type": "object", "required": ["a"], "allOf": [{"$ref": "#/x", "nullable": true}]}),
            // content of its own, next to the allOf
            json!({"type": "object", "required": ["a"], "properties": {"a": {}},
                "allOf": [{"$ref": "#/x"}]}),
            json!({"type": "object", "required": ["a"], "oneOf": [{"$ref": "#/y"}],
                "allOf": [{"$ref": "#/x"}]}),
            // not an object
            json!({"type": "string", "required": ["a"], "allOf": [{"$ref": "#/x"}]}),
            json!({"required": ["a"], "allOf": [{"$ref": "#/x"}]}),
        ];

        for schema in must_not_change {
            let spec = json!({"components": {"schemas": {"A": schema}}});
            assert_eq!(apply(spec.clone()), spec);
        }
    }
}
