//! Derives the flags of a request body, through the public API. Each property
//! of `fixtures/body.yaml` has a case here.
//!
//! The fixture is a schema as the spec conversion writes it, so references are
//! tested from OpenAPI, which the conversion resolves first.

mod common;

use atlas_cli_v2_codegen::ir::{Body, BodyFlag, ValueCount, ValueKind};
use atlas_cli_v2_models::spec::Spec;
use openapiv3_resolve::openapiv3::OpenAPI;
use rstest::rstest;
use schemars::Schema;

use common::{enum_of, non_empty, one, required};

#[rstest]
// Scalars
#[case::string("string", [described("A description.", required(one("string", ValueKind::String)))])]
#[case::empty_description("emptyDescription", [one("emptyDescription", ValueKind::String)])]
#[case::integer("integer", [one("integer", ValueKind::Integer)])]
#[case::number("number", [one("number", ValueKind::Double)])]
#[case::boolean("boolean", [one("boolean", ValueKind::Boolean)])]
#[case::string_enum("stringEnum", [one("stringEnum", enum_of(&["B", "A"]))])]
#[case::integer_enum("integerEnum", [one("integerEnum", ValueKind::Integer)])]
#[case::enum_without_type("enumWithoutType", [one("enumWithoutType", enum_of(&["A", "B"]))])]
// Arrays
#[case::string_array("stringArray", [many("stringArray", ValueKind::String)])]
#[case::integer_array("integerArray", [many("integerArray", ValueKind::Integer)])]
#[case::number_array("numberArray", [many("numberArray", ValueKind::Double)])]
#[case::boolean_array("booleanArray", [many("booleanArray", ValueKind::Boolean)])]
#[case::enum_array("enumArray", [many("enumArray", enum_of(&["A", "B"]))])]
#[case::nullable_item_array("nullableItemArray", [many("nullableItemArray", ValueKind::String)])]
#[case::all_of_item_array("allOfItemArray", [many("allOfItemArray", ValueKind::String)])]
// Null
#[case::nullable_string("nullableString", [one("nullableString", ValueKind::String)])]
#[case::null_first("nullFirst", [one("nullFirst", ValueKind::Integer)])]
#[case::nullable_enum("nullableEnum", [one("nullableEnum", enum_of(&["A"]))])]
#[case::nullable_enum_without_type(
    "nullableEnumWithoutType",
    [one("nullableEnumWithoutType", enum_of(&["A"]))]
)]
#[case::nullable_array("nullableArray", [many("nullableArray", ValueKind::String)])]
#[case::nullable_any_of("nullableAnyOf", [one("nullableAnyOf", ValueKind::Boolean)])]
#[case::null_first_any_of("nullFirstAnyOf", [one("nullFirstAnyOf", ValueKind::Boolean)])]
#[case::nullable_one_of("nullableOneOf", [one("nullableOneOf", ValueKind::Boolean)])]
#[case::nullable_all_of(
    "nullableAllOf",
    [described("Outer description.", one("nullableAllOf", ValueKind::String))]
)]
// Objects
#[case::object(
    "object",
    [one("object.deeper.leaf", ValueKind::Integer), one("object.leaf", ValueKind::String)]
)]
#[case::required_object(
    "requiredObject",
    [
        one("requiredObject.optionalLeaf", ValueKind::String),
        required(one("requiredObject.requiredLeaf", ValueKind::String)),
    ]
)]
#[case::optional_object(
    "optionalObject",
    [one("optionalObject.requiredLeaf", ValueKind::String)]
)]
#[case::nullable_object("nullableObject", [one("nullableObject.leaf", ValueKind::String)])]
#[case::object_without_type(
    "objectWithoutType",
    [one("objectWithoutType.leaf", ValueKind::String)]
)]
#[case::recursive("recursive", [one("recursive.name", ValueKind::String)])]
// allOf
#[case::wrapped_in_all_of(
    "wrappedInAllOf",
    [described("Inner.", one("wrappedInAllOf", ValueKind::String))]
)]
#[case::enums_in_all_of("enumsInAllOf", [one("enumsInAllOf", enum_of(&["B"]))])]
#[case::merged_object(
    "mergedObject",
    [one("mergedObject.first", ValueKind::String), one("mergedObject.second", ValueKind::String)]
)]
#[case::required_on_the_wrapper(
    "requiredOnTheWrapper",
    [one("requiredOnTheWrapper.leaf", ValueKind::String)]
)]
#[case::nullable_reference_to_object(
    "nullableReferenceToObject",
    [one("nullableReferenceToObject.leaf", ValueKind::String)]
)]
// Nested allOf and unions
#[case::nested_all_of(
    "nestedAllOf",
    [one("nestedAllOf.inner", ValueKind::String), one("nestedAllOf.outer", ValueKind::String)]
)]
#[case::property_split_over_all_of(
    "propertySplitOverAllOf",
    [
        one("propertySplitOverAllOf.child.a", ValueKind::String),
        one("propertySplitOverAllOf.child.b", ValueKind::String),
    ]
)]
#[case::one_of_in_all_of("oneOfInAllOf", [one("oneOfInAllOf.shared", ValueKind::String)])]
#[case::nested_one_of_in_all_of(
    "nestedOneOfInAllOf",
    [one("nestedOneOfInAllOf.shared", ValueKind::String)]
)]
#[case::any_of_in_all_of("anyOfInAllOf", [one("anyOfInAllOf.kept", ValueKind::String)])]
#[case::nullable_any_of_in_all_of(
    "nullableAnyOfInAllOf",
    [one("nullableAnyOfInAllOf.leaf", ValueKind::String)]
)]
#[case::all_of_in_nullable_any_of(
    "allOfInNullableAnyOf",
    [
        one("allOfInNullableAnyOf.a", ValueKind::String),
        one("allOfInNullableAnyOf.b", ValueKind::String),
    ]
)]
// The `allOf` of the body itself
#[case::from_all_of("fromAllOf", [required(one("fromAllOf", ValueKind::String))])]
#[case::required_in_all_of("requiredInAllOf", [required(one("requiredInAllOf", ValueKind::String))])]
#[case::shared_at_the_root("sharedAtTheRoot", [one("sharedAtTheRoot", ValueKind::String)])]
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

    assert_eq!(body.flags, [one("first.second.third", ValueKind::String)]);
}

/// The flags of one property of the fixture and of what is inside it.
fn flags_of(property: &str) -> Vec<BodyFlag> {
    let schema: Schema = serde_saphyr::from_str(include_str!("fixtures/body.yaml")).unwrap();
    let mut flags = Body::try_from(&schema).unwrap().flags;
    flags.retain(|flag| {
        flag.path()
            .names()
            .first()
            .is_some_and(|name| name.as_ref() == property)
    });
    flags
}

fn many(path: &str, kind: ValueKind) -> BodyFlag {
    BodyFlag {
        value_count: ValueCount::Many,
        ..one(path, kind)
    }
}

fn described(description: &str, mut flag: BodyFlag) -> BodyFlag {
    flag.parameter.description = Some(non_empty(description));
    flag
}
