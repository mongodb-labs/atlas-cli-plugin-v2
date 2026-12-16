use openapiv3::{AnySchema, Schema, SchemaKind};
use serde_json::{Map, Value};

/// Parses `schema` with `openapiv3` and returns its content if it is a
/// `SchemaKind::Any`, the fallback for schemas that fit no other kind.
pub fn any_schema(schema: &Map<String, Value>) -> Option<AnySchema> {
    match serde_json::from_value(Value::Object(schema.clone())) {
        Ok(Schema {
            schema_kind: SchemaKind::Any(any),
            ..
        }) => Some(any),
        _ => None,
    }
}
