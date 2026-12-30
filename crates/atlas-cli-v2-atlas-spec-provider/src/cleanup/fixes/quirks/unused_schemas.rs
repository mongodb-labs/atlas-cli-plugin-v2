use std::collections::HashSet;

use serde_json::{Map, Value};

use crate::cleanup::Fix;

const SCHEMA_REF_PREFIX: &str = "#/components/schemas/";

/// Removes the component schemas that nothing uses.
///
/// This is parity with `foascli filter`, which does the same in its `SchemasFilter`:
/// <https://github.com/mongodb/openapi/blob/5d7e49214f62f0882210806c4fbc8dcd9553191c/tools/foas/openapi/filter/schemas.go#L36-L62>
///
/// The OpenAPI specification lets a subtype join a base class that has a
/// `discriminator`, by using the base class in its `allOf`. Such a subtype is an
/// implicit option of the base class, whether or not the base class lists it. The
/// filter ignores that: a schema is only kept if a `$ref` or a `discriminator`
/// `mapping` reaches it, starting from outside `components/schemas`
/// (<https://github.com/mongodb/openapi/blob/5d7e49214f62f0882210806c4fbc8dcd9553191c/tools/foas/openapi/filter/schemas.go#L106-L132>)
/// and following the places the filter follows
/// (<https://github.com/mongodb/openapi/blob/5d7e49214f62f0882210806c4fbc8dcd9553191c/tools/foas/openapi/filter/schemas.go#L134-L180>).
/// A subtype that is not in the `oneOf` or the `mapping` of its base class is
/// therefore not in the published spec, so a client cannot select it. The Alibaba
/// Cloud schemas are an example.
///
/// ```yaml
/// components:                   components:
///   schemas:                      schemas:
///     Base: { ... }                 Base: { ... }
///     Listed: { ... }               Listed: { ... }
///     Implicit: { ... }
/// ```
///
/// Like the filter, it does nothing when the spec has no `paths`.
pub struct RemoveUnusedSchemas;

impl Fix for RemoveUnusedSchemas {
    fn name(&self) -> &'static str {
        "unused component schemas (parity with foascli filter)"
    }

    fn apply(&self, spec: &mut Value) {
        if spec.get("paths").is_none() {
            return;
        }
        let Some(Value::Object(schemas)) = spec.pointer("/components/schemas") else {
            return;
        };
        let used = used_schemas(spec, schemas);

        if let Some(Value::Object(schemas)) = spec.pointer_mut("/components/schemas") {
            schemas.retain(|name, _| used.contains(name));
        }
    }
}

/// The names of the schemas reachable from outside `components/schemas`.
fn used_schemas(spec: &Value, schemas: &Map<String, Value>) -> HashSet<String> {
    let mut used = HashSet::new();
    let mut queue = Vec::new();
    let mut mark = |name: &str, queue: &mut Vec<String>| {
        if used.insert(name.to_owned()) {
            queue.push(name.to_owned());
        }
    };

    let mut roots = Vec::new();
    outside_schemas(spec, &mut roots);
    for name in roots {
        mark(name, &mut queue);
    }
    while let Some(name) = queue.pop() {
        let mut refs = Vec::new();
        if let Some(schema) = schemas.get(&name) {
            schema_refs(schema, &mut refs);
        }
        for name in refs {
            mark(name, &mut queue);
        }
    }
    used
}

/// Collects the schema names in every string of the spec, except in `components/schemas`.
fn outside_schemas<'a>(spec: &'a Value, names: &mut Vec<&'a str>) {
    let Value::Object(root) = spec else { return };
    for (key, value) in root {
        match (key.as_str(), value) {
            ("components", Value::Object(components)) => components
                .iter()
                .filter(|(kind, _)| kind.as_str() != "schemas")
                .for_each(|(_, value)| strings_with_schema_name(value, names)),
            _ => strings_with_schema_name(value, names),
        }
    }
}

fn strings_with_schema_name<'a>(value: &'a Value, names: &mut Vec<&'a str>) {
    match value {
        Value::String(string) => names.extend(schema_name(string)),
        Value::Object(object) => object
            .values()
            .for_each(|value| strings_with_schema_name(value, names)),
        Value::Array(items) => items
            .iter()
            .for_each(|value| strings_with_schema_name(value, names)),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Collects the schema names `schema` refers to, in the places the filter follows:
/// `properties`, `allOf`, `anyOf`, `oneOf`, `discriminator.mapping`, `items`, `not` and
/// `additionalProperties`. A `$ref` ends the search, because the referenced schema is
/// searched on its own.
fn schema_refs<'a>(schema: &'a Value, names: &mut Vec<&'a str>) {
    if let Some(name) = schema
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(schema_name)
    {
        names.push(name);
        return;
    }
    for keyword in ["properties"] {
        for member in schema
            .get(keyword)
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(Map::values)
        {
            schema_refs(member, names);
        }
    }
    for keyword in ["allOf", "anyOf", "oneOf"] {
        for member in schema
            .get(keyword)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            schema_refs(member, names);
        }
    }
    let mapping = schema
        .pointer("/discriminator/mapping")
        .and_then(Value::as_object);
    names.extend(
        mapping
            .into_iter()
            .flat_map(Map::values)
            .filter_map(Value::as_str)
            .filter_map(schema_name),
    );
    for keyword in ["items", "not", "additionalProperties"] {
        if let Some(member) = schema.get(keyword) {
            schema_refs(member, names);
        }
    }
}

fn schema_name(reference: &str) -> Option<&str> {
    reference.strip_prefix(SCHEMA_REF_PREFIX)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn apply(mut spec: Value) -> Value {
        RemoveUnusedSchemas.apply(&mut spec);
        spec
    }

    fn schema_names(spec: &Value) -> Vec<&str> {
        spec["components"]["schemas"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect()
    }

    fn used_by_path(schema: &str) -> Value {
        json!({"/x": {"get": {"responses": {"200": {"content": {"application/json": {
            "schema": {"$ref": format!("#/components/schemas/{schema}")}}}}}}}})
    }

    #[test]
    fn removes_a_subtype_that_its_base_class_does_not_list() {
        let spec = json!({
            "paths": used_by_path("Base"),
            "components": {"schemas": {
                "Base": {
                    "discriminator": {"propertyName": "kind"},
                    "oneOf": [{"$ref": "#/components/schemas/Listed"}],
                },
                "Listed": {"allOf": [{"$ref": "#/components/schemas/Base"}]},
                "Implicit": {"allOf": [{"$ref": "#/components/schemas/Base"}]},
            }},
        });

        assert_eq!(schema_names(&apply(spec)), ["Base", "Listed"]);
    }

    #[test]
    fn keeps_a_schema_that_only_the_discriminator_mapping_reaches() {
        let spec = json!({
            "paths": used_by_path("Base"),
            "components": {"schemas": {
                "Base": {"discriminator": {
                    "propertyName": "kind",
                    "mapping": {"a": "#/components/schemas/Mapped"},
                }},
                "Mapped": {"type": "object"},
                "Unused": {"type": "object"},
            }},
        });

        assert_eq!(schema_names(&apply(spec)), ["Base", "Mapped"]);
    }

    #[test]
    fn keeps_schemas_reached_through_every_place_the_filter_follows() {
        let spec = json!({
            "paths": used_by_path("Root"),
            "components": {"schemas": {
                "Root": {
                    "properties": {"p": {"$ref": "#/components/schemas/Property"}},
                    "allOf": [{"$ref": "#/components/schemas/AllOf"}],
                    "anyOf": [{"$ref": "#/components/schemas/AnyOf"}],
                    "oneOf": [{"properties": {"n": {"$ref": "#/components/schemas/Nested"}}}],
                    "items": {"$ref": "#/components/schemas/Items"},
                    "not": {"$ref": "#/components/schemas/Not"},
                    "additionalProperties": {"$ref": "#/components/schemas/Additional"},
                },
                "Property": {}, "AllOf": {}, "AnyOf": {}, "Nested": {}, "Items": {},
                "Not": {}, "Additional": {}, "Unused": {},
            }},
        });

        let cleaned = apply(spec);

        let mut names = schema_names(&cleaned);
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "Additional",
                "AllOf",
                "AnyOf",
                "Items",
                "Nested",
                "Not",
                "Property",
                "Root"
            ]
        );
    }

    #[test]
    fn keeps_schemas_that_other_components_refer_to() {
        let spec = json!({
            "paths": {},
            "components": {
                "responses": {"R": {"content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Used"}}}}},
                "schemas": {"Used": {}, "Unused": {}},
            },
        });

        assert_eq!(schema_names(&apply(spec)), ["Used"]);
    }

    #[test]
    fn leaves_a_spec_without_paths_alone() {
        let spec = json!({"components": {"schemas": {"Unused": {}}}});

        assert_eq!(apply(spec.clone()), spec);
    }

    #[test]
    fn leaves_a_spec_without_schemas_alone() {
        let spec = json!({"paths": {}});

        assert_eq!(apply(spec.clone()), spec);
    }
}
