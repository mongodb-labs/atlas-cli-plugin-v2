use openapiv3::AnySchema;
use serde_json::{Map, Value};

use crate::cleanup::{Fix, fixes::object_rest::object_one_of_rest, pointer::pointers};

/// Turns a `oneOf` of string lists that share a value into an `anyOf`.
///
/// The Atlas spec uses such a `oneOf` for "a value from any of these lists", for
/// example the regions of each cloud provider. A value has to match exactly one
/// member of a `oneOf`, so the spec as written rejects `US_EAST_2`, which both
/// Azure and AWS list. The `type: object` next to it goes too: the values are
/// strings.
///
/// ```yaml
/// type: object                            anyOf:
/// oneOf:                                    - {type: string, enum: [A, B]}
///   - {type: string, enum: [A, B]}          - {type: string, enum: [B]}
///   - {type: string, enum: [B]}
/// ```
///
/// Only acts when the schema has `type: object`, a `oneOf` and no other keyword
/// about its value, every member is or refers to a string with an `enum`, and at
/// least one value is in two of them. Run it before `OneOfRedundantType`, which
/// would leave a `oneOf` without the `type` this looks for.
pub struct OverlappingStringEnumOneOf;

impl Fix for OverlappingStringEnumOneOf {
    fn name(&self) -> &'static str {
        "oneOf of overlapping string enums"
    }

    fn apply(&self, spec: &mut Value) {
        let found: Vec<String> = pointers(spec, |schema| schema.contains_key("oneOf"))
            .into_iter()
            .filter(|pointer| {
                spec.pointer(pointer)
                    .and_then(Value::as_object)
                    .is_some_and(|schema| is_overlapping_string_union(spec, schema))
            })
            .collect();
        for pointer in found {
            if let Some(Value::Object(schema)) = spec.pointer_mut(&pointer)
                && let Some(members) = schema.remove("oneOf")
            {
                schema.remove("type");
                schema.insert("anyOf".to_owned(), members);
            }
        }
    }
}

fn is_overlapping_string_union(spec: &Value, schema: &Map<String, Value>) -> bool {
    let only_a_union = !schema.contains_key("discriminator")
        && object_one_of_rest(schema).is_some_and(|rest| rest == AnySchema::default());
    let lists: Option<Vec<&Vec<Value>>> = schema
        .get("oneOf")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|member| string_enum(spec, member))
        .collect();
    only_a_union && lists.is_some_and(|lists| share_a_value(&lists))
}

/// The values of a member that is, or refers to, a string with an `enum`.
fn string_enum<'a>(spec: &'a Value, member: &'a Value) -> Option<&'a Vec<Value>> {
    let schema = match member.get("$ref") {
        Some(reference) => spec.pointer(reference.as_str()?.strip_prefix('#')?)?,
        None => member,
    };
    if schema.get("type")? != "string" {
        return None;
    }
    schema.get("enum")?.as_array()
}

/// Whether a value is in more than one of the lists.
fn share_a_value(lists: &[&Vec<Value>]) -> bool {
    let mut earlier: Vec<&Value> = Vec::new();
    lists.iter().any(|list| {
        let shared = list.iter().any(|value| earlier.contains(&value));
        earlier.extend(list.iter());
        shared
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn apply(mut spec: Value) -> Value {
        OverlappingStringEnumOneOf.apply(&mut spec);
        spec
    }

    #[test]
    fn turns_inline_and_referenced_lists_into_any_of_and_keeps_every_other_key() {
        let lists = json!({
            "Aws": {"type": "string", "enum": ["B"]},
        });
        let members = json!([
            {"type": "string", "title": "Azure", "enum": ["A", "B"]},
            {"$ref": "#/components/schemas/Aws"},
        ]);
        let mut spec = json!({"components": {"schemas": lists}});
        spec["x"] = json!({"properties": {"region": {
            "type": "object",
            "description": "d",
            "readOnly": true,
            "x-note": "n",
            "oneOf": members,
        }}});

        let cleaned = apply(spec);

        assert_eq!(
            cleaned.pointer("/x/properties/region"),
            Some(&json!({
                "description": "d",
                "readOnly": true,
                "x-note": "n",
                "anyOf": members,
            }))
        );
    }

    #[test]
    fn accepts_the_regions_that_two_cloud_providers_of_the_atlas_spec_share() {
        let spec: Value =
            serde_saphyr::from_str(include_str!("fixtures/overlapping_region_lists.yaml")).unwrap();
        let cleaned = apply(spec.clone());
        let accepts = |spec: &Value, pointer: &str, region: &str| {
            let mut schema = spec.clone();
            schema["$ref"] = json!(format!("#/components/schemas/{pointer}"));
            jsonschema::draft202012::is_valid(&schema, &json!(region))
        };

        for (pointer, region) in [
            ("EARPrivateEndpoint/properties/regionName", "US_EAST_2"),
            ("EARPrivateEndpoint/properties/regionName", "US_WEST_2"),
            ("BaseAtlasDataLakeRegion", "VIRGINIA_USA"),
            ("BaseAtlasDataLakeRegion", "SAOPAULO_BRA"),
        ] {
            assert!(!accepts(&spec, pointer, region), "{region} before");
            assert!(accepts(&cleaned, pointer, region), "{region} after");
        }
    }

    #[test]
    fn leaves_schemas_that_must_not_change() {
        let a = json!({"type": "string", "enum": ["A"]});
        let must_not_change = [
            // no value in two lists
            json!({"type": "object", "oneOf": [a, {"type": "string", "enum": ["B"]}]}),
            // one list that repeats a value
            json!({"type": "object", "oneOf": [{"type": "string", "enum": ["A", "A"]}]}),
            // a member that is not a string enum
            json!({"type": "object", "oneOf": [a, a, {"type": "string"}]}),
            json!({"type": "object", "oneOf": [a, a, {"type": "integer", "enum": [1]}]}),
            json!({"type": "object", "oneOf": [a, a, {"$ref": "#/missing"}]}),
            // type other than object, or no type
            json!({"type": "string", "oneOf": [a, a]}),
            json!({"oneOf": [a, a]}),
            // content of its own, next to the oneOf
            json!({"type": "object", "properties": {"p": {}}, "oneOf": [a, a]}),
            json!({"type": "object", "anyOf": [a], "oneOf": [a, a]}),
            json!({"type": "object", "discriminator": {"propertyName": "k"}, "oneOf": [a, a]}),
            // a property that is called oneOf
            json!({"type": "object", "properties": {"oneOf": {"type": "string"}}}),
        ];

        for schema in must_not_change {
            let spec = json!({"x": schema});
            assert_eq!(apply(spec.clone()), spec);
        }
    }
}
