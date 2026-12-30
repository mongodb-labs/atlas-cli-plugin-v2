use openapiv3::AnySchema;
use serde_json::{Map, Value};

use super::any_schema::any_schema;
use crate::cleanup::{Fix, pointer::pointers};

const KEYWORDS: [&str; 2] = ["maxProperties", "minProperties"];

/// Removes `maxProperties` and `minProperties` from the string schema of a map's
/// values, when the map itself has the same limits.
///
/// The spec generator copies the limits of a string map onto its value type:
///
/// ```yaml
/// type: object                        type: object
/// maxProperties: 10                   maxProperties: 10
/// additionalProperties:               additionalProperties:
///   type: string                        type: string
///   maxProperties: 10   # the copy
/// ```
///
/// The keywords limit the number of keys of an object, so on a string they
/// validate nothing, and `openapiv3` falls back to `SchemaKind::Any` for them.
/// The map keeps the real limit, so nothing is lost.
///
/// Only acts when every limit on the string schema equals the same limit on the
/// map, and `type: string` and the limits are the only content of the string schema.
pub struct StringObjectKeywords;

impl Fix for StringObjectKeywords {
    fn name(&self) -> &'static str {
        "string with maxProperties or minProperties"
    }

    fn apply(&self, spec: &mut Value) {
        for pointer in pointers(spec, has_string_values) {
            if let Some(Value::Object(map)) = spec.pointer_mut(&pointer) {
                remove_copied_limits(map);
            }
        }
    }
}

fn remove_copied_limits(map: &mut Map<String, Value>) {
    let map_limits = KEYWORDS.map(|keyword| map.get(keyword).cloned());
    let Some(Value::Object(value_schema)) = map.get_mut("additionalProperties") else {
        return;
    };
    if is_copy_of(value_schema, &map_limits) {
        for keyword in KEYWORDS {
            value_schema.remove(keyword);
        }
    }
}

/// A string schema whose only content is limits that equal the limits of the map.
fn is_copy_of(value_schema: &Map<String, Value>, map_limits: &[Option<Value>; 2]) -> bool {
    let Some(mut any) = any_schema(value_schema) else {
        return false;
    };

    let is_string = any.typ.take().as_deref() == Some("string");
    let max = any.max_properties.take();
    let min = any.min_properties.take();
    let has_limit = max.is_some() || min.is_some();
    let is_copy = KEYWORDS.iter().zip(map_limits).all(|(keyword, limit)| {
        value_schema
            .get(*keyword)
            .is_none_or(|copy| Some(copy) == limit.as_ref())
    });
    is_string && has_limit && is_copy && any == AnySchema::default()
}

/// Whether the schema is a map with string values.
fn has_string_values(schema: &Map<String, Value>) -> bool {
    schema
        .get("additionalProperties")
        .and_then(|values| values.get("type"))
        .is_some_and(|kind| kind == "string")
}

#[cfg(test)]
mod tests {
    use openapiv3::{Schema, SchemaKind, Type};
    use serde_json::json;

    use super::*;

    fn apply(mut spec: Value) -> Value {
        StringObjectKeywords.apply(&mut spec);
        spec
    }

    #[test]
    fn removes_the_copied_limits_and_keeps_everything_else() {
        let spec = json!({"x": {
            "type": "object",
            "maxProperties": 1,
            "minProperties": 1,
            "additionalProperties": {
                "type": "string",
                "maxProperties": 1,
                "minProperties": 1,
                "writeOnly": true,
                "externalDocs": {"url": "https://example.com"},
            },
        }});

        assert_eq!(
            apply(spec),
            json!({"x": {
                "type": "object",
                "maxProperties": 1,
                "minProperties": 1,
                "additionalProperties": {
                    "type": "string",
                    "writeOnly": true,
                    "externalDocs": {"url": "https://example.com"},
                },
            }})
        );
    }

    #[test]
    fn handles_a_single_limit_in_a_nested_schema() {
        let spec = json!({"x": {"properties": {"p": {
            "type": "object",
            "maxProperties": 10,
            "additionalProperties": {"type": "string", "maxProperties": 10},
        }}}});

        let cleaned = apply(spec);

        assert_eq!(
            cleaned.pointer("/x/properties/p/additionalProperties"),
            Some(&json!({"type": "string"}))
        );
    }

    #[test]
    fn result_is_no_longer_parsed_as_any() {
        let cleaned = apply(json!({"x": {
            "type": "object",
            "maxProperties": 1,
            "additionalProperties": {"type": "string", "maxProperties": 1},
        }}));

        let schema: Schema =
            serde_json::from_value(cleaned["x"]["additionalProperties"].clone()).unwrap();

        assert!(matches!(
            schema.schema_kind,
            SchemaKind::Type(Type::String(_))
        ));
    }

    #[test]
    fn leaves_schemas_that_must_not_change() {
        let must_not_change = [
            // the map has different limits
            json!({"x": {"type": "object", "maxProperties": 2,
                "additionalProperties": {"type": "string", "maxProperties": 1}}}),
            // the map has no limit
            json!({"x": {"type": "object",
                "additionalProperties": {"type": "string", "maxProperties": 1}}}),
            // one limit is copied, the other is not
            json!({"x": {"type": "object", "maxProperties": 1,
                "additionalProperties": {"type": "string", "maxProperties": 1, "minProperties": 1}}}),
            // the value is not a string
            json!({"x": {"type": "object", "maxProperties": 1,
                "additionalProperties": {"type": "integer", "maxProperties": 1}}}),
            // content of its own
            json!({"x": {"type": "object", "maxProperties": 1,
                "additionalProperties": {"type": "string", "maxProperties": 1, "pattern": "p"}}}),
            // no limits to remove
            json!({"x": {"type": "object", "maxProperties": 1,
                "additionalProperties": {"type": "string"}}}),
            // additionalProperties is not a schema
            json!({"x": {"type": "object", "maxProperties": 1, "additionalProperties": true}}),
            // a property that is called additionalProperties
            json!({"x": {"properties": {"additionalProperties": {"type": "string", "maxProperties": 1}}}}),
        ];

        for spec in must_not_change {
            assert_eq!(apply(spec.clone()), spec);
        }
    }
}
