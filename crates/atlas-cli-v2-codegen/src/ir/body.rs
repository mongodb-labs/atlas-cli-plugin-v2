use std::collections::{BTreeMap, BTreeSet};

use atlas_cli_v2_models::non_empty_string::{NonEmptyString, NonEmptyStringError};
use schemars::Schema;
use serde_json::{Map, Value};

use super::{BodyFlag, EnumValues, EnumValuesError, FlagKind, PropertyPath, ValueCount};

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
}

/// The flags of a request body with this schema, sorted by path.
///
/// Scalars and arrays of scalars get a flag, objects get one for each such
/// property, at any depth. A nullable value is treated like a non-null one.
/// The members of an `allOf` are merged. Unions and recursive references get
/// no flag, but a `oneOf` that is a member of an `allOf` keeps the properties
/// next to it: they are the shared ones of a base schema.
fn flags(schema: &Schema) -> Result<Vec<BodyFlag>, BodyError> {
    let mut body = Composition::default();
    if let Some(schema) = schema.as_object() {
        body.add(schema);
    }
    property_flags(&body, &[], true)
}

fn property_flags(
    object: &Composition,
    parent: &[NonEmptyString],
    parent_required: bool,
) -> Result<Vec<BodyFlag>, BodyError> {
    let required = object.required();
    let mut flags = Vec::new();
    for (name, property) in object.properties() {
        let is_required = parent_required && required.contains(name);
        let name =
            NonEmptyString::try_new(name.to_owned()).map_err(|source| BodyError::PropertyName {
                parent: parent.to_vec(),
                source,
            })?;
        let path = PropertyPath::child(parent, name);
        let value = flag_value(&property).map_err(|error| match error {
            EnumError::EmptyValue(source) => BodyError::EnumValue {
                property: path.clone(),
                source,
            },
            EnumError::NoAllowedValue => BodyError::NoAllowedValue {
                property: path.clone(),
            },
        })?;
        match value {
            Some((kind, value_count)) => flags.push(BodyFlag {
                path,
                description: property.description(),
                required: is_required,
                kind,
                value_count,
            }),
            None => flags.extend(property_flags(&property, path.as_ref(), is_required)?),
        }
    }
    Ok(flags)
}

/// What a flag for this value takes, `None` if it cannot have one.
fn flag_value(value: &Composition) -> Result<Option<(FlagKind, ValueCount)>, EnumError> {
    let (kind, value_count) = if value.type_name() == Some("array") {
        (scalar_kind(&value.items())?, ValueCount::Many)
    } else {
        (scalar_kind(value)?, ValueCount::One)
    };
    Ok(kind.map(|kind| (kind, value_count)))
}

fn scalar_kind(value: &Composition) -> Result<Option<FlagKind>, EnumError> {
    Ok(match value.type_name() {
        Some("string") => Some(string_kind(value)?),
        Some("integer") => Some(FlagKind::Integer),
        Some("number") => Some(FlagKind::Double),
        Some("boolean") => Some(FlagKind::Boolean),
        None if lists_only_strings(value) => Some(string_kind(value)?),
        _ => None,
    })
}

/// Whether the `enum` makes this a string, which a schema does not need a
/// `type` for: <https://json-schema.org/understanding-json-schema/reference/enum>
fn lists_only_strings(value: &Composition) -> bool {
    let values = value.enum_values();
    !values.is_empty() && values.iter().all(|value| value.is_string())
}

fn string_kind(value: &Composition) -> Result<FlagKind, EnumError> {
    let values = value
        .enum_values()
        .into_iter()
        .filter_map(Value::as_str)
        .map(|value| NonEmptyString::try_new(value.to_owned()))
        .collect::<Result<_, _>>()
        .map_err(EnumError::EmptyValue)?;
    match EnumValues::try_new(values) {
        Ok(values) => Ok(FlagKind::Enum(values)),
        Err(EnumValuesError::PredicateViolated) if value.has_enum() => {
            Err(EnumError::NoAllowedValue)
        }
        Err(EnumValuesError::PredicateViolated) => Ok(FlagKind::String),
    }
}

/// Why the `enum`s of a string cannot become the values of a flag.
enum EnumError {
    EmptyValue(NonEmptyStringError),
    NoAllowedValue,
}

/// The schemas that a value has to match all of: a schema and the members of
/// its `allOf`, outermost first.
#[derive(Default)]
struct Composition<'a>(Vec<&'a Map<String, Value>>);

impl<'a> Composition<'a> {
    /// Adds `schema` and what it is composed of. A union adds nothing, unless
    /// it is one with `null`.
    fn add(&mut self, schema: &'a Map<String, Value>) {
        let one_of = schema.get("oneOf");
        if one_of.is_none_or(|union| non_null_branch(union).is_some()) {
            self.add_member(schema);
        }
    }

    /// Like [`Composition::add`], for a member of an `allOf`: the branches of
    /// a `oneOf` that is a real union are ignored, the rest of it counts. A reference, which is
    /// only left in a recursive schema, adds nothing.
    fn add_member(&mut self, schema: &'a Map<String, Value>) {
        if schema.contains_key("$ref") {
            return;
        }
        let branch = match schema.get("anyOf") {
            Some(union) => match non_null_branch(union) {
                Some(branch) => Some(branch),
                None => return,
            },
            None => None,
        };
        self.0.push(schema);
        let nullable = schema.get("oneOf").and_then(non_null_branch);
        for branch in branch.into_iter().chain(nullable) {
            self.add(branch);
        }
        let members = schema.get("allOf").and_then(Value::as_array);
        for member in members.into_iter().flatten().filter_map(Value::as_object) {
            self.add_member(member);
        }
    }

    /// The values that every `enum` lists, without `null`. A value has to match
    /// all members of an `allOf`, so this is the intersection of their lists:
    /// <https://json-schema.org/understanding-json-schema/reference/combining#allOf>
    fn enum_values(&self) -> Vec<&'a Value> {
        let mut enums = self.keyword("enum").filter_map(Value::as_array);
        let first = enums.next().into_iter().flatten();
        let mut values: Vec<_> = first.filter(|value| !value.is_null()).collect();
        for other in enums {
            values.retain(|value| other.contains(value));
        }
        values
    }

    fn has_enum(&self) -> bool {
        self.keyword("enum").next().is_some()
    }

    fn type_name(&self) -> Option<&'a str> {
        self.keyword("type").find_map(single_type)
    }

    fn description(&self) -> Option<NonEmptyString> {
        let description = self.keyword("description").find_map(Value::as_str)?;
        // Only an empty one fails, which says as little as a missing one.
        NonEmptyString::try_new(description.to_owned()).ok()
    }

    fn items(&self) -> Self {
        let mut items = Self::default();
        for schema in self.keyword("items").filter_map(Value::as_object) {
            items.add(schema);
        }
        items
    }

    fn properties(&self) -> BTreeMap<&'a str, Self> {
        let mut properties = BTreeMap::<_, Self>::new();
        let declared = self.keyword("properties").filter_map(Value::as_object);
        for (name, schema) in declared.flatten() {
            if let Some(schema) = schema.as_object() {
                properties.entry(name.as_str()).or_default().add(schema);
            }
        }
        properties
    }

    fn required(&self) -> BTreeSet<&'a str> {
        self.keyword("required")
            .filter_map(Value::as_array)
            .flatten()
            .filter_map(Value::as_str)
            .collect()
    }

    fn keyword(&self, keyword: &str) -> impl Iterator<Item = &'a Value> {
        self.0.iter().filter_map(move |schema| schema.get(keyword))
    }
}

/// The one type that a `type` keyword names besides `null`, which only makes a
/// value nullable. Several types are a union.
fn single_type(kind: &Value) -> Option<&str> {
    let names = kind
        .as_array()
        .map_or(std::slice::from_ref(kind), Vec::as_slice);
    let mut names = names
        .iter()
        .filter_map(Value::as_str)
        .filter(|name| *name != "null");
    match (names.next(), names.next()) {
        (Some(name), None) => Some(name),
        _ => None,
    }
}

/// The other branch of a union with `null`, which is how a nullable schema
/// without a `type` is written.
fn non_null_branch(union: &Value) -> Option<&Map<String, Value>> {
    let is_null = |branch: &Value| branch.get("type").and_then(Value::as_str) == Some("null");
    match union.as_array()?.as_slice() {
        [branch, null] | [null, branch] if is_null(null) => branch.as_object(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::test_support::yaml;

    fn flag(path: &[&str], kind: FlagKind, value_count: ValueCount) -> BodyFlag {
        let path = path
            .iter()
            .map(|name| NonEmptyString::try_new(*name).unwrap())
            .collect();
        BodyFlag {
            path: PropertyPath::try_new(path).unwrap(),
            description: None,
            required: false,
            kind,
            value_count,
        }
    }

    fn flags_of(schema: &str) -> Vec<BodyFlag> {
        flags(&yaml(schema)).unwrap()
    }

    fn flags_of_property(property: &str) -> Vec<BodyFlag> {
        flags_of(&format!(
            "{{ type: object, properties: {{ p: {property} }} }}"
        ))
    }

    fn enum_of(values: &[&str]) -> FlagKind {
        let values = values
            .iter()
            .map(|value| NonEmptyString::try_new(*value).unwrap())
            .collect();
        FlagKind::Enum(EnumValues::try_new(values).unwrap())
    }

    #[rstest]
    #[case::string("{ type: string }", FlagKind::String, ValueCount::One)]
    #[case::integer("{ type: integer }", FlagKind::Integer, ValueCount::One)]
    #[case::number("{ type: number }", FlagKind::Double, ValueCount::One)]
    #[case::boolean("{ type: boolean }", FlagKind::Boolean, ValueCount::One)]
    #[case::enumeration("{ type: string, enum: [B, A] }", enum_of(&["B", "A"]), ValueCount::One)]
    #[case::array(
        "{ type: array, items: { type: integer } }",
        FlagKind::Integer,
        ValueCount::Many
    )]
    #[case::nullable("{ type: [string, 'null'] }", FlagKind::String, ValueCount::One)]
    #[case::nullable_enum(
        "{ type: [string, 'null'], enum: [A, null] }",
        enum_of(&["A"]),
        ValueCount::One
    )]
    #[case::nullable_reference(
        "{ anyOf: [{ type: boolean }, { type: 'null' }] }",
        FlagKind::Boolean,
        ValueCount::One
    )]
    #[case::nullable_one_of(
        "{ oneOf: [{ type: boolean }, { type: 'null' }] }",
        FlagKind::Boolean,
        ValueCount::One
    )]
    #[case::array_of_enums(
        "{ type: array, items: { type: string, enum: [A] } }",
        enum_of(&["A"]),
        ValueCount::Many
    )]
    #[case::non_string_enum("{ type: integer, enum: [1, 2] }", FlagKind::Integer, ValueCount::One)]
    #[case::enum_without_type("{ enum: [A, B] }", enum_of(&["A", "B"]), ValueCount::One)]
    #[case::nullable_enum_without_type("{ enum: [A, null] }", enum_of(&["A"]), ValueCount::One)]
    #[case::enums_in_all_of(
        "{ type: string, allOf: [{ enum: [A, B] }, { enum: [B, C] }] }",
        enum_of(&["B"]),
        ValueCount::One
    )]
    #[case::wrapped_in_all_of("{ allOf: [{ type: string }] }", FlagKind::String, ValueCount::One)]
    fn gives_a_simple_property_a_flag(
        #[case] property: &str,
        #[case] kind: FlagKind,
        #[case] value_count: ValueCount,
    ) {
        assert_eq!(
            flags_of_property(property),
            [flag(&["p"], kind, value_count)]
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

        assert_eq!(
            flags,
            [flag(&["p", "a", "b"], FlagKind::String, ValueCount::One)]
        );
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
                BodyFlag {
                    required: true,
                    ..flag(&["a"], FlagKind::String, ValueCount::One)
                },
                flag(&["b"], FlagKind::String, ValueCount::One),
            ]
        );
    }

    #[test]
    fn keeps_the_shared_properties_of_a_union_in_all_of() {
        let flags = flags_of(
            "{ allOf: [
                 { properties: { shared: { type: string } },
                   oneOf: [{ properties: { other: { type: string } } }] } ] }",
        );

        assert_eq!(
            flags,
            [flag(&["shared"], FlagKind::String, ValueCount::One)]
        );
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

        assert_eq!(flags.first().map(|flag| flag.required), Some(required));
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
            flags.first().and_then(|flag| flag.description.clone()),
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

        assert!(matches!(result, Err(BodyError::NoAllowedValue { .. })));
    }

    #[rstest]
    #[case::scalar("{ type: string, enum: [A, ''] }")]
    #[case::array("{ type: array, items: { type: string, enum: [''] } }")]
    fn rejects_an_empty_enum_value(#[case] property: &str) {
        let result = flags(&yaml(&format!("{{ properties: {{ p: {property} }} }}")));

        assert!(matches!(result, Err(BodyError::EnumValue { .. })));
    }

    #[test]
    fn gives_an_empty_description_no_description() {
        let flags = flags_of_property("{ type: string, description: '' }");

        assert_eq!(
            flags.first().map(|flag| flag.description.clone()),
            Some(None)
        );
    }

    #[test]
    fn carries_over_the_description() {
        let flags = flags_of_property("{ type: string, description: The name. }");

        assert_eq!(
            flags.first().and_then(|flag| flag.description.clone()),
            NonEmptyString::try_new("The name.").ok()
        );
    }
}
