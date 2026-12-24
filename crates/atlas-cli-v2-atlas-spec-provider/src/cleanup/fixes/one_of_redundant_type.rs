use openapiv3::AnySchema;
use serde_json::{Map, Value};

use super::object_rest::object_one_of_rest;
use crate::cleanup::{Fix, pointer::pointers};

/// Removes `type: object` from a schema that also has a `oneOf`.
///
/// `openapiv3` cannot combine a `type` with a `oneOf` and falls back to
/// `SchemaKind::Any`. The outer `type` adds nothing: the members of the `oneOf`
/// say what the value is, and for a `oneOf` of string enums `type: object` is even
/// wrong.
///
/// ```yaml
/// type: object       oneOf: [A, B]
/// oneOf: [A, B]
/// ```
///
/// A schema with anything else next to the `oneOf`, such as `properties` or
/// `required`, is left alone.
pub struct OneOfRedundantType;

impl Fix for OneOfRedundantType {
    fn name(&self) -> &'static str {
        "oneOf with redundant type: object"
    }

    fn apply(&self, spec: &mut Value) {
        for pointer in pointers(spec, |schema| schema.contains_key("oneOf")) {
            if let Some(Value::Object(schema)) = spec.pointer_mut(&pointer)
                && has_redundant_type(schema)
            {
                schema.remove("type");
            }
        }
    }
}

/// An object whose only content is `type: object` and a `oneOf`. Everything else
/// stays untouched, so removing `type` drops nothing.
fn has_redundant_type(schema: &Map<String, Value>) -> bool {
    object_one_of_rest(schema).is_some_and(|rest| rest == AnySchema::default())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn apply(mut spec: Value) -> Value {
        OneOfRedundantType.apply(&mut spec);
        spec
    }

    #[test]
    fn removes_type_and_keeps_every_other_key() {
        let spec = json!({"components": {"schemas": {"A": {
            "type": "object",
            "description": "d",
            "readOnly": true,
            "oneOf": [{"type": "string", "enum": ["a"]}, {"$ref": "#/components/schemas/B"}],
        }}}});

        assert_eq!(
            apply(spec),
            json!({"components": {"schemas": {"A": {
                "description": "d",
                "readOnly": true,
                "oneOf": [{"type": "string", "enum": ["a"]}, {"$ref": "#/components/schemas/B"}],
            }}}})
        );
    }

    #[test]
    fn removes_type_from_nested_schemas() {
        let spec = json!({"components": {"schemas": {"A": {
            "type": "object",
            "allOf": [{"$ref": "#/x"}, {"type": "object", "properties": {"p": {
                "type": "object",
                "oneOf": [{"type": "string", "enum": ["a"]}],
            }}}],
        }}}});

        let cleaned = apply(spec);

        assert_eq!(
            cleaned.pointer("/components/schemas/A/allOf/1/properties/p"),
            Some(&json!({"oneOf": [{"type": "string", "enum": ["a"]}]}))
        );
    }

    #[test]
    fn leaves_schemas_that_must_not_change() {
        let must_not_change = [
            // no oneOf
            json!({"type": "object", "properties": {"a": {"type": "string"}}}),
            // empty oneOf
            json!({"type": "object", "oneOf": []}),
            // type other than object
            json!({"type": "string", "oneOf": [{"$ref": "#/x"}]}),
            // no type
            json!({"oneOf": [{"$ref": "#/x"}]}),
            // content of its own, next to the oneOf
            json!({"type": "object", "properties": {"a": {}}, "oneOf": [{"$ref": "#/x"}]}),
            json!({"type": "object", "required": ["a"], "oneOf": [{"$ref": "#/x"}]}),
            json!({"type": "object", "allOf": [{"$ref": "#/y"}], "oneOf": [{"$ref": "#/x"}]}),
            json!({"type": "object", "pattern": "p", "oneOf": [{"$ref": "#/x"}]}),
            // properties that are called oneOf and type
            json!({"type": "object", "properties": {"oneOf": {"type": "string"}}}),
            json!({"properties": {"type": {"type": "string"}, "oneOf": {"type": "string"}}}),
        ];

        for schema in must_not_change {
            assert_eq!(apply(schema.clone()), schema);
        }
    }
}
