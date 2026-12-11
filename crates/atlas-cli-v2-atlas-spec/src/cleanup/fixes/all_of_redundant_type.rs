use std::mem;

use openapiv3::{AnySchema, Schema, SchemaKind};
use serde_json::{Map, Value};

use crate::cleanup::{Fix, pointer::pointers};

/// Removes `type: object` from a schema that also has an `allOf`.
///
/// The Java inheritance pattern is written as an `allOf` of a `$ref` and an
/// inline object, with `type: object` repeated on the outer schema. `openapiv3`
/// cannot combine a `type` with an `allOf` and falls back to `SchemaKind::Any`.
/// The outer `type` adds nothing, because every `allOf` member is an object.
///
/// A schema with anything else next to the `allOf`, such as `properties` or
/// `required`, is left alone.
pub struct AllOfRedundantType;

impl Fix for AllOfRedundantType {
    fn name(&self) -> &'static str {
        "allOf with redundant type: object"
    }

    fn apply(&self, spec: &mut Value) {
        for pointer in pointers(spec, "$..[?@.allOf]") {
            if let Some(Value::Object(schema)) = spec.pointer_mut(&pointer)
                && has_redundant_type(schema)
            {
                schema.remove("type");
            }
        }
    }
}

/// A schema that `openapiv3` parses as `Any`, whose only content is `type: object`
/// and an `allOf`. Everything else stays untouched, so removing `type` drops nothing.
fn has_redundant_type(schema: &Map<String, Value>) -> bool {
    let Ok(Schema {
        schema_kind: SchemaKind::Any(mut any),
        ..
    }) = serde_json::from_value(Value::Object(schema.clone()))
    else {
        return false;
    };

    // `take` moves a field out of `any` and leaves its default (`None` or an empty
    // `Vec`) behind. After taking `typ` and `all_of`, the only way `any` can still
    // equal `AnySchema::default()` is when every other field was empty to begin with.
    let is_object = any.typ.take().as_deref() == Some("object");
    let has_all_of = !mem::take(&mut any.all_of).is_empty();
    is_object && has_all_of && any == AnySchema::default()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn apply(mut spec: Value) -> Value {
        AllOfRedundantType.apply(&mut spec);
        spec
    }

    #[test]
    fn removes_type_and_keeps_every_other_key() {
        let spec = json!({"components": {"schemas": {"A": {
            "type": "object",
            "description": "d",
            "nullable": true,
            "allOf": [{"$ref": "#/components/schemas/B"}, {"type": "object"}],
        }}}});

        assert_eq!(
            apply(spec),
            json!({"components": {"schemas": {"A": {
                "description": "d",
                "nullable": true,
                "allOf": [{"$ref": "#/components/schemas/B"}, {"type": "object"}],
            }}}})
        );
    }

    #[test]
    fn removes_type_from_nested_schemas() {
        let spec = json!({"paths": {"/a": {"get": {"responses": {"200": {"content": {
            "application/json": {"schema": {"properties": {"p": {
                "type": "object",
                "allOf": [{"$ref": "#/components/schemas/B"}],
            }}}}
        }}}}}}});

        let cleaned = apply(spec);

        assert_eq!(
            cleaned.pointer(
                "/paths/~1a/get/responses/200/content/application~1json/schema/properties/p"
            ),
            Some(&json!({"allOf": [{"$ref": "#/components/schemas/B"}]}))
        );
    }

    #[test]
    fn leaves_schemas_that_must_not_change() {
        let must_not_change = [
            // no allOf
            json!({"type": "object", "properties": {"a": {"type": "string"}}}),
            // type other than object
            json!({"type": "string", "allOf": [{"$ref": "#/x"}]}),
            // no type
            json!({"allOf": [{"$ref": "#/x"}]}),
            // content of its own, next to the allOf
            json!({"type": "object", "required": ["a"], "allOf": [{"$ref": "#/x"}]}),
            json!({"type": "object", "oneOf": [{"$ref": "#/y"}], "allOf": [{"$ref": "#/x"}]}),
            json!({"type": "object", "description": "d", "pattern": "p", "allOf": [{"$ref": "#/x"}]}),
            json!({"type": "object", "properties": {"a": {}}, "allOf": [{"$ref": "#/x"}]}),
            json!({"type": "object", "additionalProperties": true, "allOf": [{"$ref": "#/x"}]}),
            json!({"type": "object", "minProperties": 1, "allOf": [{"$ref": "#/x"}]}),
            json!({"type": "object", "maxProperties": 1, "allOf": [{"$ref": "#/x"}]}),
            // a property that is called allOf and a property that is called type
            json!({"type": "object", "properties": {"allOf": {"type": "string"}}}),
            json!({"properties": {"type": {"type": "string"}, "allOf": {"type": "string"}}}),
        ];

        for schema in must_not_change {
            assert_eq!(apply(schema.clone()), schema);
        }
    }
}
