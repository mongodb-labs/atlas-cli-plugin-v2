//! Translates the keywords that OpenAPI 3.0 spells differently from JSON Schema
//! 2020-12. A JSON Schema validator ignores `nullable` and rejects a boolean
//! `exclusiveMinimum`.
//!
//! | OpenAPI 3.0 | JSON Schema 2020-12 |
//! |---|---|
//! | `{type: string, nullable: true}` | `{type: [string, "null"]}` |
//! | `{enum: [a], nullable: true}` | `{enum: [a, null]}` |
//! | `{allOf: [A], nullable: true}` | `{anyOf: [{allOf: [A]}, {type: "null"}]}` |
//! | `{minimum: 5, exclusiveMinimum: true}` | `{exclusiveMinimum: 5}` |
//! | `{maximum: 5, exclusiveMaximum: false}` | `{maximum: 5}` |

use schemars::Schema;
use schemars::transform::{Transform, transform_subschemas};
use serde_json::{Map, Value, json};

/// The keywords that move into the `anyOf` branch of a schema without a `type`
/// that becomes nullable.
const APPLICATORS: [&str; 6] = ["$ref", "allOf", "anyOf", "oneOf", "not", "discriminator"];

/// Rewrites the keywords of an OpenAPI 3.0 schema that mean something else, or
/// nothing, in JSON Schema 2020-12.
pub(super) struct OpenApi30;

impl Transform for OpenApi30 {
    fn transform(&mut self, schema: &mut Schema) {
        transform_subschemas(self, schema);
        if let Some(object) = schema.as_object_mut() {
            exclusive_bound(object, "exclusiveMinimum", "minimum");
            exclusive_bound(object, "exclusiveMaximum", "maximum");
            if object.remove("nullable") == Some(Value::Bool(true)) {
                allow_null(object);
            }
        }
    }
}

/// 3.0 flags the bound as exclusive, 2020-12 puts the bound in the keyword.
fn exclusive_bound(object: &mut Map<String, Value>, exclusive: &str, inclusive: &str) {
    let Some(&Value::Bool(is_exclusive)) = object.get(exclusive) else {
        return;
    };
    object.remove(exclusive);
    if is_exclusive && let Some(bound) = object.remove(inclusive) {
        object.insert(exclusive.to_owned(), bound);
    }
}

fn allow_null(object: &mut Map<String, Value>) {
    if let Some(kind) = object.get_mut("type") {
        *kind = json!([kind.take(), "null"]);
        add_null_to_enum(object);
        return;
    }

    // Annotations, such as the description, stay on the outer schema.
    let mut value: Map<String, Value> = APPLICATORS
        .iter()
        .filter_map(|&keyword| object.remove_entry(keyword))
        .collect();
    if !value.is_empty() {
        // The `enum` constrains the same schema as the applicators, so it
        // moves into the branch with them; the other branch allows null.
        if let Some((keyword, values)) = object.remove_entry("enum") {
            value.insert(keyword, values);
        }
        object.insert("anyOf".to_owned(), json!([value, {"type": "null"}]));
        return;
    }

    add_null_to_enum(object);
}

/// A typeless `enum` keeps only its values: to stay nullable, null joins them.
fn add_null_to_enum(object: &mut Map<String, Value>) {
    if let Some(Value::Array(values)) = object.get_mut("enum")
        && !values.contains(&Value::Null)
    {
        values.push(Value::Null);
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::nullable_type(
        json!({"type": "string", "nullable": true}),
        json!({"type": ["string", "null"]})
    )]
    #[case::nullable_enum(
        json!({"type": "string", "enum": ["A"], "nullable": true}),
        json!({"type": ["string", "null"], "enum": ["A", null]})
    )]
    #[case::nullable_composition(
        json!({"allOf": [{"$ref": "#/$defs/A"}], "description": "d", "nullable": true}),
        json!({"anyOf": [{"allOf": [{"$ref": "#/$defs/A"}]}, {"type": "null"}], "description": "d"})
    )]
    #[case::nullable_enum_without_type(
        json!({"enum": ["A"], "nullable": true}),
        json!({"enum": ["A", null]})
    )]
    #[case::nullable_enum_without_type_with_applicators(
        json!({"enum": ["A"], "allOf": [{"$ref": "#/$defs/A"}], "nullable": true}),
        json!({"anyOf": [{"allOf": [{"$ref": "#/$defs/A"}], "enum": ["A"]}, {"type": "null"}]})
    )]
    #[case::not_nullable(
        json!({"type": "string", "nullable": false}),
        json!({"type": "string"})
    )]
    #[case::exclusive_minimum(
        json!({"minimum": 1, "exclusiveMinimum": true}),
        json!({"exclusiveMinimum": 1})
    )]
    #[case::inclusive_maximum(
        json!({"maximum": 1, "exclusiveMaximum": false}),
        json!({"maximum": 1})
    )]
    #[case::subschema(
        json!({"properties": {"a": {"type": "integer", "nullable": true}}}),
        json!({"properties": {"a": {"type": ["integer", "null"]}}})
    )]
    fn rewrites_openapi_keywords(#[case] openapi: Value, #[case] expected: Value) {
        let mut schema = Schema::try_from(openapi).unwrap();

        OpenApi30.transform(&mut schema);

        assert_eq!(schema.to_value(), expected);
    }
}
