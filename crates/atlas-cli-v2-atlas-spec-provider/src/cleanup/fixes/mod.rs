//! The cleanup steps. Each fix lives in its own file and is listed in [`all`].

mod all_of_discriminator;
mod all_of_one_of;
mod all_of_outer_required;
mod all_of_redundant_type;
mod all_of_ref_required;
mod any_schema;
mod base_class_union;
mod discriminator_standalone_union;
mod discriminator_union;
mod integer_float_bounds;
mod integer_pattern;
mod object_rest;
mod one_of_redundant_type;
mod one_of_with_properties;
mod quirks;
mod string_object_keywords;

use super::Fix;

pub use all_of_discriminator::AllOfDiscriminator;
pub use all_of_one_of::AllOfOneOf;
pub use all_of_outer_required::AllOfOuterRequired;
pub use all_of_redundant_type::AllOfRedundantType;
pub use all_of_ref_required::AllOfRefRequired;
pub use base_class_union::BaseClassUnion;
pub use discriminator_standalone_union::DiscriminatorStandaloneUnion;
pub use discriminator_union::DiscriminatorUnion;
pub use integer_float_bounds::IntegerFloatBounds;
pub use integer_pattern::IntegerPattern;
pub use one_of_redundant_type::OneOfRedundantType;
pub use one_of_with_properties::OneOfWithProperties;
pub use string_object_keywords::StringObjectKeywords;

/// All cleanup steps, in the order they run.
///
/// The quirks run first, so the other fixes only see the spec the way `foascli filter`
/// leaves it.
/// `AllOfOneOf` must run before `AllOfOuterRequired`, which then finds the `required`
/// next to a plain `allOf`. `AllOfOuterRequired` and `AllOfRefRequired` must run before `AllOfRedundantType`:
/// the latter only removes `type` once `required` is gone.
/// `BaseClassUnion` must run after `OneOfWithProperties` and `AllOfOneOf`, which
/// put the `oneOf` and the fields of a base class into their own `allOf` members.
/// `DiscriminatorUnion` must run before `BaseClassUnion`, which then converts the
/// base classes it prepares. `BaseClassUnion` also reads a `discriminator` from the
/// `oneOf` member.
/// `AllOfDiscriminator` must run after `BaseClassUnion`, which reads the `discriminator`
/// from the outer schema.
pub fn all() -> Vec<Box<dyn Fix>> {
    let fixes: Vec<Box<dyn Fix>> = vec![
        Box::new(AllOfOneOf),
        Box::new(AllOfOuterRequired),
        Box::new(AllOfRefRequired),
        Box::new(AllOfRedundantType),
        Box::new(OneOfRedundantType),
        Box::new(OneOfWithProperties),
        Box::new(IntegerFloatBounds),
        Box::new(IntegerPattern),
        Box::new(StringObjectKeywords),
        Box::new(DiscriminatorUnion),
        Box::new(DiscriminatorStandaloneUnion),
        Box::new(BaseClassUnion),
        Box::new(AllOfDiscriminator),
    ];
    quirks::all().into_iter().chain(fixes).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn all_fixes_together_turn_an_inheritance_schema_into_a_plain_all_of() {
        let mut spec = json!({"components": {"schemas": {"A": {
            "type": "object",
            "required": ["a"],
            "allOf": [{"$ref": "#/x"}, {"type": "object", "properties": {"a": {}}}],
        }}}});

        for fix in all() {
            fix.apply(&mut spec);
        }

        assert_eq!(
            spec,
            json!({"components": {"schemas": {"A": {"allOf": [
                {"$ref": "#/x"},
                {"type": "object", "required": ["a"], "properties": {"a": {}}},
            ]}}}})
        );
    }

    #[test]
    fn all_fixes_together_turn_a_base_class_that_is_also_a_subclass_into_a_plain_all_of() {
        let mut spec = json!({"components": {"schemas": {"A": {
            "type": "object",
            "required": ["url"],
            "discriminator": {"propertyName": "kind"},
            "allOf": [
                {"$ref": "#/x"},
                {"type": "object", "properties": {"url": {"type": "string"}}},
            ],
            "oneOf": [{"$ref": "#/c"}, {"$ref": "#/d"}],
        }}}});

        for fix in all() {
            fix.apply(&mut spec);
        }

        assert_eq!(
            spec,
            json!({"components": {"schemas": {"A": {
                "allOf": [
                    {"$ref": "#/x"},
                    {
                        "type": "object",
                        "required": ["url"],
                        "properties": {"url": {"type": "string"}},
                    },
                    {
                        "discriminator": {"propertyName": "kind"},
                        "oneOf": [{"$ref": "#/c"}, {"$ref": "#/d"}],
                    },
                ],
            }}}})
        );
    }

    #[test]
    fn all_fixes_together_remove_the_cycle_between_a_base_class_and_its_subtype() {
        let mut spec = json!({"components": {"schemas": {
            "Base": {
                "type": "object",
                "required": ["kind"],
                "properties": {"kind": {"type": "string"}},
                "discriminator": {"propertyName": "kind", "mapping": {"c": "#/components/schemas/C"}},
                "oneOf": [{"$ref": "#/components/schemas/C"}],
            },
            "C": {"type": "object", "allOf": [
                {"$ref": "#/components/schemas/Base"},
                {"type": "object", "properties": {"x": {"type": "string"}}},
            ]},
        }}});

        for fix in all() {
            fix.apply(&mut spec);
        }

        assert_eq!(
            spec,
            json!({"components": {"schemas": {
                "Base": {
                    "discriminator": {"propertyName": "kind", "mapping": {"c": "#/components/schemas/C"}},
                    "oneOf": [{"$ref": "#/components/schemas/C"}],
                },
                "C": {"allOf": [
                    {
                        "type": "object",
                        "required": ["kind"],
                        "properties": {"kind": {"type": "string"}},
                    },
                    {"type": "object", "properties": {"x": {"type": "string"}}},
                ]},
            }}})
        );
    }

    #[test]
    fn all_fixes_together_turn_a_base_class_with_only_a_discriminator_into_a_union() {
        let mut spec = json!({"components": {"schemas": {
            "Base": {
                "type": "object",
                "required": ["kind"],
                "properties": {"kind": {"type": "string"}},
                "discriminator": {"propertyName": "kind", "mapping": {"a": "#/components/schemas/A"}},
            },
            "A": {"type": "object", "allOf": [
                {"$ref": "#/components/schemas/Base"},
                {"type": "object", "properties": {"x": {"type": "string"}}},
            ]},
        }}});

        for fix in all() {
            fix.apply(&mut spec);
        }

        assert_eq!(
            spec,
            json!({"components": {"schemas": {
                "Base": {
                    "discriminator": {"propertyName": "kind", "mapping": {"a": "#/components/schemas/A"}},
                    "oneOf": [{"$ref": "#/components/schemas/A"}],
                },
                "A": {"allOf": [
                    {
                        "type": "object",
                        "required": ["kind"],
                        "properties": {"kind": {"type": "string"}},
                    },
                    {"type": "object", "properties": {"x": {"type": "string"}}},
                ]},
            }}})
        );
    }

    #[test]
    fn all_fixes_together_keep_an_unlisted_subtype_out_of_the_union_of_its_base_class() {
        let mut spec = json!({"paths": {"/x": {"$ref": "#/components/schemas/Base"}}, "components": {"schemas": {
            "Base": {
                "type": "object",
                "properties": {"kind": {"type": "string"}},
                "discriminator": {"propertyName": "kind"},
                "oneOf": [{"$ref": "#/components/schemas/C"}],
            },
            "C": {"allOf": [{"$ref": "#/components/schemas/Base"}, {"type": "object"}]},
            "Unlisted": {"allOf": [
                {"$ref": "#/components/schemas/Base"},
                {"type": "object"},
            ]},
        }}});

        for fix in all() {
            fix.apply(&mut spec);
        }

        let schemas = spec["components"]["schemas"].as_object().unwrap();
        assert_eq!(schemas.keys().collect::<Vec<_>>(), ["Base", "C"]);
        assert_eq!(
            schemas["Base"]["oneOf"],
            json!([{"$ref": "#/components/schemas/C"}])
        );
    }
}
