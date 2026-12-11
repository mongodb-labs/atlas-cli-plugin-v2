//! The cleanup steps. Each fix lives in its own file and is listed in [`all`].

mod all_of_outer_required;
mod all_of_redundant_type;
mod all_of_ref_required;
mod any_schema;
mod integer_float_bounds;
mod integer_pattern;
mod object_rest;
mod one_of_redundant_type;
mod one_of_with_properties;
mod string_object_keywords;

use super::Fix;

pub use all_of_outer_required::AllOfOuterRequired;
pub use all_of_redundant_type::AllOfRedundantType;
pub use all_of_ref_required::AllOfRefRequired;
pub use integer_float_bounds::IntegerFloatBounds;
pub use integer_pattern::IntegerPattern;
pub use one_of_redundant_type::OneOfRedundantType;
pub use one_of_with_properties::OneOfWithProperties;
pub use string_object_keywords::StringObjectKeywords;

/// All cleanup steps, in the order they run.
///
/// `AllOfOuterRequired` and `AllOfRefRequired` must run before `AllOfRedundantType`:
/// the latter only removes `type` once `required` is gone.
pub fn all() -> Vec<Box<dyn Fix>> {
    vec![
        Box::new(AllOfOuterRequired),
        Box::new(AllOfRefRequired),
        Box::new(AllOfRedundantType),
        Box::new(OneOfRedundantType),
        Box::new(OneOfWithProperties),
        Box::new(IntegerFloatBounds),
        Box::new(IntegerPattern),
        Box::new(StringObjectKeywords),
    ]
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
}
