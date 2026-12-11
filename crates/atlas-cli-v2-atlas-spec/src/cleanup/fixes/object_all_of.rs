use std::mem;

use openapiv3::{AnySchema, Schema, SchemaKind};
use serde_json::{Map, Value};

/// Parses `schema` as an object with an `allOf` and returns everything else in it.
///
/// Returns `None` unless `openapiv3` parses the schema as `SchemaKind::Any`, with
/// `type: object` and a non-empty `allOf`. Those two are taken out of the result,
/// so callers can check that nothing else is set, or look at one more field.
pub fn object_all_of_rest(schema: &Map<String, Value>) -> Option<AnySchema> {
    let Ok(Schema {
        schema_kind: SchemaKind::Any(mut any),
        ..
    }) = serde_json::from_value(Value::Object(schema.clone()))
    else {
        return None;
    };

    // `take` moves a field out of `any` and leaves its default (`None` or an empty
    // `Vec`) behind. Callers can then compare what is left with `AnySchema::default()`.
    let is_object = any.typ.take().as_deref() == Some("object");
    let has_all_of = !mem::take(&mut any.all_of).is_empty();
    (is_object && has_all_of).then_some(any)
}
