use crate::non_empty_string::{NonEmptyString, NonEmptyStringError};
use openapiv3_resolve::ResolvedParameterData;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parameter {
    pub description: NonEmptyString,
    pub name: NonEmptyString,
    pub required: bool,
}

impl TryFrom<&ResolvedParameterData> for Parameter {
    type Error = ParameterTryFromError;

    fn try_from(parameter_data: &ResolvedParameterData) -> Result<Self, Self::Error> {
        let description = NonEmptyString::try_new(
            parameter_data
                .description
                .as_deref()
                .ok_or(ParameterTryFromError::MissingDescription)?,
        )
        .map_err(ParameterTryFromError::EmptyDescription)?;

        let name = NonEmptyString::try_new(parameter_data.name.as_str())
            .map_err(ParameterTryFromError::EmptyName)?;

        Ok(Self {
            description,
            name,
            required: parameter_data.required,
        })
    }
}

/// Why a resolved OpenAPI parameter could not become a [`Parameter`].
#[derive(Debug, thiserror::Error)]
pub enum ParameterTryFromError {
    #[error("description is missing")]
    MissingDescription,
    #[error("description is empty")]
    EmptyDescription(#[source] NonEmptyStringError),
    #[error("name is empty")]
    EmptyName(#[source] NonEmptyStringError),
}

#[cfg(test)]
mod tests {
    use openapiv3_resolve::indexmap::IndexMap;
    use openapiv3_resolve::openapiv3::Example;
    use openapiv3_resolve::{ResolvedParameterData, ResolvedParameterSchemaOrContent, Shared};

    use super::*;

    fn parameter_data(name: &str, description: Option<&str>) -> ResolvedParameterData {
        ResolvedParameterData {
            name: name.to_owned(),
            description: description.map(str::to_owned),
            required: true,
            deprecated: None,
            format: ResolvedParameterSchemaOrContent::Content(IndexMap::new()),
            example: None,
            examples: IndexMap::<String, Shared<Example>>::new(),
            explode: None,
            extensions: IndexMap::new(),
        }
    }

    fn non_empty(s: &str) -> NonEmptyString {
        NonEmptyString::try_new(s.to_owned()).unwrap()
    }

    #[test]
    fn converts_name_description_and_required() {
        let parameter =
            Parameter::try_from(&parameter_data("groupId", Some("The group identifier."))).unwrap();

        assert_eq!(
            parameter,
            Parameter {
                description: non_empty("The group identifier."),
                name: non_empty("groupId"),
                required: true,
            }
        );
    }

    #[test]
    fn rejects_a_missing_description() {
        assert!(matches!(
            Parameter::try_from(&parameter_data("", None)),
            Err(ParameterTryFromError::MissingDescription)
        ));
    }

    #[test]
    fn rejects_an_empty_description() {
        assert!(matches!(
            Parameter::try_from(&parameter_data("", Some(""))),
            Err(ParameterTryFromError::EmptyDescription(_))
        ));
    }

    #[test]
    fn rejects_an_empty_name() {
        assert!(matches!(
            Parameter::try_from(&parameter_data("", Some("The group identifier."))),
            Err(ParameterTryFromError::EmptyName(_))
        ));
    }
}
