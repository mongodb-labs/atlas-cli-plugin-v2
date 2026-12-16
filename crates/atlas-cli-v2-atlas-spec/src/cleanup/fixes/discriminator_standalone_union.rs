use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use super::{
    base_class_union::{SCHEMAS_POINTER, count_extending, extends, schema_ref},
    discriminator_union::mapped_subtypes,
};
use crate::cleanup::Fix;

/// Keys that describe the object part of the schema.
const OBJECT_KEYS: [&str; 3] = ["type", "properties", "required"];

/// Turns a base class that has a `discriminator` and repeats its fields in every
/// mapped schema into a `oneOf` of those schemas.
///
/// Some bases list schemas in the `discriminator.mapping` that do not extend the base.
/// Each of those schemas already declares all fields of the base itself, so the fields
/// of the base are redundant:
///
/// ```yaml
/// # before                          # after
/// Base:                             Base:
///   type: object                      discriminator: { ... }
///   properties: { kind: ..., v: ... } oneOf: [A, B]
///   discriminator:
///     propertyName: kind
///     mapping: { a: A, b: B }
/// A:                                A: (unchanged)
///   type: object
///   properties: { kind: ..., v: ... }
/// ```
///
/// A field can have a more specific definition in the mapped schema, such as a
/// `currentValue` that is a union in the base and a concrete type in each variant. The
/// definition of the mapped schema stays. Only acts on a component schema when all of
/// this holds:
///
/// - it is an object with `properties`, a `discriminator` with a `mapping`, and no
///   `allOf`, `oneOf` or `anyOf`;
/// - every schema in the `mapping` is a component schema that does not extend it, has
///   every property of the base, and requires everything the base requires;
/// - nothing extends it anywhere in the spec.
///
/// The `oneOf` lists the schemas of the `mapping` in order, each one once. The
/// `mapping` and keys such as `description` stay on the base.
pub struct DiscriminatorStandaloneUnion;

impl Fix for DiscriminatorStandaloneUnion {
    fn name(&self) -> &'static str {
        "discriminator with self-contained mapped schemas"
    }

    fn apply(&self, spec: &mut Value) {
        let Some(schemas) = spec.pointer(SCHEMAS_POINTER).and_then(Value::as_object) else {
            return;
        };
        let unions: Vec<(String, Vec<String>)> = schemas
            .iter()
            .filter_map(|(name, schema)| {
                let subtypes = mapped_subtypes(schema)?;
                let applies = count_extending(spec, &schema_ref(name)) == 0
                    && subtypes
                        .iter()
                        .all(|subtype| is_self_contained(schemas, name, schema, subtype));
                applies.then(|| (name.clone(), subtypes))
            })
            .collect();

        if let Some(Value::Object(schemas)) = spec.pointer_mut(SCHEMAS_POINTER) {
            for (name, subtypes) in unions {
                if let Some(Value::Object(base)) = schemas.get_mut(&name) {
                    replace_object_with_one_of(base, &subtypes);
                }
            }
        }
    }
}

/// Whether `subtype` is a component schema that does not extend the base and
/// declares every property and every required property of the base.
fn is_self_contained(
    schemas: &Map<String, Value>,
    base_name: &str,
    base: &Value,
    subtype: &str,
) -> bool {
    let Some(subtype) = schemas.get(subtype) else {
        return false;
    };
    let keys = |schema: &Value, field: &str| -> BTreeSet<String> {
        match schema.get(field) {
            Some(Value::Object(properties)) => properties.keys().cloned().collect(),
            Some(Value::Array(names)) => names
                .iter()
                .filter_map(|name| name.as_str().map(str::to_owned))
                .collect(),
            _ => BTreeSet::new(),
        }
    };
    extends(subtype, &schema_ref(base_name)) == 0
        && subtype.get("type").and_then(Value::as_str) == Some("object")
        && keys(base, "properties").is_subset(&keys(subtype, "properties"))
        && keys(base, "required").is_subset(&keys(subtype, "required"))
}

fn replace_object_with_one_of(base: &mut Map<String, Value>, subtypes: &[String]) {
    for key in OBJECT_KEYS {
        base.remove(key);
    }
    let one_of: Vec<Value> = subtypes
        .iter()
        .map(|name| json!({"$ref": schema_ref(name)}))
        .collect();
    base.insert("oneOf".to_owned(), Value::Array(one_of));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(mut spec: Value) -> Value {
        DiscriminatorStandaloneUnion.apply(&mut spec);
        spec
    }

    fn base() -> Value {
        json!({
            "description": "d",
            "type": "object",
            "required": ["kind"],
            "properties": {"kind": {"type": "string"}, "v": {"$ref": "#/x/Any"}},
            "discriminator": {"propertyName": "kind", "mapping": {
                "a": "#/components/schemas/A",
                "a2": "#/components/schemas/A",
                "b": "#/components/schemas/B",
            }},
        })
    }

    fn variant() -> Value {
        json!({
            "type": "object",
            "required": ["kind", "other"],
            "properties": {
                "kind": {"type": "string"},
                "v": {"$ref": "#/x/Specific"},
                "other": {"type": "string"},
            },
        })
    }

    fn spec(base: Value, a: Value, b: Value) -> Value {
        json!({"components": {"schemas": {"Base": base, "A": a, "B": b}}})
    }

    #[test]
    fn replaces_the_object_part_with_a_one_of_of_the_mapped_schemas() {
        let cleaned = apply(spec(base(), variant(), variant()));

        assert_eq!(
            cleaned["components"]["schemas"]["Base"],
            json!({
                "description": "d",
                "discriminator": base()["discriminator"],
                "oneOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ],
            })
        );
    }

    #[test]
    fn leaves_the_mapped_schemas_alone() {
        let cleaned = apply(spec(base(), variant(), variant()));

        assert_eq!(cleaned["components"]["schemas"]["A"], variant());
        assert_eq!(cleaned["components"]["schemas"]["B"], variant());
    }

    #[test]
    fn leaves_specs_that_must_not_change() {
        let mut missing_property = variant();
        missing_property["properties"]
            .as_object_mut()
            .unwrap()
            .remove("v");
        let mut missing_required = variant();
        missing_required["required"] = json!(["other"]);
        let mut not_an_object = variant();
        not_an_object["type"] = json!("string");
        let mut extends_base = variant();
        extends_base["allOf"] = json!([{"$ref": "#/components/schemas/Base"}]);
        let mut extended = spec(base(), variant(), variant());
        extended["components"]["schemas"]["C"] =
            json!({"allOf": [{"$ref": "#/components/schemas/Base"}]});
        let mut missing_target = spec(base(), variant(), variant());
        missing_target["components"]["schemas"]
            .as_object_mut()
            .unwrap()
            .remove("B");
        let mut bare_name = base();
        bare_name["discriminator"]["mapping"] = json!({"a": "A", "b": "B"});

        let must_not_change = [
            // a mapped schema lacks a property of the base
            spec(base(), variant(), missing_property),
            // a mapped schema does not require what the base requires
            spec(base(), missing_required, variant()),
            // a mapped schema is not an object
            spec(base(), variant(), not_an_object),
            // a mapped schema extends the base, which is for BaseClassUnion
            spec(base(), variant(), extends_base),
            // something else extends the base
            extended,
            // a mapped schema does not exist
            missing_target,
            // a mapping to something that is not a component schema
            spec(bare_name, variant(), variant()),
        ];

        for before in must_not_change {
            assert_eq!(apply(before.clone()), before);
        }
    }
}
