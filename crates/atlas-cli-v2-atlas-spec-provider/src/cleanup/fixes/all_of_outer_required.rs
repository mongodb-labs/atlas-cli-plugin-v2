use std::mem;

use openapiv3::AnySchema;
use serde_json::{Map, Value};

use super::object_rest::object_all_of_rest;
use crate::cleanup::{Fix, pointer::pointers};

/// Moves the outer `required` of an `allOf` schema into its inline object member.
///
/// The Java inheritance pattern is written as an `allOf` of a `$ref` and an inline
/// object, with `required` on the outer schema. `openapiv3` cannot combine a
/// `required` with an `allOf` and falls back to `SchemaKind::Any`. A member of an
/// `allOf` can require properties that other members define, so moving the list
/// into the inline member means the same thing:
///
/// ```yaml
/// type: object                  type: object
/// required: [a, b]              allOf:
/// allOf:                          - B
///   - B                           - type: object
///   - type: object                  required: [a, b]
///     properties: { ... }           properties: { ... }
/// ```
///
/// Only acts when the schema has nothing else next to `type`, `allOf` and
/// `required`, and the `allOf` has exactly one inline `type: object` member without a
/// `required` of its own. Run it before `AllOfRedundantType`, which removes the
/// outer `type` once `required` is gone.
pub struct AllOfOuterRequired;

impl Fix for AllOfOuterRequired {
    fn name(&self) -> &'static str {
        "allOf with outer required"
    }

    fn apply(&self, spec: &mut Value) {
        for pointer in pointers(spec, |schema| schema.contains_key("allOf")) {
            if let Some(Value::Object(schema)) = spec.pointer_mut(&pointer)
                && has_outer_required(schema)
            {
                move_required_into_inline_member(schema);
            }
        }
    }
}

/// An object whose only content is `type: object`, an `allOf` and a `required`.
fn has_outer_required(schema: &Map<String, Value>) -> bool {
    object_all_of_rest(schema).is_some_and(|mut rest| {
        let has_required = !mem::take(&mut rest.required).is_empty();
        has_required && rest == AnySchema::default()
    })
}

fn move_required_into_inline_member(schema: &mut Map<String, Value>) {
    let Some(required) = schema.get("required").cloned() else {
        return;
    };
    let Some(member) = inline_object_member(schema) else {
        return;
    };
    member.insert("required".to_owned(), required);
    schema.remove("required");
}

/// The only member of the `allOf` that is an inline `type: object` schema, if it has
/// no `required` of its own. Members of other kinds, such as a `$ref` or a `oneOf`,
/// are not counted.
fn inline_object_member(schema: &mut Map<String, Value>) -> Option<&mut Map<String, Value>> {
    let mut objects = schema
        .get_mut("allOf")?
        .as_array_mut()?
        .iter_mut()
        .filter_map(Value::as_object_mut)
        .filter(|member| member.get("type").and_then(Value::as_str) == Some("object"))
        .filter(|member| !member.contains_key("$ref"));
    let member = objects.next()?;
    let is_only_one = objects.next().is_none();
    (is_only_one && !member.contains_key("required")).then_some(member)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn apply(mut spec: Value) -> Value {
        AllOfOuterRequired.apply(&mut spec);
        spec
    }

    #[test]
    fn moves_required_into_the_inline_member_and_keeps_every_other_key() {
        let spec = json!({"components": {"schemas": {"A": {
            "type": "object",
            "description": "d",
            "required": ["a", "b"],
            "allOf": [
                {"$ref": "#/components/schemas/B"},
                {"type": "object", "properties": {"a": {"type": "string"}}},
            ],
        }}}});

        assert_eq!(
            apply(spec),
            json!({"components": {"schemas": {"A": {
                "type": "object",
                "description": "d",
                "allOf": [
                    {"$ref": "#/components/schemas/B"},
                    {
                        "type": "object",
                        "required": ["a", "b"],
                        "properties": {"a": {"type": "string"}},
                    },
                ],
            }}}})
        );
    }

    #[test]
    fn moves_required_in_nested_schemas() {
        let spec = json!({"paths": {"/a": {"get": {"responses": {"200": {"content": {
            "application/json": {"schema": {"properties": {"p": {
                "type": "object",
                "required": ["a"],
                "allOf": [{"$ref": "#/x"}, {"type": "object"}],
            }}}}
        }}}}}}});

        let cleaned = apply(spec);

        assert_eq!(
            cleaned.pointer(
                "/paths/~1a/get/responses/200/content/application~1json/schema/properties/p"
            ),
            Some(&json!({
                "type": "object",
                "allOf": [{"$ref": "#/x"}, {"type": "object", "required": ["a"]}],
            }))
        );
    }

    #[test]
    fn ignores_members_that_are_not_objects_when_it_looks_for_the_inline_member() {
        let spec = json!({"x": {
            "type": "object",
            "required": ["a"],
            "allOf": [
                {"$ref": "#/x"},
                {"type": "object", "properties": {"a": {}}},
                {"oneOf": [{"$ref": "#/y"}]},
            ],
        }});

        let cleaned = apply(spec);

        assert_eq!(
            cleaned,
            json!({"x": {
                "type": "object",
                "allOf": [
                    {"$ref": "#/x"},
                    {"type": "object", "required": ["a"], "properties": {"a": {}}},
                    {"oneOf": [{"$ref": "#/y"}]},
                ],
            }})
        );
    }

    #[test]
    fn leaves_schemas_that_must_not_change() {
        let inline = json!({"type": "object", "properties": {"a": {}}});
        let must_not_change = [
            // no outer required
            json!({"type": "object", "allOf": [{"$ref": "#/x"}, inline]}),
            // empty outer required
            json!({"type": "object", "required": [], "allOf": [{"$ref": "#/x"}, inline]}),
            // the inline member has a required of its own
            json!({"type": "object", "required": ["a"], "allOf": [
                {"$ref": "#/x"}, {"type": "object", "required": ["b"]}]}),
            // no inline member
            json!({"type": "object", "required": ["a"], "allOf": [{"$ref": "#/x"}]}),
            // two inline members
            json!({"type": "object", "required": ["a"], "allOf": [inline, inline]}),
            // the inline member is not an object
            json!({"type": "object", "required": ["a"], "allOf": [
                {"$ref": "#/x"}, {"type": "string"}]}),
            // content of its own, next to the allOf
            json!({"type": "object", "required": ["a"], "properties": {"a": {}},
                "allOf": [{"$ref": "#/x"}, inline]}),
            json!({"type": "object", "required": ["a"], "oneOf": [{"$ref": "#/y"}],
                "allOf": [{"$ref": "#/x"}, inline]}),
            // not an object
            json!({"type": "string", "required": ["a"], "allOf": [{"$ref": "#/x"}, inline]}),
            json!({"required": ["a"], "allOf": [{"$ref": "#/x"}, inline]}),
            // properties that are called required, allOf and type
            json!({"properties": {"required": {"type": "string"}, "allOf": {"type": "string"}}}),
        ];

        for schema in must_not_change {
            assert_eq!(apply(schema.clone()), schema);
        }
    }
}
