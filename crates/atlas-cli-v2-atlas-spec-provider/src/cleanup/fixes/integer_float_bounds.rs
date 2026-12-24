use serde_json::Value;

use crate::cleanup::{
    Fix,
    pointer::{is_integer, pointers},
};

const BOUNDS: [&str; 2] = ["minimum", "maximum"];

/// Rewrites a whole-number `minimum` or `maximum` of an integer schema from a float
/// to an integer.
///
/// The spec writes some bounds in scientific notation, such as `1.1991456e+09`,
/// which the YAML parser reads as a float. `openapiv3` stores the bounds of an
/// integer schema as `i64` and falls back to `SchemaKind::Any` for a float. The
/// value is the same number, so nothing changes in meaning.
///
/// ```yaml
/// type: integer           type: integer
/// minimum: 1.1991456e+09  minimum: 1199145600
/// ```
///
/// Bounds with a fractional part, bounds outside the `i64` range and bounds of
/// other types, such as `number`, are left alone.
pub struct IntegerFloatBounds;

impl Fix for IntegerFloatBounds {
    fn name(&self) -> &'static str {
        "integer with float minimum or maximum"
    }

    fn apply(&self, spec: &mut Value) {
        for pointer in pointers(spec, is_integer) {
            for bound in BOUNDS {
                if let Some(bound) = spec.pointer_mut(&format!("{pointer}/{bound}"))
                    && let Some(whole_number) = whole_number(bound)
                {
                    *bound = Value::from(whole_number);
                }
            }
        }
    }
}

/// The value of a float bound that has no fractional part and fits in an `i64`.
fn whole_number(bound: &Value) -> Option<i64> {
    let float = bound.as_f64().filter(|_| bound.is_f64())?;
    if float.fract() != 0.0 {
        return None;
    }
    // The standard library has no checked conversion from `f64` to `i64`. All
    // digits of a whole float are exact, and parsing rejects what does not fit.
    format!("{float:.0}").parse().ok()
}

#[cfg(test)]
mod tests {
    use openapiv3::{Schema, SchemaKind, Type};
    use serde_json::json;

    use super::*;

    fn apply(mut spec: Value) -> Value {
        IntegerFloatBounds.apply(&mut spec);
        spec
    }

    #[test]
    fn rewrites_whole_number_bounds_to_integers() {
        let spec = json!({"components": {"schemas": {"A": {
            "type": "integer",
            "format": "int64",
            "minimum": 1199145600000.0,
            "maximum": 31536000.0,
        }}}});

        assert_eq!(
            apply(spec),
            json!({"components": {"schemas": {"A": {
                "type": "integer",
                "format": "int64",
                "minimum": 1199145600000_i64,
                "maximum": 31536000,
            }}}})
        );
    }

    #[test]
    fn rewrites_bounds_in_nested_schemas() {
        let spec = json!({"paths": {"/a": {"get": {"parameters": [
            {"name": "p", "in": "query", "schema": {"type": "integer", "minimum": 1.1991456e9}}
        ]}}}});

        let cleaned = apply(spec);

        assert_eq!(
            cleaned.pointer("/paths/~1a/get/parameters/0/schema/minimum"),
            Some(&json!(1199145600))
        );
    }

    #[test]
    fn result_is_no_longer_parsed_as_any() {
        let schema = apply(json!({"x": {"type": "integer", "format": "int32", "minimum": 1.0e9}}));

        let schema: Schema = serde_json::from_value(schema["x"].clone()).unwrap();

        assert!(matches!(
            schema.schema_kind,
            SchemaKind::Type(Type::Integer(_))
        ));
    }

    #[test]
    fn leaves_schemas_that_must_not_change() {
        let must_not_change = [
            // already an integer
            json!({"x": {"type": "integer", "minimum": 1, "maximum": 5}}),
            // fractional bound
            json!({"x": {"type": "integer", "minimum": 1.5}}),
            // outside the i64 range
            json!({"x": {"type": "integer", "maximum": 1.0e300}}),
            // not an integer schema
            json!({"x": {"type": "number", "minimum": 1.0, "maximum": 2.0}}),
            json!({"x": {"type": "string", "minimum": 1.0}}),
            json!({"x": {"minimum": 1.0}}),
            // properties that are called type and minimum
            json!({"x": {"properties": {"type": {"type": "string"}, "minimum": {"type": "number"}}}}),
        ];

        for spec in must_not_change {
            assert_eq!(apply(spec.clone()), spec);
        }
    }
}
