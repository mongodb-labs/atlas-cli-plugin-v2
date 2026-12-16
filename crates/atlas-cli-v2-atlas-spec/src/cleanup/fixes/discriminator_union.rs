use serde_json::{Map, Value, json};

use super::base_class_union::{
    SCHEMA_REF_PREFIX, SCHEMAS_POINTER, count_extending, extends, schema_ref,
};
use crate::cleanup::Fix;

/// Keys that describe the object part of the schema.
const OBJECT_KEYS: [&str; 3] = ["type", "properties", "required"];

/// Gives a base class that only has a `discriminator` the `oneOf` of its subtypes.
///
/// Some base classes list their subtypes only in the `discriminator.mapping`. Every
/// subtype extends the base with an `allOf`, but the base has no `oneOf`:
///
/// ```yaml
/// # before                          # after this fix
/// Base:                             Base:
///   type: object
///   properties: { kind: ... }         allOf:
///   discriminator:                      - type: object
///     propertyName: kind                  properties: { kind: ... }
///     mapping: { a: A, b: B }           - oneOf: [A, B]
///                                         discriminator: { ... }
/// ```
///
/// The `discriminator` moves into the `oneOf` member, next to the schemas it selects
/// from. This is the shape `BaseClassUnion` turns into a pure `oneOf`, so run it before
/// that fix. That fix puts the `discriminator` on the base again and copies the fields
/// into the subtypes. The final result is:
///
/// ```yaml
/// Base:
///   discriminator: { ... }
///   oneOf: [A, B]
/// ```
///
/// Only acts on a component schema when all of this holds:
///
/// - it is an object with `properties`, a `discriminator` with a `mapping`, and no
///   `allOf`, `oneOf` or `anyOf`;
/// - the schemas in the `mapping` are exactly the component schemas that extend it;
/// - nothing but those schemas extends it anywhere in the spec.
///
/// The `oneOf` lists the schemas of the `mapping` in order, each one once. The
/// `mapping` is left as it is.
pub struct DiscriminatorUnion;

impl Fix for DiscriminatorUnion {
    fn name(&self) -> &'static str {
        "discriminator without a oneOf"
    }

    fn apply(&self, spec: &mut Value) {
        let Some(schemas) = spec.pointer(SCHEMAS_POINTER).and_then(Value::as_object) else {
            return;
        };
        let unions: Vec<(String, Vec<String>)> = schemas
            .iter()
            .filter_map(|(name, schema)| {
                let subtypes = mapped_subtypes(schema)?;
                is_exactly_extended_by(spec, schemas, name, &subtypes)
                    .then(|| (name.clone(), subtypes))
            })
            .collect();

        if let Some(Value::Object(schemas)) = spec.pointer_mut(SCHEMAS_POINTER) {
            for (name, subtypes) in unions {
                if let Some(Value::Object(base)) = schemas.get_mut(&name) {
                    split_object_from_one_of(base, &subtypes);
                }
            }
        }
    }
}

/// The names of the schemas in the `discriminator.mapping`, in order, each once, if
/// `schema` has the shape of a base class that only has a `discriminator`.
pub(super) fn mapped_subtypes(schema: &Value) -> Option<Vec<String>> {
    let schema = schema.as_object()?;
    let is_plain_object = schema.get("type").and_then(Value::as_str) == Some("object")
        && schema
            .get("properties")
            .and_then(Value::as_object)
            .is_some_and(|properties| !properties.is_empty())
        && ["allOf", "oneOf", "anyOf"]
            .iter()
            .all(|keyword| !schema.contains_key(*keyword));
    if !is_plain_object {
        return None;
    }
    let mapping = schema.get("discriminator")?.get("mapping")?.as_object()?;
    let mut names: Vec<String> = Vec::new();
    for target in mapping.values() {
        let name = target.as_str()?.strip_prefix(SCHEMA_REF_PREFIX)?;
        if !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    }
    (!names.is_empty()).then_some(names)
}

/// Whether the component schemas that extend `base` are exactly `subtypes`, and
/// nothing else in the spec extends it.
fn is_exactly_extended_by(
    spec: &Value,
    schemas: &Map<String, Value>,
    base: &str,
    subtypes: &[String],
) -> bool {
    let reference = schema_ref(base);
    let extenders = schemas
        .iter()
        .filter(|(_, schema)| extends(schema, &reference) > 0)
        .count();
    let all_extend = subtypes.iter().all(|name| {
        schemas
            .get(name)
            .is_some_and(|schema| extends(schema, &reference) == 1)
    });
    all_extend && extenders == subtypes.len() && count_extending(spec, &reference) == subtypes.len()
}

fn split_object_from_one_of(base: &mut Map<String, Value>, subtypes: &[String]) {
    let Some(discriminator) = base.remove("discriminator") else {
        return;
    };
    let object: Map<String, Value> = OBJECT_KEYS
        .into_iter()
        .filter_map(|key| Some((key.to_owned(), base.remove(key)?)))
        .collect();
    let one_of: Vec<Value> = subtypes
        .iter()
        .map(|name| json!({"$ref": schema_ref(name)}))
        .collect();
    base.insert(
        "allOf".to_owned(),
        json!([object, {"discriminator": discriminator, "oneOf": one_of}]),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(mut spec: Value) -> Value {
        DiscriminatorUnion.apply(&mut spec);
        spec
    }

    fn subtype() -> Value {
        json!({"allOf": [
            {"$ref": "#/components/schemas/Base"},
            {"type": "object", "properties": {"x": {"type": "string"}}},
        ]})
    }

    fn base(mapping: Value) -> Value {
        json!({
            "description": "d",
            "type": "object",
            "required": ["kind"],
            "properties": {"kind": {"type": "string"}},
            "discriminator": {"propertyName": "kind", "mapping": mapping},
        })
    }

    fn spec(base: Value, subtypes: &[&str]) -> Value {
        let mut schemas = Map::from_iter([("Base".to_owned(), base)]);
        schemas.extend(subtypes.iter().map(|name| ((*name).to_owned(), subtype())));
        json!({"components": {"schemas": schemas}})
    }

    #[test]
    fn lists_the_mapped_subtypes_in_a_one_of_next_to_the_object_part() {
        let mapping = json!({"a": "#/components/schemas/A", "b": "#/components/schemas/B"});

        let cleaned = apply(spec(base(mapping.clone()), &["A", "B"]));

        assert_eq!(
            cleaned["components"]["schemas"]["Base"],
            json!({
                "description": "d",
                "allOf": [
                    {
                        "type": "object",
                        "required": ["kind"],
                        "properties": {"kind": {"type": "string"}},
                    },
                    {
                        "discriminator": {"propertyName": "kind", "mapping": mapping},
                        "oneOf": [
                            {"$ref": "#/components/schemas/A"},
                            {"$ref": "#/components/schemas/B"},
                        ],
                    },
                ],
            })
        );
    }

    #[test]
    fn lists_a_subtype_once_when_several_values_map_to_it() {
        let mapping = json!({
            "a": "#/components/schemas/A",
            "a2": "#/components/schemas/A",
            "b": "#/components/schemas/B",
        });

        let cleaned = apply(spec(base(mapping), &["A", "B"]));

        assert_eq!(
            cleaned["components"]["schemas"]["Base"]["allOf"][1]["oneOf"],
            json!([
                {"$ref": "#/components/schemas/A"},
                {"$ref": "#/components/schemas/B"},
            ])
        );
    }

    #[test]
    fn leaves_the_subtypes_alone() {
        let mapping = json!({"a": "#/components/schemas/A"});
        let before = spec(base(mapping), &["A"]);

        let cleaned = apply(before.clone());

        assert_eq!(
            cleaned["components"]["schemas"]["A"],
            before["components"]["schemas"]["A"]
        );
    }

    #[test]
    fn leaves_specs_that_must_not_change() {
        let a = json!({"a": "#/components/schemas/A"});
        let ab = json!({"a": "#/components/schemas/A", "b": "#/components/schemas/B"});
        let must_not_change = [
            // a subtype extends the base but is not in the mapping
            spec(base(a.clone()), &["A", "B"]),
            // a schema in the mapping does not extend the base
            spec(base(ab.clone()), &["A"]),
            // a mapped schema that does not exist
            spec(base(ab.clone()), &["B"]),
            // a mapping to something that is not a component schema
            spec(base(json!({"a": "#/x"})), &["A"]),
            // a bare schema name in the mapping
            spec(base(json!({"a": "A"})), &["A"]),
            // an empty mapping
            spec(base(json!({})), &[]),
            // no mapping
            spec(
                json!({"type": "object", "properties": {"kind": {}},
                    "discriminator": {"propertyName": "kind"}}),
                &["A"],
            ),
            // not an object with properties
            spec(
                json!({"type": "object", "discriminator": {"propertyName": "kind", "mapping": a}}),
                &["A"],
            ),
            // already has a union or an allOf
            spec(
                json!({"type": "object", "properties": {"kind": {}}, "oneOf": [{"$ref": "#/x"}],
                    "discriminator": {"propertyName": "kind", "mapping": a}}),
                &["A"],
            ),
            spec(
                json!({"type": "object", "properties": {"kind": {}}, "allOf": [{"$ref": "#/x"}],
                    "discriminator": {"propertyName": "kind", "mapping": a}}),
                &["A"],
            ),
        ];

        for before in must_not_change {
            assert_eq!(apply(before.clone()), before);
        }
    }

    #[test]
    fn leaves_a_base_that_is_extended_outside_the_component_schemas() {
        let mut before = spec(base(json!({"a": "#/components/schemas/A"})), &["A"]);
        before["paths"] = json!({"/p": {"schema": subtype()}});

        assert_eq!(apply(before.clone()), before);
    }
}
