use atlas_cli_v2_models::non_empty_string::{NonEmptyString, NonEmptyStringError};
use atlas_cli_v2_models::spec::{Composition, ValueTypeError};

use serde_json::Value;

use super::{BodyFlag, Parameter, PropertyPath, Schema};

/// The request body of one API version.
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    /// Validates `--file` input and flag-built bodies.
    pub schema: Schema,
    /// The properties that can be set with a flag. The others can only be set
    /// with `--file`.
    pub flags: Vec<BodyFlag>,
}

impl TryFrom<&Schema> for Body {
    type Error = BodyError;

    fn try_from(schema: &Schema) -> Result<Self, Self::Error> {
        Ok(Self {
            schema: schema.clone(),
            flags: flags(schema)?,
        })
    }
}

/// Why the flags of a [`Body`] could not be derived from its schema.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum BodyError {
    /// There is no name to call the flag. `parent` is empty for a property of
    /// the body itself.
    #[error("a property under {parent:?} has an empty name")]
    PropertyName {
        parent: Vec<NonEmptyString>,
        #[source]
        source: NonEmptyStringError,
    },
    /// The flag could not offer every value the API accepts.
    #[error("property {property:?} has an empty enum value")]
    EnumValue {
        property: PropertyPath,
        #[source]
        source: NonEmptyStringError,
    },
    /// The `enum`s of the property have no string in common.
    #[error("property {property:?} allows none of its enum values")]
    NoAllowedValue { property: PropertyPath },
    /// A `default` or a bound that the property itself could not have.
    #[error("property {property:?} cannot have `{keyword}` {value}")]
    InvalidKeyword {
        property: PropertyPath,
        keyword: &'static str,
        value: Box<Value>,
    },
}

/// The flags of a request body with this schema, depth first, with the
/// properties of each object sorted by name.
///
/// Scalars and arrays of scalars get a flag, objects get one for each such
/// property, at any depth. A nullable value is treated like a non-null one.
/// The members of an `allOf` are merged. Unions and recursive references get
/// no flag, but a `oneOf` that is a member of an `allOf` keeps the properties
/// next to it: they are the shared ones of a base schema. Secrets get no flag
/// either.
///
/// A body that requires a complex property, one that is none of the above, gets
/// no flags at all: the command cannot run without `--file`. Optional complex
/// properties are only skipped, so that adding one to the API does not take the
/// flags of a command away.
fn flags(schema: &Schema) -> Result<Vec<BodyFlag>, BodyError> {
    let flags = property_flags(&Composition::new(schema), &[], true)?;
    Ok(flags.unwrap_or_default())
}

/// The flags of the properties of `object`, `None` if the body requires one that
/// is complex.
fn property_flags(
    object: &Composition,
    parent: &[NonEmptyString],
    parent_required: bool,
) -> Result<Option<Vec<BodyFlag>>, BodyError> {
    let required = object.required();
    let mut flags = Vec::new();
    for (name, property) in object.properties() {
        let is_required = parent_required && required.contains(name);
        let name =
            NonEmptyString::try_new(name.to_owned()).map_err(|source| BodyError::PropertyName {
                parent: parent.to_vec(),
                source,
            })?;
        // A secret on the command line ends up in the shell history.
        if property.is_secret() {
            continue;
        }
        let path = PropertyPath::new(parent.to_vec(), name.clone());
        let value = property.value_type().map_err(|error| match error {
            ValueTypeError::EmptyValue(source) => BodyError::EnumValue {
                property: path.clone(),
                source,
            },
            ValueTypeError::NoAllowedValue => BodyError::NoAllowedValue {
                property: path.clone(),
            },
            ValueTypeError::InvalidKeyword { keyword, value } => BodyError::InvalidKeyword {
                property: path.clone(),
                keyword,
                value,
            },
        })?;
        match value {
            Some((kind, value_count)) => flags.push(BodyFlag {
                parent: parent.to_vec(),
                parameter: Parameter {
                    name,
                    description: property.description(),
                    required: is_required,
                    kind,
                },
                value_count,
            }),
            // Without properties of its own it is not an object to look into.
            None if is_required && property.properties().is_empty() => return Ok(None),
            None => match property_flags(&property, path.names(), is_required)? {
                Some(nested) => flags.extend(nested),
                None => return Ok(None),
            },
        }
    }
    Ok(Some(flags))
}

#[cfg(test)]
#[path = "../../tests/common/mod.rs"]
mod common;

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::common::{enum_of, one, required};
    use super::*;
    use crate::ir::{ValueCount, ValueKind};
    use crate::test_support::yaml;

    fn flags_of(schema: &str) -> Vec<BodyFlag> {
        flags(&yaml(schema)).unwrap()
    }

    fn flags_of_property(property: &str) -> Vec<BodyFlag> {
        flags_of(&format!(
            "{{ type: object, properties: {{ p: {property} }} }}"
        ))
    }

    #[rstest]
    #[case::string("{ type: string }", ValueKind::STRING, ValueCount::One)]
    #[case::integer("{ type: integer }", ValueKind::INTEGER, ValueCount::One)]
    #[case::number("{ type: number }", ValueKind::DOUBLE, ValueCount::One)]
    #[case::boolean("{ type: boolean }", ValueKind::BOOLEAN, ValueCount::One)]
    #[case::enumeration("{ type: string, enum: [B, A] }", enum_of(&["B", "A"]), ValueCount::One)]
    #[case::array(
        "{ type: array, items: { type: integer } }",
        ValueKind::INTEGER,
        ValueCount::Many
    )]
    #[case::nullable("{ type: [string, 'null'] }", ValueKind::STRING, ValueCount::One)]
    #[case::nullable_enum(
        "{ type: [string, 'null'], enum: [A, null] }",
        enum_of(&["A"]),
        ValueCount::One
    )]
    #[case::nullable_reference(
        "{ anyOf: [{ type: boolean }, { type: 'null' }] }",
        ValueKind::BOOLEAN,
        ValueCount::One
    )]
    #[case::nullable_one_of(
        "{ oneOf: [{ type: boolean }, { type: 'null' }] }",
        ValueKind::BOOLEAN,
        ValueCount::One
    )]
    #[case::array_of_enums(
        "{ type: array, items: { type: string, enum: [A] } }",
        enum_of(&["A"]),
        ValueCount::Many
    )]
    #[case::non_string_enum("{ type: integer, enum: [1, 2] }", ValueKind::INTEGER, ValueCount::One)]
    #[case::enum_without_type("{ enum: [A, B] }", enum_of(&["A", "B"]), ValueCount::One)]
    #[case::nullable_enum_without_type("{ enum: [A, null] }", enum_of(&["A"]), ValueCount::One)]
    #[case::enums_in_all_of(
        "{ type: string, allOf: [{ enum: [A, B] }, { enum: [B, C] }] }",
        enum_of(&["B"]),
        ValueCount::One
    )]
    #[case::wrapped_in_all_of("{ allOf: [{ type: string }] }", ValueKind::STRING, ValueCount::One)]
    fn gives_a_simple_property_a_flag(
        #[case] property: &str,
        #[case] kind: ValueKind,
        #[case] value_count: ValueCount,
    ) {
        assert_eq!(
            flags_of_property(property),
            [BodyFlag {
                value_count,
                ..one("p", kind)
            }]
        );
    }

    #[rstest]
    #[case::array_of_objects(
        "{ type: array, items: { type: object, properties: { a: { type: string } } } }"
    )]
    #[case::array_of_arrays("{ type: array, items: { type: array, items: { type: string } } }")]
    #[case::mixed_enum_without_type("{ enum: [A, 1] }")]
    #[case::any_of("{ anyOf: [{ type: string }, { type: integer }] }")]
    #[case::one_of("{ oneOf: [{ type: string }, { type: integer }] }")]
    #[case::several_types("{ type: [integer, string] }")]
    #[case::recursive_reference("{ $ref: '#/$defs/Node' }")]
    #[case::free_form_object("{ type: object, additionalProperties: { type: string } }")]
    #[case::secret("{ type: string, format: password }")]
    #[case::secret_array("{ type: array, items: { type: string, format: password } }")]
    #[case::wrapped_secret("{ allOf: [{ type: string, format: password }] }")]
    #[case::nullable_secret("{ anyOf: [{ type: string, format: password }, { type: 'null' }] }")]
    fn gives_no_flag_to(#[case] property: &str) {
        assert_eq!(flags_of_property(property), []);
    }

    #[test]
    fn gives_each_simple_property_of_an_object_a_flag_at_any_depth() {
        let flags = flags_of_property(
            "{ type: object, properties: {
                 a: { type: object, properties: { b: { type: string } } },
                 c: { type: array, items: { type: object } } } }",
        );

        assert_eq!(flags, [one("p.a.b", ValueKind::STRING)]);
    }

    #[test]
    fn merges_the_members_of_all_of() {
        let flags = flags_of(
            "{ allOf: [
                 { properties: { a: { type: string } } },
                 { required: [a], properties: { b: { type: string } } },
                 { oneOf: [{ properties: { c: { type: string } } }] } ] }",
        );

        assert_eq!(
            flags,
            [
                required(one("a", ValueKind::STRING)),
                one("b", ValueKind::STRING),
            ]
        );
    }

    #[rstest]
    #[case::one_of("oneOf")]
    #[case::any_of("anyOf")]
    fn keeps_the_shared_properties_of_a_union_in_all_of(#[case] union: &str) {
        let flags = flags_of(&format!(
            "{{ allOf: [
                 {{ properties: {{ shared: {{ type: string }} }},
                    {union}: [{{ properties: {{ other: {{ type: string }} }} }}] }} ] }}"
        ));

        assert_eq!(flags, [one("shared", ValueKind::STRING)]);
    }

    #[rstest]
    #[case::all_required("[p]", "[a]", true)]
    #[case::optional_parent("[]", "[a]", false)]
    #[case::optional_leaf("[p]", "[]", false)]
    fn requires_a_flag_only_if_its_whole_path_is_required(
        #[case] parent: &str,
        #[case] leaf: &str,
        #[case] required: bool,
    ) {
        let flags = flags_of(&format!(
            "{{ required: {parent}, properties: {{ p: {{
                 type: object, required: {leaf}, properties: {{ a: {{ type: string }} }} }} }} }}"
        ));

        assert_eq!(
            flags.first().map(|flag| flag.parameter.required),
            Some(required)
        );
    }

    #[rstest]
    #[case::array_of_objects("{ type: array, items: { type: object } }")]
    #[case::union("{ oneOf: [{ type: string }, { type: integer }] }")]
    #[case::free_form_object("{ type: object, additionalProperties: { type: string } }")]
    #[case::recursive_reference("{ $ref: '#/$defs/Node' }")]
    #[case::inside_a_required_object(
        "{ type: object, required: [b], properties: { b: { type: array, items: { type: object } } } }"
    )]
    fn gives_no_flags_to_a_body_that_requires_a_complex_property(#[case] property: &str) {
        let flags = flags_of(&format!(
            "{{ required: [p], properties: {{ a: {{ type: string }}, p: {property} }} }}"
        ));

        assert_eq!(flags, []);
    }

    #[rstest]
    #[case::optional("[]", "{ type: array, items: { type: object } }")]
    #[case::inside_an_optional_object(
        "[]",
        "{ type: object, required: [b], properties: { b: { type: array, items: { type: object } } } }"
    )]
    #[case::required_secret("[p]", "{ type: string, format: password }")]
    fn keeps_the_other_flags_of_a_body_that_can_do_without_the_property(
        #[case] required: &str,
        #[case] property: &str,
    ) {
        let flags = flags_of(&format!(
            "{{ required: {required}, properties: {{ a: {{ type: string }}, p: {property} }} }}"
        ));

        assert_eq!(flags, [one("a", ValueKind::STRING)]);
    }

    #[test]
    fn gives_no_flags_to_a_body_that_is_a_union() {
        let flags = flags_of("{ oneOf: [{ type: object, properties: { a: { type: string } } }] }");

        assert_eq!(flags, []);
    }

    #[test]
    fn prefers_the_description_of_a_nullable_property_over_its_branch() {
        let flags = flags_of_property(
            "{ description: Outer.,
               anyOf: [{ type: string, description: Branch. }, { type: 'null' }] }",
        );

        assert_eq!(
            flags
                .first()
                .and_then(|flag| flag.parameter.description.clone()),
            NonEmptyString::try_new("Outer.").ok()
        );
    }

    #[rstest]
    #[case::of_the_body("{ properties: { '': { type: string } } }", &[])]
    #[case::of_an_object("{ properties: { p: { properties: { '': { type: string } } } } }", &["p"])]
    fn rejects_a_property_with_an_empty_name(#[case] schema: &str, #[case] parent: &[&str]) {
        let result = flags(&yaml(schema));

        assert_eq!(
            result,
            Err(BodyError::PropertyName {
                parent: parent
                    .iter()
                    .map(|name| NonEmptyString::try_new(*name).unwrap())
                    .collect(),
                source: NonEmptyStringError::NotEmptyViolated,
            })
        );
    }

    #[rstest]
    #[case::disjoint("{ type: string, allOf: [{ enum: [A] }, { enum: [B] }] }")]
    #[case::only_null("{ type: [string, 'null'], enum: [null] }")]
    fn rejects_enums_without_an_allowed_value(#[case] property: &str) {
        let result = flags(&yaml(&format!("{{ properties: {{ p: {property} }} }}")));

        assert_eq!(
            result,
            Err(BodyError::NoAllowedValue {
                property: one("p", ValueKind::STRING).path(),
            })
        );
    }

    #[rstest]
    #[case::scalar("{ type: string, enum: [A, ''] }")]
    #[case::array("{ type: array, items: { type: string, enum: [''] } }")]
    fn rejects_an_empty_enum_value(#[case] property: &str) {
        let result = flags(&yaml(&format!("{{ properties: {{ p: {property} }} }}")));

        assert_eq!(
            result,
            Err(BodyError::EnumValue {
                property: one("p", ValueKind::STRING).path(),
                source: NonEmptyStringError::NotEmptyViolated,
            })
        );
    }

    #[test]
    fn gives_an_empty_description_no_description() {
        let flags = flags_of_property("{ type: string, description: '' }");

        assert_eq!(
            flags.first().map(|flag| flag.parameter.description.clone()),
            Some(None)
        );
    }

    #[test]
    fn carries_over_the_description() {
        let flags = flags_of_property("{ type: string, description: The name. }");

        assert_eq!(
            flags
                .first()
                .and_then(|flag| flag.parameter.description.clone()),
            NonEmptyString::try_new("The name.").ok()
        );
    }
}
