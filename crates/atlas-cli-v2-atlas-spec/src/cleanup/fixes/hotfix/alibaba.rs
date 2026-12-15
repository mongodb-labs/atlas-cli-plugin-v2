use serde_json::Value;

use crate::cleanup::Fix;

const SCHEMAS_POINTER: &str = "/components/schemas";
const SCHEMA_REF_PREFIX: &str = "#/components/schemas/";

/// The component schemas of the Alibaba Cloud support. Together they only refer to
/// each other.
const ALIBABA_SCHEMAS: [&str; 6] = [
    "AlibabaCloudProviderContainer",
    "AlibabaCloudProviderSettings",
    "AlibabaComputeAutoScaling",
    "AlibabaRegionConfig",
    "AlibabaRegionConfig20240805",
    "CloudProviderAlibabaAutoScaling",
];

/// Removes the Alibaba Cloud schemas from the spec.
///
/// Temporary, until <https://jira.mongodb.org/browse/CLOUDP-488792> removes them from
/// the spec itself. They extend a base class with a `discriminator` without being in
/// its `mapping`, and Alibaba is not a value of its `providerName`, so a client cannot
/// select them.
///
/// Does nothing if a schema outside this list still has a `$ref` to one of them, so
/// the spec never ends up with a `$ref` to a schema that is gone.
pub struct RemoveAlibaba;

impl Fix for RemoveAlibaba {
    fn name(&self) -> &'static str {
        "Alibaba Cloud schemas (CLOUDP-488792)"
    }

    fn apply(&self, spec: &mut Value) {
        let Some(Value::Object(schemas)) = spec.pointer_mut(SCHEMAS_POINTER) else {
            return;
        };
        let removed: Vec<_> = ALIBABA_SCHEMAS
            .into_iter()
            .filter_map(|name| Some((name, schemas.remove(name)?)))
            .collect();

        if has_ref_to_alibaba(spec)
            && let Some(Value::Object(schemas)) = spec.pointer_mut(SCHEMAS_POINTER)
        {
            schemas.extend(
                removed
                    .into_iter()
                    .map(|(name, schema)| (name.to_owned(), schema)),
            );
        }
    }
}

/// Whether anything in `value` has a `$ref` to one of the Alibaba schemas.
fn has_ref_to_alibaba(value: &Value) -> bool {
    match value {
        Value::Object(object) => {
            let is_alibaba_ref = object
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|reference| reference.strip_prefix(SCHEMA_REF_PREFIX))
                .is_some_and(|name| ALIBABA_SCHEMAS.contains(&name));
            is_alibaba_ref || object.values().any(has_ref_to_alibaba)
        }
        Value::Array(items) => items.iter().any(has_ref_to_alibaba),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn apply(mut spec: Value) -> Value {
        RemoveAlibaba.apply(&mut spec);
        spec
    }

    fn alibaba_schemas() -> Value {
        json!({
            "AlibabaCloudProviderContainer": {"allOf": [{"$ref": "#/components/schemas/Base"}]},
            "AlibabaCloudProviderSettings": {"properties": {
                "autoScaling": {"$ref": "#/components/schemas/CloudProviderAlibabaAutoScaling"}}},
            "AlibabaComputeAutoScaling": {"type": "object"},
            "AlibabaRegionConfig": {"type": "object"},
            "AlibabaRegionConfig20240805": {"type": "object"},
            "CloudProviderAlibabaAutoScaling": {"properties": {
                "compute": {"$ref": "#/components/schemas/AlibabaComputeAutoScaling"}}},
        })
    }

    fn spec_with(other_schemas: Value) -> Value {
        let mut schemas = alibaba_schemas();
        schemas
            .as_object_mut()
            .unwrap()
            .extend(other_schemas.as_object().unwrap().clone());
        json!({"paths": {"/x": {}}, "components": {"schemas": schemas}})
    }

    #[test]
    fn removes_the_alibaba_schemas_and_keeps_everything_else() {
        let other = json!({"Base": {"type": "object"}, "Other": {"properties": {"a": {}}}});

        let cleaned = apply(spec_with(other.clone()));

        assert_eq!(
            cleaned,
            json!({"paths": {"/x": {}}, "components": {"schemas": other}})
        );
    }

    #[test]
    fn removes_only_the_schemas_that_exist() {
        let spec = json!({"components": {"schemas": {
            "AlibabaRegionConfig": {"type": "object"},
            "Other": {"type": "object"},
        }}});

        assert_eq!(
            apply(spec),
            json!({"components": {"schemas": {"Other": {"type": "object"}}}})
        );
    }

    #[test]
    fn leaves_the_spec_when_another_schema_refers_to_an_alibaba_schema() {
        let references = [
            json!({"Other": {"properties": {"a": {"$ref": "#/components/schemas/AlibabaRegionConfig"}}}}),
            json!({"Other": {"allOf": [{"$ref": "#/components/schemas/AlibabaComputeAutoScaling"}]}}),
            json!({"Other": {"oneOf": [{"$ref": "#/components/schemas/CloudProviderAlibabaAutoScaling"}]}}),
        ];

        for other in references {
            let spec = spec_with(other);
            assert_eq!(apply(spec.clone()), spec);
        }
    }

    #[test]
    fn leaves_the_spec_when_a_path_refers_to_an_alibaba_schema() {
        let mut spec = spec_with(json!({}));
        spec["paths"]["/x"] = json!({"get": {"responses": {"200": {"content": {
            "application/json": {"schema": {"$ref": "#/components/schemas/AlibabaRegionConfig"}}}}}}});

        assert_eq!(apply(spec.clone()), spec);
    }

    #[test]
    fn leaves_a_spec_without_schemas_alone() {
        let spec = json!({"paths": {}});

        assert_eq!(apply(spec.clone()), spec);
    }
}
