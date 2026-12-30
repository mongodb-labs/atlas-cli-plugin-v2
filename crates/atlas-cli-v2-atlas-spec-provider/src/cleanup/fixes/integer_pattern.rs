use openapiv3::AnySchema;
use serde_json::{Map, Value};

use super::any_schema::any_schema;
use crate::cleanup::{
    Fix,
    pointer::{is_integer, pointers},
};

/// Removes `pattern` from an integer schema.
///
/// In JSON Schema `pattern` only applies to strings, so on an integer it validates
/// nothing. `openapiv3` has no `pattern` on integer schemas and falls back to
/// `SchemaKind::Any`.
///
/// ```yaml
/// type: integer      type: integer
/// format: int64      format: int64
/// pattern: "..."
/// ```
///
/// Only acts when `type: integer`, `pattern` and an optional `format` are the only
/// content of the schema, so nothing else is dropped.
pub struct IntegerPattern;

impl Fix for IntegerPattern {
    fn name(&self) -> &'static str {
        "integer with pattern"
    }

    fn apply(&self, spec: &mut Value) {
        for pointer in pointers(spec, |schema| {
            is_integer(schema) && schema.contains_key("pattern")
        }) {
            if let Some(Value::Object(schema)) = spec.pointer_mut(&pointer)
                && has_pattern_only(schema)
            {
                schema.remove("pattern");
            }
        }
    }
}

/// An integer whose only content is `pattern` and an optional `format`.
fn has_pattern_only(schema: &Map<String, Value>) -> bool {
    let Some(mut any) = any_schema(schema) else {
        return false;
    };

    let is_integer = any.typ.take().as_deref() == Some("integer");
    let has_pattern = any.pattern.take().is_some();
    any.format = None;
    is_integer && has_pattern && any == AnySchema::default()
}

#[cfg(test)]
mod tests {
    use openapiv3::{Schema, SchemaKind, Type};
    use serde_json::json;

    use super::*;

    fn apply(mut spec: Value) -> Value {
        IntegerPattern.apply(&mut spec);
        spec
    }

    #[test]
    fn removes_pattern_and_keeps_every_other_key() {
        let spec = json!({"x": {
            "type": "integer",
            "format": "int64",
            "description": "d",
            "pattern": "1199145600",
        }});

        assert_eq!(
            apply(spec),
            json!({"x": {"type": "integer", "format": "int64", "description": "d"}})
        );
    }

    #[test]
    fn removes_pattern_in_nested_schemas() {
        let spec = json!({"paths": {"/a": {"get": {"parameters": [
            {"name": "p", "in": "query", "schema": {"type": "integer", "pattern": "1"}}
        ]}}}});

        let cleaned = apply(spec);

        assert_eq!(
            cleaned.pointer("/paths/~1a/get/parameters/0/schema"),
            Some(&json!({"type": "integer"}))
        );
    }

    #[test]
    fn result_is_no_longer_parsed_as_any() {
        let cleaned = apply(json!({"x": {"type": "integer", "format": "int64", "pattern": "1"}}));

        let schema: Schema = serde_json::from_value(cleaned["x"].clone()).unwrap();

        assert!(matches!(
            schema.schema_kind,
            SchemaKind::Type(Type::Integer(_))
        ));
    }

    #[test]
    fn leaves_schemas_that_must_not_change() {
        let must_not_change = [
            // a string pattern is meaningful
            json!({"x": {"type": "string", "pattern": "^a$"}}),
            // other types
            json!({"x": {"type": "number", "pattern": "1"}}),
            json!({"x": {"pattern": "1"}}),
            // no pattern
            json!({"x": {"type": "integer", "format": "int64"}}),
            // content of its own, next to the pattern
            json!({"x": {"type": "integer", "pattern": "1", "minimum": 1}}),
            json!({"x": {"type": "integer", "pattern": "1", "maxProperties": 1}}),
            // properties that are called type and pattern
            json!({"x": {"properties": {"type": {"type": "string"}, "pattern": {"type": "string"}}}}),
        ];

        for spec in must_not_change {
            assert_eq!(apply(spec.clone()), spec);
        }
    }
}
