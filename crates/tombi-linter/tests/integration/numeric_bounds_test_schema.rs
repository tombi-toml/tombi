use std::path::PathBuf;

use tombi_linter::test_lint;
use tombi_test_lib::project_root_path;

fn schema_path() -> PathBuf {
    project_root_path()
        .join("schemas")
        .join("numeric-bounds-test.schema.json")
}

test_lint! {
    #[test]
    fn test_numeric_bounds_accept_satisfied_relations(
        r#"
        integer_maximum = 10
        integer_minimum = 10
        integer_exclusive_maximum_normal = 9
        integer_exclusive_minimum_normal = 11
        float_maximum = 10.0
        float_minimum = 10.0
        float_exclusive_maximum = 9.5
        float_exclusive_minimum = 10.5
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_integer_maximum_is_inclusive(
        "integer_maximum = 11",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be ≤ 10, but found 11"])
}

test_lint! {
    #[test]
    fn test_integer_minimum_is_inclusive(
        "integer_minimum = 9",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be ≥ 10, but found 9"])
}

test_lint! {
    #[test]
    fn test_integer_exclusive_maximum_uses_schema_boundary(
        "integer_exclusive_maximum = -9223372036854775808",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be < -9223372036854775808, but found -9223372036854775808"])
}

test_lint! {
    #[test]
    fn test_integer_exclusive_minimum_uses_schema_boundary(
        "integer_exclusive_minimum = 9223372036854775807",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be > 9223372036854775807, but found 9223372036854775807"])
}

test_lint! {
    #[test]
    fn test_integer_multiple_of_zero_does_not_panic(
        "integer_multiple_of_zero = 1",
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_float_maximum_is_inclusive(
        "float_maximum = 10.5",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be ≤ 10, but found 10.5"])
}

test_lint! {
    #[test]
    fn test_float_minimum_is_inclusive(
        "float_minimum = 9.5",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be ≥ 10, but found 9.5"])
}

test_lint! {
    #[test]
    fn test_float_exclusive_maximum_is_exclusive(
        "float_exclusive_maximum = 10.0",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be < 10, but found 10"])
}

test_lint! {
    #[test]
    fn test_float_exclusive_minimum_is_exclusive(
        "float_exclusive_minimum = 10.0",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be > 10, but found 10"])
}

test_lint! {
    #[test]
    fn test_float_maximum_rejects_nan(
        "float_maximum = nan",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be ≤ 10, but found NaN"])
}

test_lint! {
    #[test]
    fn test_float_minimum_rejects_nan(
        "float_minimum = nan",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be ≥ 10, but found NaN"])
}

test_lint! {
    #[test]
    fn test_float_exclusive_maximum_rejects_nan(
        "float_exclusive_maximum = nan",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be < 10, but found NaN"])
}

test_lint! {
    #[test]
    fn test_float_exclusive_minimum_rejects_nan(
        "float_exclusive_minimum = nan",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be > 10, but found NaN"])
}

test_lint! {
    #[test]
    fn test_fractional_maximum_is_reported_for_integer(
        "float_maximum_fraction = 2",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be ≤ 1.5, but found 2"])
}

test_lint! {
    #[test]
    fn test_fractional_minimum_is_reported_for_integer(
        "float_minimum_fraction = 1",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be ≥ 1.5, but found 1"])
}

test_lint! {
    #[test]
    fn test_fractional_exclusive_maximum_is_reported_for_integer(
        "float_exclusive_maximum_fraction = 2",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be < 1.5, but found 2"])
}

test_lint! {
    #[test]
    fn test_fractional_exclusive_minimum_is_reported_for_integer(
        "float_exclusive_minimum_fraction = 0",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be > 0.5, but found 0"])
}

test_lint! {
    #[test]
    fn test_fractional_multiple_of_is_reported_for_integer(
        "float_multiple_of_fraction = 3",
        SchemaPath(schema_path()),
    ) -> Err(["the value 3 is not a multiple of 2.5"])
}

test_lint! {
    #[test]
    fn test_large_integer_is_reported_exactly_for_number_schema(
        "float_maximum = 9007199254740993",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be ≤ 10, but found 9007199254740993"])
}

test_lint! {
    #[test]
    fn test_fractional_bounds_accept_satisfied_integer_schema(
        r#"
        integer_maximum_fraction = 1
        integer_minimum_fraction = 2
        integer_exclusive_maximum_fraction = 1
        integer_exclusive_minimum_fraction = 1
        integer_multiple_of_fraction = 5
        untyped_maximum_fraction = 1
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_fractional_maximum_is_reported_for_integer_schema(
        "integer_maximum_fraction = 2",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be ≤ 1.5, but found 2"])
}

test_lint! {
    #[test]
    fn test_fractional_minimum_is_reported_for_integer_schema(
        "integer_minimum_fraction = 1",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be ≥ 1.5, but found 1"])
}

test_lint! {
    #[test]
    fn test_fractional_exclusive_maximum_is_reported_for_integer_schema(
        "integer_exclusive_maximum_fraction = 2",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be < 1.5, but found 2"])
}

test_lint! {
    #[test]
    fn test_fractional_exclusive_minimum_is_reported_for_integer_schema(
        "integer_exclusive_minimum_fraction = 0",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be > 0.5, but found 0"])
}

test_lint! {
    #[test]
    fn test_fractional_multiple_of_is_reported_for_integer_schema(
        "integer_multiple_of_fraction = 3",
        SchemaPath(schema_path()),
    ) -> Err(["the value 3 is not a multiple of 2.5"])
}

test_lint! {
    #[test]
    fn test_fractional_maximum_is_reported_for_untyped_schema(
        "untyped_maximum_fraction = 2",
        SchemaPath(schema_path()),
    ) -> Err(["the value must be ≤ 1.5, but found 2"])
}
