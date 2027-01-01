use itertools::Itertools;
use tombi_comment_directive::value::{IntegerCommonFormatRules, IntegerCommonLintRules};
use tombi_future::{BoxFuture, Boxable};
use tombi_json_value::Number;
use tombi_schema_store::SchemaView;
use tombi_severity_level::SeverityLevelDefaultError;

use crate::{
    comment_directive::get_tombi_key_table_value_rules_and_diagnostics,
    validate::{
        check_exclusive_maximum, check_exclusive_minimum, check_maximum, check_minimum,
        handle_anything_schema, handle_deprecated_value, handle_nothing_schema, handle_unused_noqa,
        is_multiple_of_with_tolerance, validate_adjacent_applicators,
    },
};

use super::{Validate, validate_all_of, validate_any_of, validate_one_of};

impl Validate for tombi_document_tree_syntax::Integer {
    fn validate<'a: 'b, 'b>(
        &'a self,
        accessors: &'a [tombi_schema_store::Accessor],
        current_schema: Option<&'a tombi_schema_store::CurrentSchema<'a>>,
        schema_context: &'a tombi_schema_store::SchemaContext,
    ) -> BoxFuture<'b, Result<crate::Valid, crate::Invalid>> {
        async move {
            if let Some(projected_schema) = crate::validate::project_current_schema_for_value(
                self,
                current_schema,
                schema_context,
            ) {
                return self
                    .validate(accessors, Some(&projected_schema), schema_context)
                    .await;
            }

            let (lint_rules, mut lint_rules_diagnostics) =
                get_tombi_key_table_value_rules_and_diagnostics::<
                    IntegerCommonFormatRules,
                    IntegerCommonLintRules,
                >(self.comment_directives(), accessors)
                .await;

            crate::validate::handle_unused_type_mismatch_noqa(
                &mut lint_rules_diagnostics,
                current_schema,
                self.comment_directives(),
                lint_rules.as_ref().map(|rules| &rules.common),
            );
            let result = if let Some(current_schema) = current_schema {
                match current_schema.schema_view.as_ref() {
                    tombi_schema_store::SchemaView::Integer(integer_schema) => {
                        validate_integer_schema(
                            self,
                            accessors,
                            integer_schema,
                            current_schema,
                            schema_context,
                            self.comment_directives()
                                .map(|directives| directives.cloned().collect_vec())
                                .as_deref(),
                            lint_rules.as_ref(),
                        )
                        .await
                    }
                    tombi_schema_store::SchemaView::Float(float_schema) => {
                        validate_float_schema_for_integer(
                            self,
                            accessors,
                            float_schema,
                            current_schema,
                            schema_context,
                            self.comment_directives()
                                .map(|directives| directives.cloned().collect_vec())
                                .as_deref(),
                            lint_rules.as_ref(),
                        )
                        .await
                    }
                    tombi_schema_store::SchemaView::OneOf(one_of_schema) => {
                        validate_one_of(
                            self,
                            accessors,
                            one_of_schema,
                            current_schema,
                            schema_context,
                            self.comment_directives()
                                .map(|directives| directives.cloned().collect_vec())
                                .as_deref(),
                            lint_rules.as_ref().map(|rules| &rules.common),
                        )
                        .await
                    }
                    tombi_schema_store::SchemaView::AnyOf(any_of_schema) => {
                        validate_any_of(
                            self,
                            accessors,
                            any_of_schema,
                            current_schema,
                            schema_context,
                            self.comment_directives()
                                .map(|directives| directives.cloned().collect_vec())
                                .as_deref(),
                            lint_rules.as_ref().map(|rules| &rules.common),
                        )
                        .await
                    }
                    tombi_schema_store::SchemaView::AllOf(all_of_schema) => {
                        validate_all_of(
                            self,
                            accessors,
                            all_of_schema,
                            current_schema,
                            schema_context,
                            self.comment_directives()
                                .map(|directives| directives.cloned().collect_vec())
                                .as_deref(),
                            lint_rules.as_ref().map(|rules| &rules.common),
                        )
                        .await
                    }
                    SchemaView::Null => handle_nothing_schema(self),
                    SchemaView::Anything(_) => handle_anything_schema(self),
                    SchemaView::Nothing(_) => handle_nothing_schema(self),
                    _ => {
                        crate::validate::validate_mismatched_schema(
                            self,
                            accessors,
                            current_schema,
                            schema_context,
                            self.comment_directives()
                                .map(|directives| directives.cloned().collect_vec())
                                .as_deref(),
                            lint_rules.as_ref().map(|rules| &rules.common),
                        )
                        .await
                    }
                }
            } else {
                Ok(crate::Valid::new())
            };

            crate::validate::with_lint_diagnostics(result, lint_rules_diagnostics)
        }
        .boxed()
    }
}

#[allow(clippy::result_large_err)]
async fn validate_integer_schema(
    integer_value: &tombi_document_tree_syntax::Integer,
    accessors: &[tombi_schema_store::Accessor],
    integer_schema: &tombi_schema_store::IntegerSchema,
    current_schema: &tombi_schema_store::CurrentSchema<'_>,
    schema_context: &tombi_schema_store::SchemaContext<'_>,
    comment_directives: Option<&[tombi_ast_syntax::TombiValueCommentDirective]>,
    lint_rules: Option<&IntegerCommonLintRules>,
) -> Result<crate::Valid, crate::Invalid> {
    let mut diagnostics = vec![];
    let mut assertion_failed = false;
    let mut match_evidence = Box::<crate::MatchEvidence>::default();
    let value = integer_value.value();
    let span = integer_value.span();

    if let Some(const_value) = &integer_schema.const_value {
        let matched = value == *const_value;
        match_evidence.mark_root_value_assertion(matched, true);
        if !matched {
            assertion_failed = true;
            let level = lint_rules
                .map(|rules| &rules.common)
                .and_then(|rules| {
                    rules
                        .const_value
                        .as_ref()
                        .map(SeverityLevelDefaultError::from)
                })
                .unwrap_or_default();

            crate::Diagnostic {
                kind: Box::new(crate::DiagnosticKind::Const {
                    expected: const_value.to_string(),
                    actual: value.to_string(),
                }),
                span,
            }
            .push_diagnostic_with_level(level, &mut diagnostics);
        }
    } else if lint_rules
        .and_then(|rules| rules.common.const_value.as_ref())
        .and_then(|rules| rules.disabled)
        == Some(true)
    {
        handle_unused_noqa(
            &mut diagnostics,
            integer_value.comment_directives(),
            lint_rules.as_ref().map(|rules| &rules.common),
            "const-value",
        );
    }

    if let Some(r#enum) = &integer_schema.r#enum {
        let matched = r#enum.contains(&value);
        match_evidence.mark_root_value_assertion(matched, r#enum.len() == 1);
        if !matched {
            assertion_failed = true;
            let level = lint_rules
                .map(|rules| &rules.common)
                .and_then(|rules| rules.r#enum().map(SeverityLevelDefaultError::from))
                .unwrap_or_default();

            crate::Diagnostic {
                kind: Box::new(crate::DiagnosticKind::Enum {
                    expected: r#enum.iter().map(ToString::to_string).collect(),
                    actual: value.to_string(),
                }),
                span,
            }
            .push_diagnostic_with_level(level, &mut diagnostics);
        }
    } else if lint_rules
        .and_then(|rules| rules.common.r#enum())
        .and_then(|rules| rules.disabled)
        == Some(true)
    {
        handle_unused_noqa(
            &mut diagnostics,
            integer_value.comment_directives(),
            lint_rules.as_ref().map(|rules| &rules.common),
            "enum",
        );
    }

    let maximum_violation = match &integer_schema.maximum {
        Some(Number::Integer(maximum)) if !check_maximum(&value, maximum) => {
            Some(crate::DiagnosticKind::IntegerMaximum {
                maximum: *maximum,
                actual: value,
            })
        }
        Some(Number::Float(maximum)) if !check_maximum(&(value as f64), maximum) => {
            Some(crate::DiagnosticKind::IntegerFloatMaximum {
                maximum: *maximum,
                actual: value,
            })
        }
        _ => None,
    };
    if let Some(kind) = maximum_violation {
        assertion_failed = true;
        let level = lint_rules
            .map(|rules| &rules.value)
            .and_then(|rules| {
                rules
                    .integer_maximum
                    .as_ref()
                    .map(SeverityLevelDefaultError::from)
            })
            .unwrap_or_default();

        crate::Diagnostic {
            kind: Box::new(kind),
            span,
        }
        .push_diagnostic_with_level(level, &mut diagnostics);
    } else if lint_rules
        .and_then(|rules| rules.value.integer_maximum.as_ref())
        .and_then(|rules| rules.disabled)
        == Some(true)
    {
        handle_unused_noqa(
            &mut diagnostics,
            integer_value.comment_directives(),
            lint_rules.as_ref().map(|rules| &rules.common),
            "integer-maximum",
        );
    }

    let minimum_violation = match &integer_schema.minimum {
        Some(Number::Integer(minimum)) if !check_minimum(&value, minimum) => {
            Some(crate::DiagnosticKind::IntegerMinimum {
                minimum: *minimum,
                actual: value,
            })
        }
        Some(Number::Float(minimum)) if !check_minimum(&(value as f64), minimum) => {
            Some(crate::DiagnosticKind::IntegerFloatMinimum {
                minimum: *minimum,
                actual: value,
            })
        }
        _ => None,
    };
    if let Some(kind) = minimum_violation {
        assertion_failed = true;
        let level = lint_rules
            .map(|rules| &rules.value)
            .and_then(|rules| {
                rules
                    .integer_minimum
                    .as_ref()
                    .map(SeverityLevelDefaultError::from)
            })
            .unwrap_or_default();

        crate::Diagnostic {
            kind: Box::new(kind),
            span,
        }
        .push_diagnostic_with_level(level, &mut diagnostics);
    } else if lint_rules
        .and_then(|rules| rules.value.integer_minimum.as_ref())
        .and_then(|rules| rules.disabled)
        == Some(true)
    {
        handle_unused_noqa(
            &mut diagnostics,
            integer_value.comment_directives(),
            lint_rules.as_ref().map(|rules| &rules.common),
            "integer-minimum",
        );
    }

    let exclusive_maximum_violation = match &integer_schema.exclusive_maximum {
        Some(Number::Integer(exclusive_maximum))
            if !check_exclusive_maximum(&value, exclusive_maximum) =>
        {
            Some(crate::DiagnosticKind::IntegerExclusiveMaximum {
                exclusive_maximum: *exclusive_maximum,
                actual: value,
            })
        }
        Some(Number::Float(exclusive_maximum))
            if !check_exclusive_maximum(&(value as f64), exclusive_maximum) =>
        {
            Some(crate::DiagnosticKind::IntegerFloatExclusiveMaximum {
                exclusive_maximum: *exclusive_maximum,
                actual: value,
            })
        }
        _ => None,
    };
    if let Some(kind) = exclusive_maximum_violation {
        assertion_failed = true;
        let level = lint_rules
            .map(|rules| &rules.value)
            .and_then(|rules| {
                rules
                    .integer_exclusive_maximum
                    .as_ref()
                    .map(SeverityLevelDefaultError::from)
            })
            .unwrap_or_default();

        crate::Diagnostic {
            kind: Box::new(kind),
            span,
        }
        .push_diagnostic_with_level(level, &mut diagnostics);
    } else if lint_rules
        .and_then(|rules| rules.value.integer_exclusive_maximum.as_ref())
        .and_then(|rules| rules.disabled)
        == Some(true)
    {
        handle_unused_noqa(
            &mut diagnostics,
            integer_value.comment_directives(),
            lint_rules.as_ref().map(|rules| &rules.common),
            "integer-exclusive-maximum",
        );
    }

    let exclusive_minimum_violation = match &integer_schema.exclusive_minimum {
        Some(Number::Integer(exclusive_minimum))
            if !check_exclusive_minimum(&value, exclusive_minimum) =>
        {
            Some(crate::DiagnosticKind::IntegerExclusiveMinimum {
                exclusive_minimum: *exclusive_minimum,
                actual: value,
            })
        }
        Some(Number::Float(exclusive_minimum))
            if !check_exclusive_minimum(&(value as f64), exclusive_minimum) =>
        {
            Some(crate::DiagnosticKind::IntegerFloatExclusiveMinimum {
                exclusive_minimum: *exclusive_minimum,
                actual: value,
            })
        }
        _ => None,
    };
    if let Some(kind) = exclusive_minimum_violation {
        assertion_failed = true;
        let level = lint_rules
            .map(|rules| &rules.value)
            .and_then(|rules| {
                rules
                    .integer_exclusive_minimum
                    .as_ref()
                    .map(SeverityLevelDefaultError::from)
            })
            .unwrap_or_default();

        crate::Diagnostic {
            kind: Box::new(kind),
            span,
        }
        .push_diagnostic_with_level(level, &mut diagnostics);
    } else if lint_rules
        .and_then(|rules| rules.value.integer_exclusive_minimum.as_ref())
        .and_then(|rules| rules.disabled)
        == Some(true)
    {
        handle_unused_noqa(
            &mut diagnostics,
            integer_value.comment_directives(),
            lint_rules.as_ref().map(|rules| &rules.common),
            "integer-exclusive-minimum",
        );
    }

    let multiple_of_violation = match &integer_schema.multiple_of {
        Some(Number::Integer(multiple_of))
            if value.checked_rem(*multiple_of).is_some_and(|rem| rem != 0) =>
        {
            Some(crate::DiagnosticKind::IntegerMultipleOf {
                multiple_of: *multiple_of,
                actual: value,
            })
        }
        Some(Number::Float(multiple_of))
            if !is_multiple_of_with_tolerance(value as f64, *multiple_of) =>
        {
            Some(crate::DiagnosticKind::IntegerFloatMultipleOf {
                multiple_of: *multiple_of,
                actual: value,
            })
        }
        _ => None,
    };
    if let Some(kind) = multiple_of_violation {
        assertion_failed = true;
        let level = lint_rules
            .map(|rules| &rules.value)
            .and_then(|rules| {
                rules
                    .integer_multiple_of
                    .as_ref()
                    .map(SeverityLevelDefaultError::from)
            })
            .unwrap_or_default();

        crate::Diagnostic {
            kind: Box::new(kind),
            span,
        }
        .push_diagnostic_with_level(level, &mut diagnostics);
    } else if lint_rules
        .and_then(|rules| rules.value.integer_multiple_of.as_ref())
        .and_then(|rules| rules.disabled)
        == Some(true)
    {
        handle_unused_noqa(
            &mut diagnostics,
            integer_value.comment_directives(),
            lint_rules.as_ref().map(|rules| &rules.common),
            "integer-multiple-of",
        );
    }

    if diagnostics.is_empty() {
        handle_deprecated_value(
            &mut diagnostics,
            integer_schema.deprecation.as_ref(),
            accessors,
            integer_value,
            Some(current_schema),
            schema_context,
            integer_value.comment_directives(),
            lint_rules.as_ref().map(|rules| &rules.common),
        );
    }

    let base_result = if diagnostics.is_empty() && !assertion_failed {
        let mut valid = crate::Valid::new();
        valid.match_evidence = match_evidence;
        Ok(valid)
    } else {
        Err(crate::Invalid {
            assertion_failed,
            match_evidence,
            diagnostics,
            local_evaluated_locations: Default::default(),
        })
    };

    crate::validate::merge_validation_results(
        base_result,
        validate_adjacent_applicators(
            integer_value,
            accessors,
            integer_schema.one_of.as_deref(),
            integer_schema.any_of.as_deref(),
            integer_schema.all_of.as_deref(),
            integer_schema.not.as_deref(),
            current_schema,
            schema_context,
            comment_directives,
            lint_rules.map(|rules| &rules.common),
        )
        .await,
    )
}

#[allow(clippy::result_large_err)]
async fn validate_float_schema_for_integer(
    integer_value: &tombi_document_tree_syntax::Integer,
    accessors: &[tombi_schema_store::Accessor],
    float_schema: &tombi_schema_store::FloatSchema,
    current_schema: &tombi_schema_store::CurrentSchema<'_>,
    schema_context: &tombi_schema_store::SchemaContext<'_>,
    comment_directives: Option<&[tombi_ast_syntax::TombiValueCommentDirective]>,
    lint_rules: Option<&IntegerCommonLintRules>,
) -> Result<crate::Valid, crate::Invalid> {
    let mut diagnostics = vec![];
    let mut assertion_failed = false;
    let mut match_evidence = Box::<crate::MatchEvidence>::default();
    let value = integer_value.value() as f64;
    let span = integer_value.span();

    if let Some(const_value) = &float_schema.const_value {
        let matched = value == *const_value;
        match_evidence.mark_root_value_assertion(matched, true);
        if !matched {
            assertion_failed = true;
            let level = lint_rules
                .map(|rules| &rules.common)
                .and_then(|rules| {
                    rules
                        .const_value
                        .as_ref()
                        .map(SeverityLevelDefaultError::from)
                })
                .unwrap_or_default();

            crate::Diagnostic {
                kind: Box::new(crate::DiagnosticKind::Const {
                    expected: const_value.to_string(),
                    actual: value.to_string(),
                }),
                span,
            }
            .push_diagnostic_with_level(level, &mut diagnostics);
        }
    }

    if let Some(r#enum) = &float_schema.r#enum {
        let matched = r#enum.contains(&value);
        match_evidence.mark_root_value_assertion(matched, r#enum.len() == 1);
        if !matched {
            assertion_failed = true;
            let level = lint_rules
                .map(|rules| &rules.common)
                .and_then(|rules| rules.r#enum().map(SeverityLevelDefaultError::from))
                .unwrap_or_default();

            crate::Diagnostic {
                kind: Box::new(crate::DiagnosticKind::Enum {
                    expected: r#enum.iter().map(ToString::to_string).collect(),
                    actual: value.to_string(),
                }),
                span,
            }
            .push_diagnostic_with_level(level, &mut diagnostics);
        }
    }

    if let Some(maximum) = &float_schema.maximum
        && !check_maximum(&value, maximum)
    {
        assertion_failed = true;
        let level = lint_rules
            .map(|rules| &rules.value)
            .and_then(|rules| {
                rules
                    .integer_maximum
                    .as_ref()
                    .map(SeverityLevelDefaultError::from)
            })
            .unwrap_or_default();

        crate::Diagnostic {
            kind: Box::new(crate::DiagnosticKind::IntegerFloatMaximum {
                maximum: *maximum,
                actual: integer_value.value(),
            }),
            span,
        }
        .push_diagnostic_with_level(level, &mut diagnostics);
    }

    if let Some(minimum) = &float_schema.minimum
        && !check_minimum(&value, minimum)
    {
        assertion_failed = true;
        let level = lint_rules
            .map(|rules| &rules.value)
            .and_then(|rules| {
                rules
                    .integer_minimum
                    .as_ref()
                    .map(SeverityLevelDefaultError::from)
            })
            .unwrap_or_default();

        crate::Diagnostic {
            kind: Box::new(crate::DiagnosticKind::IntegerFloatMinimum {
                minimum: *minimum,
                actual: integer_value.value(),
            }),
            span,
        }
        .push_diagnostic_with_level(level, &mut diagnostics);
    }

    if let Some(exclusive_maximum) = &float_schema.exclusive_maximum
        && !check_exclusive_maximum(&value, exclusive_maximum)
    {
        assertion_failed = true;
        let level = lint_rules
            .map(|rules| &rules.value)
            .and_then(|rules| {
                rules
                    .integer_exclusive_maximum
                    .as_ref()
                    .map(SeverityLevelDefaultError::from)
            })
            .unwrap_or_default();

        crate::Diagnostic {
            kind: Box::new(crate::DiagnosticKind::IntegerFloatExclusiveMaximum {
                exclusive_maximum: *exclusive_maximum,
                actual: integer_value.value(),
            }),
            span,
        }
        .push_diagnostic_with_level(level, &mut diagnostics);
    }

    if let Some(exclusive_minimum) = &float_schema.exclusive_minimum
        && !check_exclusive_minimum(&value, exclusive_minimum)
    {
        assertion_failed = true;
        let level = lint_rules
            .map(|rules| &rules.value)
            .and_then(|rules| {
                rules
                    .integer_exclusive_minimum
                    .as_ref()
                    .map(SeverityLevelDefaultError::from)
            })
            .unwrap_or_default();

        crate::Diagnostic {
            kind: Box::new(crate::DiagnosticKind::IntegerFloatExclusiveMinimum {
                exclusive_minimum: *exclusive_minimum,
                actual: integer_value.value(),
            }),
            span,
        }
        .push_diagnostic_with_level(level, &mut diagnostics);
    }

    if let Some(multiple_of) = &float_schema.multiple_of
        && *multiple_of > 0.0
        && !is_multiple_of_with_tolerance(value, *multiple_of)
    {
        assertion_failed = true;
        let level = lint_rules
            .map(|rules| &rules.value)
            .and_then(|rules| {
                rules
                    .integer_multiple_of
                    .as_ref()
                    .map(SeverityLevelDefaultError::from)
            })
            .unwrap_or_default();

        crate::Diagnostic {
            kind: Box::new(crate::DiagnosticKind::IntegerFloatMultipleOf {
                multiple_of: *multiple_of,
                actual: integer_value.value(),
            }),
            span,
        }
        .push_diagnostic_with_level(level, &mut diagnostics);
    }

    if diagnostics.is_empty() {
        handle_deprecated_value(
            &mut diagnostics,
            float_schema.deprecation.as_ref(),
            accessors,
            integer_value,
            Some(current_schema),
            schema_context,
            integer_value.comment_directives(),
            lint_rules.as_ref().map(|rules| &rules.common),
        );
    }

    let base_result = if diagnostics.is_empty() && !assertion_failed {
        let mut valid = crate::Valid::new();
        valid.match_evidence = match_evidence;
        Ok(valid)
    } else {
        Err(crate::Invalid {
            assertion_failed,
            match_evidence,
            diagnostics,
            local_evaluated_locations: Default::default(),
        })
    };

    crate::validate::merge_validation_results(
        base_result,
        validate_adjacent_applicators(
            integer_value,
            accessors,
            float_schema.one_of.as_deref(),
            float_schema.any_of.as_deref(),
            float_schema.all_of.as_deref(),
            float_schema.not.as_deref(),
            current_schema,
            schema_context,
            comment_directives,
            lint_rules.map(|rules| &rules.common),
        )
        .await,
    )
}
