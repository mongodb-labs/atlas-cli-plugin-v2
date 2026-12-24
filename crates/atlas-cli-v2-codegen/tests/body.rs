//! Derives the flags of a request body, through the public API. Each property
//! of `fixtures/body.yaml` has a case here.
//!
//! The fixture is a schema as the spec conversion writes it, so references are
//! tested from OpenAPI, which the conversion resolves first.

use atlas_cli_v2_codegen::ir::{Body, BodyFlag, EnumValues, FlagKind, PropertyPath, ValueCount};
use atlas_cli_v2_models::non_empty_string::NonEmptyString;
use atlas_cli_v2_models::spec::Spec;
use openapiv3_resolve::openapiv3::OpenAPI;
use rstest::rstest;
use schemars::Schema;

#[rstest]
// Scalars
#[case::string("string", [described("A description.", required(one("string", FlagKind::String)))])]
#[case::empty_description("emptyDescription", [one("emptyDescription", FlagKind::String)])]
#[case::integer("integer", [one("integer", FlagKind::Integer)])]
#[case::number("number", [one("number", FlagKind::Double)])]
#[case::boolean("boolean", [one("boolean", FlagKind::Boolean)])]
#[case::string_enum("stringEnum", [one("stringEnum", enum_of(&["B", "A"]))])]
#[case::integer_enum("integerEnum", [one("integerEnum", FlagKind::Integer)])]
#[case::enum_without_type("enumWithoutType", [one("enumWithoutType", enum_of(&["A", "B"]))])]
// Arrays
#[case::string_array("stringArray", [many("stringArray", FlagKind::String)])]
#[case::integer_array("integerArray", [many("integerArray", FlagKind::Integer)])]
#[case::number_array("numberArray", [many("numberArray", FlagKind::Double)])]
#[case::boolean_array("booleanArray", [many("booleanArray", FlagKind::Boolean)])]
#[case::enum_array("enumArray", [many("enumArray", enum_of(&["A", "B"]))])]
#[case::nullable_item_array("nullableItemArray", [many("nullableItemArray", FlagKind::String)])]
#[case::all_of_item_array("allOfItemArray", [many("allOfItemArray", FlagKind::String)])]
// Null
#[case::nullable_string("nullableString", [one("nullableString", FlagKind::String)])]
#[case::null_first("nullFirst", [one("nullFirst", FlagKind::Integer)])]
#[case::nullable_enum("nullableEnum", [one("nullableEnum", enum_of(&["A"]))])]
#[case::nullable_enum_without_type(
    "nullableEnumWithoutType",
    [one("nullableEnumWithoutType", enum_of(&["A"]))]
)]
#[case::nullable_array("nullableArray", [many("nullableArray", FlagKind::String)])]
#[case::nullable_any_of("nullableAnyOf", [one("nullableAnyOf", FlagKind::Boolean)])]
#[case::null_first_any_of("nullFirstAnyOf", [one("nullFirstAnyOf", FlagKind::Boolean)])]
#[case::nullable_one_of("nullableOneOf", [one("nullableOneOf", FlagKind::Boolean)])]
#[case::nullable_all_of(
    "nullableAllOf",
    [described("Outer description.", one("nullableAllOf", FlagKind::String))]
)]
// Objects
#[case::object(
    "object",
    [one("object.deeper.leaf", FlagKind::Integer), one("object.leaf", FlagKind::String)]
)]
#[case::required_object(
    "requiredObject",
    [
        one("requiredObject.optionalLeaf", FlagKind::String),
        required(one("requiredObject.requiredLeaf", FlagKind::String)),
    ]
)]
#[case::optional_object(
    "optionalObject",
    [one("optionalObject.requiredLeaf", FlagKind::String)]
)]
#[case::nullable_object("nullableObject", [one("nullableObject.leaf", FlagKind::String)])]
#[case::object_without_type(
    "objectWithoutType",
    [one("objectWithoutType.leaf", FlagKind::String)]
)]
#[case::recursive("recursive", [one("recursive.name", FlagKind::String)])]
// allOf
#[case::wrapped_in_all_of(
    "wrappedInAllOf",
    [described("Inner.", one("wrappedInAllOf", FlagKind::String))]
)]
#[case::enums_in_all_of("enumsInAllOf", [one("enumsInAllOf", enum_of(&["B"]))])]
#[case::merged_object(
    "mergedObject",
    [one("mergedObject.first", FlagKind::String), one("mergedObject.second", FlagKind::String)]
)]
#[case::required_on_the_wrapper(
    "requiredOnTheWrapper",
    [one("requiredOnTheWrapper.leaf", FlagKind::String)]
)]
#[case::nullable_reference_to_object(
    "nullableReferenceToObject",
    [one("nullableReferenceToObject.leaf", FlagKind::String)]
)]
// Nested allOf and unions
#[case::nested_all_of(
    "nestedAllOf",
    [one("nestedAllOf.inner", FlagKind::String), one("nestedAllOf.outer", FlagKind::String)]
)]
#[case::property_split_over_all_of(
    "propertySplitOverAllOf",
    [
        one("propertySplitOverAllOf.child.a", FlagKind::String),
        one("propertySplitOverAllOf.child.b", FlagKind::String),
    ]
)]
#[case::one_of_in_all_of("oneOfInAllOf", [one("oneOfInAllOf.shared", FlagKind::String)])]
#[case::nested_one_of_in_all_of(
    "nestedOneOfInAllOf",
    [one("nestedOneOfInAllOf.shared", FlagKind::String)]
)]
#[case::any_of_in_all_of("anyOfInAllOf", [one("anyOfInAllOf.kept", FlagKind::String)])]
#[case::nullable_any_of_in_all_of(
    "nullableAnyOfInAllOf",
    [one("nullableAnyOfInAllOf.leaf", FlagKind::String)]
)]
#[case::all_of_in_nullable_any_of(
    "allOfInNullableAnyOf",
    [
        one("allOfInNullableAnyOf.a", FlagKind::String),
        one("allOfInNullableAnyOf.b", FlagKind::String),
    ]
)]
// The `allOf` of the body itself
#[case::from_all_of("fromAllOf", [required(one("fromAllOf", FlagKind::String))])]
#[case::required_in_all_of("requiredInAllOf", [required(one("requiredInAllOf", FlagKind::String))])]
#[case::shared_at_the_root("sharedAtTheRoot", [one("sharedAtTheRoot", FlagKind::String)])]
fn gives_flags_to<const N: usize>(#[case] property: &str, #[case] expected: [BodyFlag; N]) {
    assert_eq!(flags_of(property), expected);
}

#[rstest]
#[case::mixed_enum_without_type("mixedEnumWithoutType")]
#[case::anything("anything")]
#[case::object_array("objectArray")]
#[case::nested_array("nestedArray")]
#[case::union_item_array("unionItemArray")]
#[case::array_without_items("arrayWithoutItems")]
#[case::only_null("onlyNull")]
#[case::free_form_object("freeFormObject")]
#[case::several_types("severalTypes")]
#[case::any_of("anyOf")]
#[case::one_of("oneOf")]
#[case::nullable_union("nullableUnion")]
#[case::object_union("objectUnion")]
#[case::root_branch("rootBranch")]
fn gives_no_flag_to(#[case] property: &str) {
    assert_eq!(flags_of(property), []);
}

#[test]
fn gives_a_flag_to_a_property_behind_nested_references() {
    let mut openapi: OpenAPI = serde_saphyr::from_str(include_str!("fixtures/spec.yaml")).unwrap();
    let schemas = &mut openapi.components.as_mut().unwrap().schemas;
    // `createGroupCluster` takes a `Cluster`.
    for (name, schema) in [
        (
            "Cluster",
            "{ properties: { first: { $ref: '#/components/schemas/First' } } }",
        ),
        (
            "First",
            "{ properties: { second: { $ref: '#/components/schemas/Second' } } }",
        ),
        (
            "Second",
            "{ properties: { third: { $ref: '#/components/schemas/Third' } } }",
        ),
        ("Third", "{ type: string }"),
    ] {
        schemas.insert(name.to_owned(), serde_saphyr::from_str(schema).unwrap());
    }
    let spec = Spec::try_from(&openapi).unwrap();
    let operation = &spec.operations[&"createGroupCluster".parse().unwrap()];
    let schema = operation
        .versions
        .values()
        .find_map(|content| content.request_body.as_ref())
        .unwrap();

    let body = Body::try_from(schema).unwrap();

    assert_eq!(body.flags, [one("first.second.third", FlagKind::String)]);
}

/// The flags of one property of the fixture and of what is inside it.
fn flags_of(property: &str) -> Vec<BodyFlag> {
    let schema: Schema = serde_saphyr::from_str(include_str!("fixtures/body.yaml")).unwrap();
    let mut flags = Body::try_from(&schema).unwrap().flags;
    flags.retain(|flag| {
        flag.path
            .as_ref()
            .first()
            .is_some_and(|name| name.as_ref() == property)
    });
    flags
}

/// An optional flag without a description, for a single value.
fn one(path: &str, kind: FlagKind) -> BodyFlag {
    let path = path.split('.').map(non_empty).collect();
    BodyFlag {
        path: PropertyPath::try_new(path).unwrap(),
        description: None,
        required: false,
        kind,
        value_count: ValueCount::One,
    }
}

fn many(path: &str, kind: FlagKind) -> BodyFlag {
    BodyFlag {
        value_count: ValueCount::Many,
        ..one(path, kind)
    }
}

fn required(flag: BodyFlag) -> BodyFlag {
    BodyFlag {
        required: true,
        ..flag
    }
}

fn described(description: &str, flag: BodyFlag) -> BodyFlag {
    BodyFlag {
        description: Some(non_empty(description)),
        ..flag
    }
}

fn enum_of(values: &[&str]) -> FlagKind {
    let values = values.iter().copied().map(non_empty).collect();
    FlagKind::Enum(EnumValues::try_new(values).unwrap())
}

fn non_empty(text: &str) -> NonEmptyString {
    NonEmptyString::try_new(text).unwrap()
}
