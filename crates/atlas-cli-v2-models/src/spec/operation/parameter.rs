use openapiv3_resolve::openapiv3::{self, OpenAPI, ParameterSchemaOrContent};
use serde::{Deserialize, Serialize};

use crate::non_empty_string::{NonEmptyString, NonEmptyStringError};
use crate::spec::schema::{self, BundleError};
use crate::spec::{Composition, ValueCount, ValueKind, ValueTypeError};

/// One named value of a request: a path or header parameter of an operation, a
/// query parameter, or a body property. Whether it can be repeated is up to the
/// wrapper around it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parameter {
    pub name: NonEmptyString,
    /// Operation parameters always have one, body properties may not.
    pub description: Option<NonEmptyString>,
    pub required: bool,
    pub kind: ValueKind,
}

/// A query parameter, the only kind of operation parameter that can be a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryParameter {
    pub parameter: Parameter,
    pub value_count: ValueCount,
}

impl Parameter {
    /// Converts a parameter of an operation of `openapi` that takes one value.
    pub(super) fn try_new(
        data: &openapiv3::ParameterData,
        openapi: &OpenAPI,
    ) -> Result<Self, SingleParameterTryNewError> {
        let QueryParameter {
            parameter,
            value_count,
        } = QueryParameter::try_new(data, openapi)?;
        match value_count {
            ValueCount::One => Ok(parameter),
            ValueCount::Many => Err(SingleParameterTryNewError::List(parameter.name)),
        }
    }
}

impl QueryParameter {
    /// Converts a parameter of an operation of `openapi`.
    pub(super) fn try_new(
        data: &openapiv3::ParameterData,
        openapi: &OpenAPI,
    ) -> Result<Self, ParameterTryNewError> {
        let description = NonEmptyString::try_new(
            data.description
                .as_deref()
                .ok_or(ParameterTryNewError::MissingDescription)?,
        )
        .map_err(ParameterTryNewError::EmptyDescription)?;

        let name =
            NonEmptyString::try_new(data.name.as_str()).map_err(ParameterTryNewError::EmptyName)?;

        let ParameterSchemaOrContent::Schema(source) = &data.format else {
            return Err(ParameterTryNewError::MissingSchema(name));
        };
        let schema = schema::convert_request(source, openapi)?;
        let (kind, value_count) = Composition::new(&schema)
            .value_type()
            .map_err(|source| ParameterTryNewError::InvalidValue {
                name: name.clone(),
                source,
            })?
            .ok_or_else(|| ParameterTryNewError::UnsupportedType(name.clone()))?;

        Ok(Self {
            parameter: Parameter {
                name,
                description: Some(description),
                required: data.required,
                kind,
            },
            value_count,
        })
    }
}

/// Why an OpenAPI parameter could not become a [`QueryParameter`].
#[derive(Debug, thiserror::Error)]
pub enum ParameterTryNewError {
    #[error("description is missing")]
    MissingDescription,
    #[error("description is empty")]
    EmptyDescription(#[source] NonEmptyStringError),
    #[error("name is empty")]
    EmptyName(#[source] NonEmptyStringError),
    #[error("parameter `{}` has no schema", .0.as_ref())]
    MissingSchema(NonEmptyString),
    #[error("failed to convert the schema of a parameter")]
    InvalidSchema(#[from] BundleError),
    #[error("parameter `{}` has an invalid enum, default or bound", name.as_ref())]
    InvalidValue {
        name: NonEmptyString,
        #[source]
        source: ValueTypeError,
    },
    #[error("parameter `{}` is neither a scalar nor a list of scalars", .0.as_ref())]
    UnsupportedType(NonEmptyString),
}

/// Why an OpenAPI parameter could not become a [`Parameter`].
#[derive(Debug, thiserror::Error)]
pub enum SingleParameterTryNewError {
    #[error(transparent)]
    Invalid(#[from] ParameterTryNewError),
    #[error("parameter `{}` cannot be a list", .0.as_ref())]
    List(NonEmptyString),
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::{Value, json};

    use super::*;
    use crate::test_support::non_empty;

    fn parameter_data(name: &str, extra: Value) -> openapiv3::ParameterData {
        let mut data = json!({"name": name, "in": "query", "required": true});
        data.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let parameter: openapiv3::Parameter = serde_json::from_value(data).unwrap();
        parameter.parameter_data_ref().clone()
    }

    fn openapi() -> OpenAPI {
        serde_json::from_value(json!({
            "openapi": "3.0.1",
            "info": {"title": "Atlas", "version": "2.0"},
            "paths": {},
            "components": {"schemas": {"Cloud": {"type": "string", "enum": ["AWS"]}}}
        }))
        .unwrap()
    }

    fn convert(name: &str, extra: Value) -> Result<QueryParameter, ParameterTryNewError> {
        QueryParameter::try_new(&parameter_data(name, extra), &openapi())
    }

    fn list_of_clouds() -> Value {
        json!({
            "description": "Cloud providers.",
            "schema": {"type": "array", "items": {"$ref": "#/components/schemas/Cloud"}}
        })
    }

    #[test]
    fn converts_a_referenced_list_schema() {
        let parameter = convert("providers", list_of_clouds()).unwrap();

        assert_eq!(
            parameter,
            QueryParameter {
                parameter: Parameter {
                    name: non_empty("providers"),
                    description: Some(non_empty("Cloud providers.")),
                    required: true,
                    kind: ValueKind::Enum {
                        values: crate::spec::EnumValues::try_new(vec![non_empty("AWS")]).unwrap(),
                        default: None,
                    },
                },
                value_count: ValueCount::Many,
            }
        );
    }

    #[test]
    fn rejects_a_list_for_a_parameter_of_one_value() {
        let data = parameter_data("providers", list_of_clouds());

        assert!(matches!(
            Parameter::try_new(&data, &openapi()),
            Err(SingleParameterTryNewError::List(name)) if name == non_empty("providers")
        ));
    }

    #[rstest]
    #[case::no_description("p", json!({"schema": {"type": "string"}}), "description is missing")]
    #[case::empty_description("p", json!({"description": "", "schema": {"type": "string"}}), "description is empty")]
    #[case::empty_name("", json!({"description": "D.", "schema": {"type": "string"}}), "name is empty")]
    #[case::content("p", json!({"description": "D.", "content": {}}), "parameter `p` has no schema")]
    #[case::object("p", json!({"description": "D.", "schema": {"type": "object"}}), "parameter `p` is neither a scalar nor a list of scalars")]
    #[case::empty_enum_value("p", json!({"description": "D.", "schema": {"type": "string", "enum": [""]}}), "parameter `p` has an invalid enum, default or bound")]
    fn rejects(#[case] name: &str, #[case] extra: Value, #[case] message: &str) {
        assert_eq!(convert(name, extra).unwrap_err().to_string(), message);
    }
}
