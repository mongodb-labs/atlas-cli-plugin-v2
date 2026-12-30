use std::mem;

use openapiv3::AnySchema;
use serde_json::{Map, Value, json};

use super::object_rest::object_all_of_rest;
use crate::cleanup::{Fix, pointer::pointers};

/// Moves a `oneOf` next to an `allOf` into a member of the `allOf`.
///
/// A base class that extends another class and also lists its own subtypes has
/// both an `allOf` and a `oneOf`. `openapiv3` cannot hold them together and falls
/// back to `SchemaKind::Any`. A `oneOf` as the last member of the `allOf` means the
/// same thing:
///
/// ```yaml
/// allOf: [A, B]            allOf:
/// oneOf: [C, D]              - A
///                            - B
///                            - oneOf: [C, D]
/// ```
///
/// Only acts when `type: object`, a non-empty `allOf` and a non-empty `oneOf` are
/// present, with an optional `required`, and nothing else is set. A `discriminator`
/// stays on the outer schema. Run it before `AllOfOuterRequired`, which then moves
/// the `required`.
pub struct AllOfOneOf;

impl Fix for AllOfOneOf {
    fn name(&self) -> &'static str {
        "oneOf next to allOf"
    }

    fn apply(&self, spec: &mut Value) {
        for pointer in pointers(spec, |schema| {
            schema.contains_key("allOf") && schema.contains_key("oneOf")
        }) {
            if let Some(Value::Object(schema)) = spec.pointer_mut(&pointer)
                && has_one_of_next_to_all_of(schema)
            {
                move_one_of_into_all_of(schema);
            }
        }
    }
}

/// An object whose only content is `type: object`, an `allOf`, a `oneOf` and
/// optionally `required`.
fn has_one_of_next_to_all_of(schema: &Map<String, Value>) -> bool {
    object_all_of_rest(schema).is_some_and(|mut rest| {
        let has_one_of = !mem::take(&mut rest.one_of).is_empty();
        rest.required.clear();
        has_one_of && rest == AnySchema::default()
    })
}

fn move_one_of_into_all_of(schema: &mut Map<String, Value>) {
    let Some(one_of) = schema.remove("oneOf") else {
        return;
    };
    if let Some(Value::Array(members)) = schema.get_mut("allOf") {
        members.push(json!({"oneOf": one_of}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(mut spec: Value) -> Value {
        AllOfOneOf.apply(&mut spec);
        spec
    }

    #[test]
    fn moves_the_one_of_into_a_last_all_of_member_and_keeps_every_other_key() {
        let spec = json!({"x": {
            "type": "object",
            "required": ["a"],
            "description": "d",
            "discriminator": {"propertyName": "kind"},
            "allOf": [{"$ref": "#/a"}, {"type": "object"}],
            "oneOf": [{"$ref": "#/c"}, {"$ref": "#/d"}],
        }});

        assert_eq!(
            apply(spec),
            json!({"x": {
                "type": "object",
                "required": ["a"],
                "description": "d",
                "discriminator": {"propertyName": "kind"},
                "allOf": [
                    {"$ref": "#/a"},
                    {"type": "object"},
                    {"oneOf": [{"$ref": "#/c"}, {"$ref": "#/d"}]},
                ],
            }})
        );
    }

    #[test]
    fn moves_the_one_of_in_nested_schemas() {
        let spec = json!({"x": {"properties": {"p": {
            "type": "object",
            "allOf": [{"$ref": "#/a"}],
            "oneOf": [{"$ref": "#/c"}],
        }}}});

        let cleaned = apply(spec);

        assert_eq!(
            cleaned.pointer("/x/properties/p"),
            Some(&json!({
                "type": "object",
                "allOf": [{"$ref": "#/a"}, {"oneOf": [{"$ref": "#/c"}]}],
            }))
        );
    }

    #[test]
    fn leaves_schemas_that_must_not_change() {
        let must_not_change = [
            // no allOf, or an empty one
            json!({"type": "object", "oneOf": [{"$ref": "#/c"}]}),
            json!({"type": "object", "allOf": [], "oneOf": [{"$ref": "#/c"}]}),
            // no oneOf, or an empty one
            json!({"type": "object", "allOf": [{"$ref": "#/a"}]}),
            json!({"type": "object", "allOf": [{"$ref": "#/a"}], "oneOf": []}),
            // type other than object, or no type
            json!({"type": "string", "allOf": [{"$ref": "#/a"}], "oneOf": [{"$ref": "#/c"}]}),
            json!({"allOf": [{"$ref": "#/a"}], "oneOf": [{"$ref": "#/c"}]}),
            // content of its own, next to the allOf and the oneOf
            json!({"type": "object", "properties": {"a": {}}, "allOf": [{"$ref": "#/a"}],
                "oneOf": [{"$ref": "#/c"}]}),
            json!({"type": "object", "anyOf": [{"$ref": "#/e"}], "allOf": [{"$ref": "#/a"}],
                "oneOf": [{"$ref": "#/c"}]}),
            // properties that are called allOf and oneOf
            json!({"type": "object", "properties": {"allOf": {"type": "string"},
                "oneOf": {"type": "string"}}}),
        ];

        for schema in must_not_change {
            let spec = json!({"x": schema});
            assert_eq!(apply(spec.clone()), spec);
        }
    }
}
