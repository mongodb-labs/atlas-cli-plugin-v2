use std::mem;

use openapiv3::{AnySchema, ReferenceOr, Schema, SchemaKind};
use serde_json::{Map, Value};

/// Parses `schema` as an object with an `allOf` and returns everything else in it.
///
/// See [`object_rest`].
pub fn object_all_of_rest(schema: &Map<String, Value>) -> Option<AnySchema> {
    object_rest(schema, |any| mem::take(&mut any.all_of))
}

/// Parses `schema` as an object with a `oneOf` and returns everything else in it.
///
/// See [`object_rest`].
pub fn object_one_of_rest(schema: &Map<String, Value>) -> Option<AnySchema> {
    object_rest(schema, |any| mem::take(&mut any.one_of))
}

/// Parses `schema` as `SchemaKind::Any` with `type: object` and a non-empty list of
/// members, and returns everything else in it.
///
/// `take_members` takes the member list (`allOf` or `oneOf`) out of the schema.
/// Returns `None` if `openapiv3` parses the schema as anything else. `type` and the
/// member list are taken out of the result, so callers can check that nothing else
/// is set, or look at one more field.
fn object_rest(
    schema: &Map<String, Value>,
    take_members: fn(&mut AnySchema) -> Vec<ReferenceOr<Schema>>,
) -> Option<AnySchema> {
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
    let has_members = !take_members(&mut any).is_empty();
    (is_object && has_members).then_some(any)
}
