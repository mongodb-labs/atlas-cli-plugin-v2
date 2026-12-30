use std::mem;

use openapiv3::AnySchema;
use serde_json::{Map, Value, json};

use super::object_rest::object_one_of_rest;
use crate::cleanup::{Fix, pointer::pointers};

/// Keys that describe the object part of the schema.
const OBJECT_KEYS: [&str; 3] = ["type", "properties", "required"];

/// Moves the object part of a schema with a `oneOf` into its own `allOf` member.
///
/// Polymorphic base classes list their subtypes in a `oneOf` and also declare the
/// shared fields in `properties`. `openapiv3` cannot hold `properties` next to a
/// `oneOf` and falls back to `SchemaKind::Any`. The same meaning in `allOf` form is
/// an object member for the fields and a member for the `oneOf`:
///
/// ```yaml
/// type: object                    allOf:
/// required: [a]                     - type: object
/// properties: { a: ... }              required: [a]
/// oneOf: [...]                        properties: { a: ... }
///                                   - oneOf: [...]
/// ```
///
/// Only acts when `type: object`, `oneOf` and `properties` are present, with an
/// optional `required`, and nothing else is set. Keys that are not part of the
/// schema content, such as `discriminator` and `description`, stay on the outer
/// schema.
pub struct OneOfWithProperties;

impl Fix for OneOfWithProperties {
    fn name(&self) -> &'static str {
        "oneOf next to properties"
    }

    fn apply(&self, spec: &mut Value) {
        for pointer in pointers(spec, |schema| schema.contains_key("oneOf")) {
            if let Some(Value::Object(schema)) = spec.pointer_mut(&pointer)
                && has_properties_next_to_one_of(schema)
            {
                split_object_from_one_of(schema);
            }
        }
    }
}

/// An object whose only content is `type: object`, a `oneOf`, `properties` and
/// optionally `required`.
fn has_properties_next_to_one_of(schema: &Map<String, Value>) -> bool {
    object_one_of_rest(schema).is_some_and(|mut rest| {
        let has_properties = !mem::take(&mut rest.properties).is_empty();
        rest.required.clear();
        has_properties && rest == AnySchema::default()
    })
}

fn split_object_from_one_of(schema: &mut Map<String, Value>) {
    let Some(one_of) = schema.remove("oneOf") else {
        return;
    };
    let object: Map<String, Value> = OBJECT_KEYS
        .into_iter()
        .filter_map(|key| Some((key.to_owned(), schema.remove(key)?)))
        .collect();
    schema.insert("allOf".to_owned(), json!([object, {"oneOf": one_of}]));
}

#[cfg(test)]
mod tests {
    use openapiv3::{Schema, SchemaKind};

    use super::*;

    fn apply(mut spec: Value) -> Value {
        OneOfWithProperties.apply(&mut spec);
        spec
    }

    #[test]
    fn moves_the_object_part_into_an_all_of_member() {
        let spec = json!({"components": {"schemas": {"A": {
            "type": "object",
            "required": ["kind"],
            "properties": {"kind": {"type": "string"}},
            "oneOf": [{"$ref": "#/components/schemas/B"}, {"$ref": "#/components/schemas/C"}],
        }}}});

        assert_eq!(
            apply(spec),
            json!({"components": {"schemas": {"A": {"allOf": [
                {
                    "type": "object",
                    "required": ["kind"],
                    "properties": {"kind": {"type": "string"}},
                },
                {"oneOf": [{"$ref": "#/components/schemas/B"}, {"$ref": "#/components/schemas/C"}]},
            ]}}}})
        );
    }

    #[test]
    fn works_without_required() {
        let spec = json!({"components": {"schemas": {"A": {
            "type": "object",
            "properties": {"n": {"type": "integer"}},
            "oneOf": [{"$ref": "#/x"}],
        }}}});

        assert_eq!(
            apply(spec),
            json!({"components": {"schemas": {"A": {"allOf": [
                {"type": "object", "properties": {"n": {"type": "integer"}}},
                {"oneOf": [{"$ref": "#/x"}]},
            ]}}}})
        );
    }

    #[test]
    fn keeps_discriminator_and_metadata_on_the_outer_schema() {
        let spec = json!({"components": {"schemas": {"A": {
            "type": "object",
            "description": "d",
            "discriminator": {"propertyName": "kind"},
            "properties": {"kind": {"type": "string"}},
            "oneOf": [{"$ref": "#/x"}],
        }}}});

        let cleaned = apply(spec);

        let schema = &cleaned["components"]["schemas"]["A"];
        assert_eq!(schema["description"], "d");
        assert_eq!(schema["discriminator"], json!({"propertyName": "kind"}));
        assert_eq!(schema.as_object().unwrap().len(), 3);
    }

    #[test]
    fn result_is_no_longer_parsed_as_any() {
        let spec = json!({"components": {"schemas": {"A": {
            "type": "object",
            "required": ["kind"],
            "discriminator": {"propertyName": "kind"},
            "properties": {"kind": {"type": "string"}},
            "oneOf": [{"$ref": "#/x"}],
        }}}});

        let cleaned = apply(spec);

        let schema: Schema =
            serde_json::from_value(cleaned["components"]["schemas"]["A"].clone()).unwrap();
        assert!(matches!(schema.schema_kind, SchemaKind::AllOf { .. }));
    }

    #[test]
    fn moves_the_object_part_in_nested_schemas() {
        let spec = json!({"components": {"schemas": {"A": {"type": "object", "properties": {
            "p": {
                "type": "object",
                "properties": {"n": {"type": "integer"}},
                "oneOf": [{"$ref": "#/x"}],
            }
        }}}}});

        let cleaned = apply(spec);

        assert_eq!(
            cleaned.pointer("/components/schemas/A/properties/p"),
            Some(&json!({"allOf": [
                {"type": "object", "properties": {"n": {"type": "integer"}}},
                {"oneOf": [{"$ref": "#/x"}]},
            ]}))
        );
    }

    #[test]
    fn leaves_schemas_that_must_not_change() {
        let must_not_change = [
            // no properties
            json!({"type": "object", "oneOf": [{"$ref": "#/x"}]}),
            json!({"type": "object", "properties": {}, "oneOf": [{"$ref": "#/x"}]}),
            // required without properties
            json!({"type": "object", "required": ["a"], "oneOf": [{"$ref": "#/x"}]}),
            // no oneOf
            json!({"type": "object", "properties": {"a": {}}}),
            json!({"type": "object", "properties": {"a": {}}, "oneOf": []}),
            // type other than object, or no type
            json!({"type": "string", "properties": {"a": {}}, "oneOf": [{"$ref": "#/x"}]}),
            json!({"properties": {"a": {}}, "oneOf": [{"$ref": "#/x"}]}),
            // content of its own, next to the oneOf
            json!({"type": "object", "properties": {"a": {}}, "oneOf": [{"$ref": "#/x"}],
                "allOf": [{"$ref": "#/y"}]}),
            json!({"type": "object", "properties": {"a": {}}, "oneOf": [{"$ref": "#/x"}],
                "additionalProperties": true}),
            json!({"type": "object", "properties": {"a": {}}, "oneOf": [{"$ref": "#/x"}],
                "pattern": "p"}),
            // properties that are called oneOf and type
            json!({"type": "object", "properties": {"oneOf": {"type": "string"}}}),
        ];

        for schema in must_not_change {
            assert_eq!(apply(schema.clone()), schema);
        }
    }
}
