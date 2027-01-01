use std::path::PathBuf;

use tombi_linter::test_lint;
use tombi_test_lib::project_root_path;

fn schema_path() -> PathBuf {
    project_root_path()
        .join("schemas")
        .join("adjacent-applicators-test.schema.json")
}

test_lint! {
    #[test]
    fn test_type_specific_constraint_is_not_lost_beside_generic_enum(
        r#"
        enum_with_numeric_sibling = 9
        "#,
        SchemaPath(schema_path()),
    ) -> Err([tombi_validator::DiagnosticKind::FloatMinimum {
        minimum: 10.0,
        actual: 9.0,
    }])
}

test_lint! {
    #[test]
    fn test_issue_2042_string_branch_does_not_inherit_object_type(
        r#"
        issue_2042_address = "https://example.com"
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_issue_2042_inner_true_evaluates_properties_before_outer_false(
        r#"
        [issue_2042_address]
        uri = "https://example.com"
        extension = true
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_minimum_without_type_ignores_string_instance(
        r#"
        type_agnostic_minimum = "not a number"
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_minimum_without_type_still_validates_number_instance(
        r#"
        type_agnostic_minimum = 9
        "#,
        SchemaPath(schema_path()),
    ) -> Err([tombi_validator::DiagnosticKind::FloatMinimum {
        minimum: 10.0,
        actual: 9.0,
    }])
}

test_lint! {
    #[test]
    fn test_mixed_type_specific_keywords_validate_string_projection(
        r#"
        mixed_string_and_numeric_constraints = "ab"
        "#,
        SchemaPath(schema_path()),
    ) -> Err([tombi_validator::DiagnosticKind::StringMinLength {
        minimum: 3,
        actual: 2,
    }])
}

test_lint! {
    #[test]
    fn test_mixed_type_specific_keywords_validate_numeric_projection(
        r#"
        mixed_string_and_numeric_constraints = 9
        "#,
        SchemaPath(schema_path()),
    ) -> Err([tombi_validator::DiagnosticKind::FloatMinimum {
        minimum: 10.0,
        actual: 9.0,
    }])
}

test_lint! {
    #[test]
    fn test_same_type_enum_one_of_keeps_distinct_branches(
        r#"
        same_type_enum_one_of = "red"
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_same_type_enum_one_of_rejects_overlapping_value(
        r#"
        same_type_enum_one_of = "shared"
        "#,
        SchemaPath(schema_path()),
    ) -> Err([tombi_validator::DiagnosticKind::OneOfMultipleMatch {
        valid_count: 2,
        total_count: 2,
    }])
}

test_lint! {
    #[test]
    fn test_type_agnostic_const_string_any(
        r#"
        const_string_any = "foo"
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_type_agnostic_const_string_any_rejects_invalid_value(
        r#"
        const_string_any = "bar"
        "#,
        SchemaPath(schema_path()),
    ) -> Err([
        tombi_validator::DiagnosticKind::Const {
            expected: "\"foo\"".to_string(),
            actual: "\"bar\"".to_string(),
        },
        tombi_validator::DiagnosticKind::StringPattern {
            pattern: "^foo$".to_string(),
            actual: "\"bar\"".to_string(),
        },
    ])
}

test_lint! {
    #[test]
    fn test_adjacent_all_of_with_boolean_base_constraints(
        r#"
        boolean_all = true
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_adjacent_all_of_rejects_invalid_boolean_branch(
        r#"
        boolean_all = false
        "#,
        SchemaPath(schema_path()),
    ) -> Err([
        tombi_validator::DiagnosticKind::Const {
            expected: "true".to_string(),
            actual: "false".to_string(),
        },
    ])
}

test_lint! {
    #[test]
    fn test_adjacent_any_of_with_integer_base_constraints(
        r#"
        integer_any = 12
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_adjacent_any_of_rejects_when_integer_no_branch_matches(
        r#"
        integer_any = 11
        "#,
        SchemaPath(schema_path()),
    ) -> Err([
        tombi_validator::DiagnosticKind::Const {
            expected: "10".to_string(),
            actual: "11".to_string(),
        },
        tombi_validator::DiagnosticKind::Const {
            expected: "12".to_string(),
            actual: "11".to_string(),
        },
    ])
}

test_lint! {
    #[test]
    fn test_adjacent_one_of_rejects_multiple_number_matches(
        r#"
        number_one = 1.5
        "#,
        SchemaPath(schema_path()),
    ) -> Err([
        tombi_validator::DiagnosticKind::OneOfMultipleMatch {
            valid_count: 2,
            total_count: 2,
        },
    ])
}

test_lint! {
    #[test]
    fn test_adjacent_any_of_with_string_base_constraints(
        r#"
        string_any = "foo"
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_adjacent_any_of_rejects_when_no_branch_matches(
        r#"
        string_any = "baz"
        "#,
        SchemaPath(schema_path()),
    ) -> Err([
        tombi_validator::DiagnosticKind::StringPattern {
            pattern: "^foo".to_string(),
            actual: "\"baz\"".to_string(),
        },
        tombi_validator::DiagnosticKind::StringPattern {
            pattern: "^bar".to_string(),
            actual: "\"baz\"".to_string(),
        },
    ])
}

test_lint! {
    #[test]
    fn test_adjacent_one_of_rejects_multiple_matches(
        r#"
        string_one = "foo"
        "#,
        SchemaPath(schema_path()),
    ) -> Err([
        tombi_validator::DiagnosticKind::OneOfMultipleMatch {
            valid_count: 2,
            total_count: 2,
        },
    ])
}

test_lint! {
    #[test]
    fn test_adjacent_all_of_with_array_base_constraints(
        r#"
        array_all = ["x", "y"]
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_adjacent_all_of_rejects_missing_contains(
        r#"
        array_all = ["y", "z"]
        "#,
        SchemaPath(schema_path()),
    ) -> Err([
        tombi_validator::DiagnosticKind::ArrayContains,
    ])
}

test_lint! {
    #[test]
    fn test_adjacent_all_of_with_offset_date_time_base_constraints(
        r#"
        offset_date_time_all = 2024-01-15T10:30:00Z
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_adjacent_any_of_with_local_date_time_base_constraints(
        r#"
        local_date_time_any = 2024-01-16T10:30:00
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_adjacent_one_of_rejects_multiple_local_date_matches(
        r#"
        local_date_one = 2024-01-15
        "#,
        SchemaPath(schema_path()),
    ) -> Err([
        tombi_validator::DiagnosticKind::OneOfMultipleMatch {
            valid_count: 2,
            total_count: 2,
        },
    ])
}

test_lint! {
    #[test]
    fn test_adjacent_all_of_with_local_time_base_constraints(
        r#"
        local_time_all = 10:30:00
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_adjacent_object_all_of(
        r#"
        [object_all]
        foo = 1
        bar = "ok"
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_adjacent_object_any_of(
        r#"
        [object_any]
        kind = "x"
        alpha = 1
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_adjacent_object_one_of(
        r#"
        [object_one]
        foo = 1
        bar = 2
        "#,
        SchemaPath(schema_path()),
    ) -> Err([
        tombi_validator::DiagnosticKind::OneOfMultipleMatch {
            valid_count: 2,
            total_count: 2,
        },
    ])
}

test_lint! {
    #[test]
    fn test_type_agnostic_object_with_dependent_required_and_any_of(
        r#"
        [type_agnostic_dependent_required_any]
        foo = 1
        bar = 2
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_type_agnostic_object_with_dependent_required_and_any_of_rejects_missing_dependency(
        r#"
        [type_agnostic_dependent_required_any]
        foo = 1
        "#,
        SchemaPath(schema_path()),
    ) -> Err([
        tombi_validator::DiagnosticKind::TableDependencyRequired {
            dependent_key: "foo".to_string(),
            required_key: "bar".to_string(),
        },
    ])
}

test_lint! {
    #[test]
    fn test_type_agnostic_object_with_dependent_schemas_and_all_of(
        r#"
        [type_agnostic_dependent_schemas_all]
        foo = 1
        bar = 2
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_type_agnostic_object_with_dependent_schemas_and_all_of_rejects_missing_required_key(
        r#"
        [type_agnostic_dependent_schemas_all]
        foo = 1
        "#,
        SchemaPath(schema_path()),
    ) -> Err([
        tombi_validator::DiagnosticKind::TableKeyRequired {
            key: "bar".to_string(),
        },
    ])
}

test_lint! {
    #[test]
    fn test_issue_2116_const_true_branch_does_not_match_string(
        r#"
        issue_2116_mise_var = "v1.0.0"
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_overlapping_numeric_type_union_accepts_integer_once(
        r#"
        overlapping_numeric_type_union = 1
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_null_schema_rejects_toml_value(
        r#"
        null_only = "not null"
        "#,
        SchemaPath(schema_path()),
    ) -> Err([tombi_validator::DiagnosticKind::AlwaysFails])
}

test_lint! {
    #[test]
    fn test_null_schema_rejects_array(
        r#"
        null_only = []
        "#,
        SchemaPath(schema_path()),
    ) -> Err([tombi_validator::DiagnosticKind::AlwaysFails])
}

test_lint! {
    #[test]
    fn test_null_schema_rejects_table(
        r#"
        [null_only]
        value = true
        "#,
        SchemaPath(schema_path()),
    ) -> Err([tombi_validator::DiagnosticKind::AlwaysFails])
}

test_lint! {
    #[test]
    fn test_const_null_schema_rejects_toml_value(
        r#"
        const_null_only = "not null"
        "#,
        SchemaPath(schema_path()),
    ) -> Err([tombi_validator::DiagnosticKind::AlwaysFails])
}

test_lint! {
    #[test]
    fn test_enum_null_schema_rejects_toml_value(
        r#"
        enum_null_only = "not null"
        "#,
        SchemaPath(schema_path()),
    ) -> Err([tombi_validator::DiagnosticKind::AlwaysFails])
}

test_lint! {
    #[test]
    fn test_one_of_reports_multiple_matches_despite_other_failed_branches(
        r#"
        mixed_branch_overlap = true
        "#,
        SchemaPath(schema_path()),
    ) -> Err([tombi_validator::DiagnosticKind::OneOfMultipleMatch {
        valid_count: 2,
        total_count: 3,
    }])
}

test_lint! {
    #[test]
    fn test_unsatisfiable_literal_additional_property_is_not_dropped(
        r#"
        [unsatisfiable_literal_properties]
        value = "anything"
        "#,
        SchemaPath(schema_path()),
    ) -> Err([tombi_validator::DiagnosticKind::AlwaysFails])
}

test_lint! {
    #[test]
    fn test_empty_enum_additional_property_is_not_dropped(
        r#"
        [unsatisfiable_empty_enum_properties]
        value = "anything"
        "#,
        SchemaPath(schema_path()),
    ) -> Err([tombi_validator::DiagnosticKind::AlwaysFails])
}

test_lint! {
    #[test]
    fn test_nested_one_of_failure_is_independent_of_disabled_diagnostic(
        r#"
        severity_independent_nested_one_of = true # tombi: lint.rules.one-of-multiple-match.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_disabled_boolean_const_does_not_change_one_of_result(
        r#"
        disabled_boolean_const_branch = false # tombi: lint.rules.const-value.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_type_mismatch_with_a_matching_value_is_unused(
        r#"
        disabled_boolean_const_branch = false # tombi: lint.rules.type-mismatch.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_type_mismatch_under_boolean_schema_is_unused(
        r#"
        boolean_schema_branch = 1 # tombi: lint.rules.type-mismatch.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_type_mismatch_on_dotted_keys_is_used(
        r#"
        object_one.foo = "text" # tombi: lint.rules.type-mismatch.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_disabled_type_mismatch_on_dotted_keys_with_a_matching_value_is_unused(
        r#"
        object_one.foo = 1 # tombi: lint.rules.type-mismatch.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_type_mismatch_on_table_header_is_used(
        r#"
        [object_one.foo] # tombi: lint.rules.type-mismatch.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_disabled_type_mismatch_on_table_header_before_its_parent_is_used(
        r#"
        [object_one.foo] # tombi: lint.rules.type-mismatch.disabled = true

        [object_one]
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_disabled_type_mismatch_on_table_header_with_a_matching_value_is_unused(
        r#"
        [object_one] # tombi: lint.rules.type-mismatch.disabled = true
        foo = 1
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_type_mismatch_under_property_names_is_used(
        r#"
        [property_names_branch]
        key = 1 # tombi: lint.rules.type-mismatch.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_disabled_type_mismatch_under_property_names_with_a_matching_value_is_unused(
        r#"
        [property_names_branch]
        key = "text" # tombi: lint.rules.type-mismatch.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_type_mismatch_in_adjacent_all_of_is_used(
        r#"
        adjacent_ref_type_mismatch = "text" # tombi: lint.rules.type-mismatch.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_disabled_type_mismatch_on_string_for_date_schema_is_used(
        r#"
        date_string = "2024-01-15" # tombi: lint.rules.type-mismatch.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_disabled_type_mismatch_on_date_for_date_schema_is_unused(
        r#"
        date_string = 2024-01-15 # tombi: lint.rules.type-mismatch.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_type_mismatch_used_only_by_the_key_is_used(
        r#"
        [integer_property_names]
        key = "text" # tombi: lint.rules.type-mismatch.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}

test_lint! {
    #[test]
    fn test_disabled_type_mismatch_in_table_body_after_its_child_is_unused(
        r#"
        [nested_table.child]

        [nested_table]
        # tombi: lint.rules.type-mismatch.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_used_type_mismatch_directive_keeps_deprecated_warning_of_parent(
        r#"
        [deprecated_table]
        foo = "text" # tombi: lint.rules.type-mismatch.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "jsonschema/deprecated", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_deprecated_string_with_condition_warns_once(
        r#"
        deprecated_conditional_string = "x-long"
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "jsonschema/deprecated", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_boolean_enum_does_not_change_one_of_result(
        r#"
        disabled_boolean_enum_branch = false # tombi: lint.rules.enum.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_integer_const_does_not_change_one_of_result(
        r#"
        disabled_integer_const_branch = 2 # tombi: lint.rules.const-value.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_integer_enum_does_not_change_one_of_result(
        r#"
        disabled_integer_enum_branch = 2 # tombi: lint.rules.enum.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_float_const_does_not_change_one_of_result(
        r#"
        disabled_float_const_branch = 2.5 # tombi: lint.rules.const-value.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_float_enum_does_not_change_one_of_result(
        r#"
        disabled_float_enum_branch = 2.5 # tombi: lint.rules.enum.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_number_const_with_integer_does_not_change_one_of_result(
        r#"
        disabled_number_const_integer_branch = 2 # tombi: lint.rules.const-value.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_float_const_uses_exact_json_number_equality(
        r#"
        exact_float_const = 0.3
        "#,
        SchemaPath(schema_path()),
    ) -> Err([tombi_validator::DiagnosticKind::Const {
        expected: "0.30000000000000004".to_string(),
        actual: "0.3".to_string(),
    }])
}

test_lint! {
    #[test]
    fn test_disabled_string_min_length_does_not_change_one_of_result(
        r#"
        disabled_string_min_branch = "x" # tombi: lint.rules.string-min-length.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_integer_maximum_does_not_change_one_of_result(
        r#"
        disabled_integer_maximum_branch = 2 # tombi: lint.rules.integer-maximum.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_float_maximum_does_not_change_one_of_result(
        r#"
        disabled_float_maximum_branch = 2.5 # tombi: lint.rules.float-maximum.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_offset_date_time_const_does_not_change_one_of_result(
        r#"
        disabled_offset_date_time_const_branch = 2024-01-02T00:00:00Z # tombi: lint.rules.const-value.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_local_date_time_const_does_not_change_one_of_result(
        r#"
        disabled_local_date_time_const_branch = 2024-01-02T00:00:00 # tombi: lint.rules.const-value.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_local_date_const_does_not_change_one_of_result(
        r#"
        disabled_local_date_const_branch = 2024-01-02 # tombi: lint.rules.const-value.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_local_time_const_does_not_change_one_of_result(
        r#"
        disabled_local_time_const_branch = 00:00:01 # tombi: lint.rules.const-value.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_array_min_items_does_not_change_one_of_result(
        r#"
        disabled_array_min_branch = [1] # tombi: lint.rules.array-min-values.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_table_min_properties_does_not_change_one_of_result(
        r#"
        # tombi: lint.rules.table-min-keys.disabled = true
        disabled_table_min_branch = {}
        "#,
        SchemaPath(schema_path()),
    ) -> Diagnostics([
        { code: "comment/unused-noqa", level: tombi_diagnostic::Level::WARNING }
    ])
}

test_lint! {
    #[test]
    fn test_disabled_not_diagnostic_does_not_change_one_of_result(
        r#"
        disabled_not_branch = true # tombi: lint.rules.not-schema-match.disabled = true
        "#,
        SchemaPath(schema_path()),
    ) -> Ok(_)
}
