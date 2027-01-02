use itertools::Itertools;
use tombi_comment_directive::value::ArrayCommonLintRules;
use tombi_future::{BoxFuture, Boxable};
use tombi_schema_store::{CurrentSchema, SchemaView};
use tombi_severity_level::SeverityLevelDefaultError;

use crate::{
    comment_directive::get_tombi_array_comment_directive_and_diagnostics,
    validate::{
        handle_anything_schema, handle_deprecated, handle_nothing_schema, handle_unused_noqa,
        if_then_else::validate_if_then_else, is_assertion_success, merge_validation_results,
        validate_adjacent_applicators,
    },
};

use super::{Validate, validate_all_of, validate_any_of, validate_one_of};

impl Validate for tombi_document_tree_syntax::Array<'_> {
    fn validate<'a: 'b, 'b>(
        &'a self,
        accessors: &'a [tombi_schema_store::Accessor],
        current_schema: Option<&'a CurrentSchema<'a>>,
        schema_context: &'a tombi_schema_store::SchemaContext,
    ) -> BoxFuture<'b, Result<crate::Valid, crate::Invalid>> {
        let comment_directives = self
            .comment_directives()
            .map(|directives| directives.cloned().collect_vec());

        async move {
            if let Some(Ok(current_schema)) = schema_context
                .get_subschema(accessors, current_schema)
                .await
            {
                return self
                    .validate(accessors, Some(&current_schema), schema_context)
                    .await;
            }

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
                get_tombi_array_comment_directive_and_diagnostics(self, accessors).await;

            crate::validate::handle_unused_type_mismatch_noqa(
                &mut lint_rules_diagnostics,
                current_schema,
                self.comment_directives(),
                lint_rules.as_ref().map(|rules| &rules.common),
            );
            let result = if let Some(current_schema) = current_schema {
                match current_schema.schema_view.as_ref() {
                    SchemaView::Array(array_schema) => {
                        validate_array(
                            self,
                            accessors,
                            array_schema,
                            current_schema,
                            schema_context,
                            comment_directives.as_deref(),
                            lint_rules.as_ref(),
                        )
                        .await
                    }
                    SchemaView::OneOf(one_of_schema) => {
                        validate_one_of(
                            self,
                            accessors,
                            one_of_schema,
                            current_schema,
                            schema_context,
                            comment_directives.as_deref(),
                            lint_rules.as_ref().map(|rules| &rules.common),
                        )
                        .await
                    }
                    SchemaView::AnyOf(any_of_schema) => {
                        validate_any_of(
                            self,
                            accessors,
                            any_of_schema,
                            current_schema,
                            schema_context,
                            comment_directives.as_deref(),
                            lint_rules.as_ref().map(|rules| &rules.common),
                        )
                        .await
                    }
                    SchemaView::AllOf(all_of_schema) => {
                        validate_all_of(
                            self,
                            accessors,
                            all_of_schema,
                            current_schema,
                            schema_context,
                            comment_directives.as_deref(),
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
                            comment_directives.as_deref(),
                            lint_rules.as_ref().map(|rules| &rules.common),
                        )
                        .await
                    }
                }
            } else {
                validate_array_without_schema(self, accessors, schema_context).await
            };

            crate::validate::with_lint_diagnostics(result, lint_rules_diagnostics)
        }
        .boxed()
    }
}

#[allow(clippy::result_large_err)]
async fn validate_array(
    array_value: &tombi_document_tree_syntax::Array<'_>,
    accessors: &[tombi_schema_store::Accessor],
    array_schema: &tombi_schema_store::ArraySchema,
    current_schema: &CurrentSchema<'_>,
    schema_context: &tombi_schema_store::SchemaContext<'_>,
    comment_directives: Option<&[tombi_ast_syntax::TombiValueCommentDirective]>,
    lint_rules: Option<&ArrayCommonLintRules>,
) -> Result<crate::Valid, crate::Invalid> {
    let mut total_diagnostics = vec![];
    let mut assertion_failed = false;
    let common_rules = lint_rules.map(|rules| &rules.common);
    let mut validation_result = crate::Valid::new();
    let mut evaluated = vec![false; array_value.values().len()];
    let has_unevaluated_items = array_schema.unevaluated_items_schema.is_some()
        || array_schema.unevaluated_items == Some(false);

    if let Some(if_then_else_schema) = array_schema.if_then_else.as_ref() {
        let result = validate_if_then_else(
            array_value,
            accessors,
            if_then_else_schema,
            current_schema,
            schema_context,
            common_rules,
        )
        .await;

        if let Some(error) = validation_result.merge_result_keeping_annotations(result) {
            assertion_failed |= error.assertion_failed;
            validation_result
                .match_evidence
                .merge_from(*error.match_evidence);
            total_diagnostics.extend(error.diagnostics);
        }
    }

    let adjacent_result = validate_adjacent_applicators(
        array_value,
        accessors,
        array_schema.one_of.as_deref(),
        array_schema.any_of.as_deref(),
        array_schema.all_of.as_deref(),
        array_schema.not.as_deref(),
        current_schema,
        schema_context,
        comment_directives,
        lint_rules.map(|rules| &rules.common),
    )
    .await;
    let adjacent_evaluated = match &adjacent_result {
        Ok(result) => Some(result),
        Err(error) if !error.assertion_failed => Some(&error.local_evaluated_locations),
        Err(_) => None,
    };
    if let Some(adjacent_evaluated) = adjacent_evaluated {
        for index in &adjacent_evaluated.indices {
            if let Some(evaluated) = evaluated.get_mut(*index) {
                *evaluated = true;
            }
        }
    }
    for index in &validation_result.indices {
        if let Some(evaluated) = evaluated.get_mut(*index) {
            *evaluated = true;
        }
    }

    if let Some(prefix_items) = &array_schema.prefix_items {
        // Resolve the overflow schema once before the loop.
        // 2020-12: items acts as additionalItems when prefixItems is present.
        let overflow_schema = if array_value.values().len() > prefix_items.len() {
            match array_schema
                .additional_items_schema
                .as_ref()
                .or(array_schema.items.as_ref())
            {
                Some(overflow_item) => {
                    match tombi_schema_store::resolve_schema_item_in_scope(
                        overflow_item,
                        current_schema.schema_base_uri.clone(),
                        current_schema.definitions.clone(),
                        current_schema.strict,
                        schema_context.store,
                        Some(&current_schema.dynamic_scope),
                    )
                    .await
                    {
                        Ok(overflow_schema) => overflow_schema,
                        Err(err) => {
                            if let Some(diagnostic) = crate::validate::schema_resolution_diagnostic(
                                &err,
                                array_value.span(),
                                common_rules,
                            ) {
                                total_diagnostics.push(diagnostic);
                            }
                            None
                        }
                    }
                }
                None => None,
            }
        } else {
            None
        };

        // Tuple validation: validate each element against its positional schema
        for (index, value) in array_value.values().iter().enumerate() {
            let new_accessors = accessors
                .iter()
                .cloned()
                .chain(std::iter::once(tombi_schema_store::Accessor::Index(index)))
                .collect_vec();

            if index < prefix_items.len() {
                evaluated[index] = true;
                match tombi_schema_store::resolve_schema_item_in_scope(
                    &prefix_items[index],
                    current_schema.schema_base_uri.clone(),
                    current_schema.definitions.clone(),
                    current_schema.strict,
                    schema_context.store,
                    Some(&current_schema.dynamic_scope),
                )
                .await
                {
                    Ok(Some(item_schema)) => {
                        let result = value
                            .validate(&new_accessors, Some(&item_schema), schema_context)
                            .await;
                        let value_matched = is_assertion_success(&result);
                        let child_evidence = crate::validate::match_evidence(&result);
                        if child_evidence.root_singleton_matched() {
                            validation_result
                                .match_evidence
                                .mark_primary_value(new_accessors.clone());
                        }
                        validation_result
                            .match_evidence
                            .mark_declared_child(new_accessors.clone(), value_matched);
                        validation_result
                            .match_evidence
                            .merge_descendant_from(child_evidence);
                        if let Err(crate::Invalid {
                            assertion_failed: child_assertion_failed,
                            diagnostics,
                            ..
                        }) = result
                        {
                            assertion_failed |= child_assertion_failed;
                            total_diagnostics.extend(diagnostics);
                        }
                    }
                    Ok(None) => {}
                    Err(err) => {
                        if let Some(diagnostic) = crate::validate::schema_resolution_diagnostic(
                            &err,
                            value.span(),
                            common_rules,
                        ) {
                            total_diagnostics.push(diagnostic);
                        }
                    }
                }
            } else if let Some(overflow) = &overflow_schema {
                evaluated[index] = true;
                let result = value
                    .validate(&new_accessors, Some(overflow), schema_context)
                    .await;
                if is_assertion_success(&result) {
                    validation_result
                        .match_evidence
                        .mark_fallback_child_value(new_accessors.clone());
                }
                validation_result
                    .match_evidence
                    .merge_descendant_from(crate::validate::match_evidence(&result));
                if let Err(crate::Invalid {
                    assertion_failed: child_assertion_failed,
                    diagnostics,
                    ..
                }) = result
                {
                    assertion_failed |= child_assertion_failed;
                    total_diagnostics.extend(diagnostics);
                }
            } else if array_schema.additional_items == Some(false) {
                assertion_failed = true;
                if has_unevaluated_items {
                    evaluated[index] = true;
                }
                crate::Diagnostic {
                    kind: Box::new(crate::DiagnosticKind::ArrayAdditionalItems {
                        max_items: prefix_items.len(),
                    }),
                    span: value.span(),
                }
                .push_diagnostic_with_level(
                    SeverityLevelDefaultError::default(),
                    &mut total_diagnostics,
                );
            } else if array_schema.additional_items == Some(true) {
                // Allowed by `true`, which also counts as evaluated
                evaluated[index] = true;
            }
        }
    } else if let Some(items) = &array_schema.items {
        // Single schema for all items
        match tombi_schema_store::resolve_schema_item_in_scope(
            items,
            current_schema.schema_base_uri.clone(),
            current_schema.definitions.clone(),
            current_schema.strict,
            schema_context.store,
            Some(&current_schema.dynamic_scope),
        )
        .await
        {
            Ok(Some(current_schema)) => {
                for (index, value) in array_value.values().iter().enumerate() {
                    evaluated[index] = true;
                    let new_accessors = accessors
                        .iter()
                        .cloned()
                        .chain(std::iter::once(tombi_schema_store::Accessor::Index(index)))
                        .collect_vec();

                    let result = value
                        .validate(&new_accessors, Some(&current_schema), schema_context)
                        .await;
                    if is_assertion_success(&result) {
                        validation_result
                            .match_evidence
                            .mark_fallback_child_value(new_accessors.clone());
                    }
                    validation_result
                        .match_evidence
                        .merge_descendant_from(crate::validate::match_evidence(&result));
                    if let Err(crate::Invalid {
                        assertion_failed: child_assertion_failed,
                        diagnostics,
                        ..
                    }) = result
                    {
                        assertion_failed |= child_assertion_failed;
                        total_diagnostics.extend(diagnostics);
                    }
                }
            }
            Ok(None) => {}
            Err(err) => {
                if let Some(diagnostic) = crate::validate::schema_resolution_diagnostic(
                    &err,
                    array_value.span(),
                    common_rules,
                ) {
                    total_diagnostics.push(diagnostic);
                }
            }
        }
    }

    let contains_schema = match &array_schema.contains {
        Some(contains) => match tombi_schema_store::resolve_schema_item_in_scope(
            contains,
            current_schema.schema_base_uri.clone(),
            current_schema.definitions.clone(),
            current_schema.strict,
            schema_context.store,
            Some(&current_schema.dynamic_scope),
        )
        .await
        {
            Ok(contains_schema) => contains_schema,
            Err(err) => {
                if let Some(diagnostic) = crate::validate::schema_resolution_diagnostic(
                    &err,
                    array_value.span(),
                    common_rules,
                ) {
                    total_diagnostics.push(diagnostic);
                }
                None
            }
        },
        None => None,
    };

    if let Some(contains_schema) = contains_schema {
        let min_contains = array_schema.min_contains.unwrap_or(1);
        let max_contains = array_schema.max_contains;
        let needs_full_count = max_contains.is_some() || has_unevaluated_items;
        let mut contains_evaluated = vec![false; array_value.values().len()];

        let mut match_count = 0usize;
        for (index, value) in array_value.values().iter().enumerate() {
            let new_accessors = accessors
                .iter()
                .cloned()
                .chain(std::iter::once(tombi_schema_store::Accessor::Index(index)))
                .collect_vec();

            let result = value
                .validate(&new_accessors, Some(&contains_schema), schema_context)
                .await;
            if is_assertion_success(&result) {
                contains_evaluated[index] = true;
                match_count += 1;
                if !needs_full_count && match_count >= min_contains {
                    break;
                }
            }
        }

        if match_count < min_contains {
            assertion_failed = true;
            if array_schema.min_contains.is_some() {
                crate::Diagnostic {
                    kind: Box::new(crate::DiagnosticKind::ArrayMinContains {
                        min_contains,
                        actual: match_count,
                    }),
                    span: array_value.span(),
                }
                .push_diagnostic_with_level(
                    SeverityLevelDefaultError::default(),
                    &mut total_diagnostics,
                );
            } else {
                crate::Diagnostic {
                    kind: Box::new(crate::DiagnosticKind::ArrayContains),
                    span: array_value.span(),
                }
                .push_diagnostic_with_level(
                    SeverityLevelDefaultError::default(),
                    &mut total_diagnostics,
                );
            }
        }

        if let Some(max) = max_contains
            && match_count > max
        {
            assertion_failed = true;
            crate::Diagnostic {
                kind: Box::new(crate::DiagnosticKind::ArrayMaxContains {
                    max_contains: max,
                    actual: match_count,
                }),
                span: array_value.span(),
            }
            .push_diagnostic_with_level(
                SeverityLevelDefaultError::default(),
                &mut total_diagnostics,
            );
        }

        for (index, matched) in contains_evaluated.iter().enumerate() {
            if *matched {
                evaluated[index] = true;
            }
        }
    }

    // Run unevaluatedItems after all applicators that can mark items as evaluated.
    if has_unevaluated_items {
        let unevaluated_schema = if let Some(schema_item) = &array_schema.unevaluated_items_schema {
            match tombi_schema_store::resolve_schema_item_in_scope(
                schema_item,
                current_schema.schema_base_uri.clone(),
                current_schema.definitions.clone(),
                current_schema.strict,
                schema_context.store,
                Some(&current_schema.dynamic_scope),
            )
            .await
            {
                Ok(unevaluated_schema) => unevaluated_schema,
                Err(err) => {
                    if let Some(diagnostic) = crate::validate::schema_resolution_diagnostic(
                        &err,
                        array_value.span(),
                        common_rules,
                    ) {
                        total_diagnostics.push(diagnostic);
                    }
                    None
                }
            }
        } else {
            None
        };

        for (index, value) in array_value.values().iter().enumerate() {
            if evaluated.get(index).copied().unwrap_or_default() {
                continue;
            }
            evaluated[index] = true;
            if let Some(schema) = &unevaluated_schema {
                let new_accessors = accessors
                    .iter()
                    .cloned()
                    .chain(std::iter::once(tombi_schema_store::Accessor::Index(index)))
                    .collect_vec();
                if let Err(crate::Invalid {
                    assertion_failed: child_assertion_failed,
                    diagnostics,
                    ..
                }) = value
                    .validate(&new_accessors, Some(schema), schema_context)
                    .await
                {
                    assertion_failed |= child_assertion_failed;
                    total_diagnostics.extend(diagnostics);
                }
            } else if array_schema.unevaluated_items == Some(false) {
                assertion_failed = true;
                crate::Diagnostic {
                    kind: Box::new(crate::DiagnosticKind::ArrayUnevaluatedItemNotAllowed { index }),
                    span: value.span(),
                }
                .push_diagnostic_with_level(
                    SeverityLevelDefaultError::default(),
                    &mut total_diagnostics,
                );
            }
        }
    }

    if array_schema.const_value.is_some() || array_schema.r#enum.is_some() {
        let actual_value = tombi_json_value::Value::Array(
            array_value
                .values()
                .iter()
                .map(crate::convert::value_to_json_value)
                .collect(),
        );

        if let Some(const_value) = &array_schema.const_value {
            let matched = actual_value == *const_value;
            validation_result
                .match_evidence
                .mark_root_value_assertion(matched, true);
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
                        actual: actual_value.to_string(),
                    }),
                    span: array_value.span(),
                }
                .push_diagnostic_with_level(level, &mut total_diagnostics);
            }
        } else if lint_rules
            .and_then(|rules| rules.common.const_value.as_ref())
            .and_then(|rules| rules.disabled)
            == Some(true)
        {
            handle_unused_noqa(
                &mut total_diagnostics,
                array_value.comment_directives(),
                lint_rules.as_ref().map(|rules| &rules.common),
                "const-value",
            );
        }

        if let Some(r#enum) = &array_schema.r#enum {
            let matched = r#enum.contains(&actual_value);
            validation_result
                .match_evidence
                .mark_root_value_assertion(matched, r#enum.len() == 1);
            if !matched {
                assertion_failed = true;
                let level = lint_rules
                    .map(|rules| &rules.common)
                    .and_then(|rules| rules.r#enum().map(SeverityLevelDefaultError::from))
                    .unwrap_or_default();

                crate::Diagnostic {
                    kind: Box::new(crate::DiagnosticKind::Enum {
                        expected: r#enum.iter().map(|item| item.to_string()).collect(),
                        actual: actual_value.to_string(),
                    }),
                    span: array_value.span(),
                }
                .push_diagnostic_with_level(level, &mut total_diagnostics);
            }
        } else if lint_rules
            .and_then(|rules| rules.common.r#enum())
            .and_then(|rules| rules.disabled)
            == Some(true)
        {
            handle_unused_noqa(
                &mut total_diagnostics,
                array_value.comment_directives(),
                lint_rules.as_ref().map(|rules| &rules.common),
                "enum",
            );
        }
    }

    if let Some(max_items) = array_schema.max_items
        && array_value.values().len() > max_items
    {
        assertion_failed = true;
        let level = lint_rules
            .map(|rules| &rules.value)
            .and_then(|rules| {
                rules
                    .array_max_values
                    .as_ref()
                    .map(SeverityLevelDefaultError::from)
            })
            .unwrap_or_default();

        crate::Diagnostic {
            kind: Box::new(crate::DiagnosticKind::ArrayMaxValues {
                max_values: max_items,
                actual: array_value.values().len(),
            }),
            span: array_value.span(),
        }
        .push_diagnostic_with_level(level, &mut total_diagnostics);
    } else if lint_rules
        .and_then(|rules| rules.value.array_max_values.as_ref())
        .and_then(|rules| rules.disabled)
        == Some(true)
    {
        handle_unused_noqa(
            &mut total_diagnostics,
            array_value.comment_directives(),
            lint_rules.as_ref().map(|rules| &rules.common),
            "array-max-values",
        );
    }

    if let Some(min_items) = array_schema.min_items
        && array_value.values().len() < min_items
    {
        assertion_failed = true;
        let level = lint_rules
            .map(|rules| &rules.value)
            .and_then(|rules| {
                rules
                    .array_min_values
                    .as_ref()
                    .map(SeverityLevelDefaultError::from)
            })
            .unwrap_or_default();

        crate::Diagnostic {
            kind: Box::new(crate::DiagnosticKind::ArrayMinValues {
                min_values: min_items,
                actual: array_value.values().len(),
            }),
            span: array_value.span(),
        }
        .push_diagnostic_with_level(level, &mut total_diagnostics);
    } else if lint_rules
        .and_then(|rules| rules.value.array_min_values.as_ref())
        .and_then(|rules| rules.disabled)
        == Some(true)
    {
        handle_unused_noqa(
            &mut total_diagnostics,
            array_value.comment_directives(),
            lint_rules.as_ref().map(|rules| &rules.common),
            "array-min-values",
        );
    }

    if array_schema.unique_items == Some(true)
        && let Some(duplicated_spans) = get_duplicated_spans(array_value)
    {
        assertion_failed = true;
        let level = lint_rules
            .map(|rules| &rules.value)
            .and_then(|rules| {
                rules
                    .array_unique_values
                    .as_ref()
                    .map(SeverityLevelDefaultError::from)
            })
            .unwrap_or_default();

        for span in duplicated_spans {
            crate::Diagnostic {
                kind: Box::new(crate::DiagnosticKind::ArrayUniqueValues),
                span,
            }
            .push_diagnostic_with_level(level, &mut total_diagnostics);
        }
    } else if lint_rules
        .and_then(|rules| rules.value.array_unique_values.as_ref())
        .and_then(|rules| rules.disabled)
        == Some(true)
    {
        handle_unused_noqa(
            &mut total_diagnostics,
            array_value.comment_directives(),
            lint_rules.as_ref().map(|rules| &rules.common),
            "array-unique-values",
        );
    }

    if crate::validate::has_no_reportable_diagnostics(&total_diagnostics) {
        handle_deprecated(
            &mut total_diagnostics,
            array_schema.deprecation.as_ref(),
            accessors,
            array_value,
            Some(current_schema),
            schema_context,
            array_value.comment_directives(),
            lint_rules.as_ref().map(|rules| &rules.common),
        );
    }

    // `unevaluatedItems: true` evaluates whatever is left
    if array_schema.unevaluated_items == Some(true) {
        evaluated.fill(true);
    }

    for (index, matched) in evaluated.iter().enumerate() {
        if *matched {
            validation_result.mark_index(index);
        }
    }

    let base_result = if total_diagnostics.is_empty() && !assertion_failed {
        Ok(validation_result)
    } else {
        Err(crate::Invalid {
            assertion_failed,
            match_evidence: validation_result.match_evidence.clone(),
            diagnostics: total_diagnostics,
            local_evaluated_locations: validation_result,
        })
    };

    merge_validation_results(base_result, adjacent_result)
}

#[allow(clippy::result_large_err)]
async fn validate_array_without_schema(
    array_value: &tombi_document_tree_syntax::Array<'_>,
    accessors: &[tombi_schema_store::Accessor],
    schema_context: &tombi_schema_store::SchemaContext<'_>,
) -> Result<crate::Valid, crate::Invalid> {
    let mut total_diagnostics = vec![];
    let mut assertion_failed = false;
    let mut match_evidence = Box::<crate::MatchEvidence>::default();
    let mut local_evaluated_locations = crate::Valid::new();

    // Validate without schema
    for (index, value) in array_value.values().iter().enumerate() {
        if let Err(crate::Invalid {
            assertion_failed: child_assertion_failed,
            match_evidence: child_match_evidence,
            diagnostics,
            local_evaluated_locations: child_evaluated_locations,
        }) = value
            .validate(
                &accessors
                    .iter()
                    .cloned()
                    .chain(std::iter::once(tombi_schema_store::Accessor::Index(index)))
                    .collect_vec(),
                None,
                schema_context,
            )
            .await
        {
            assertion_failed |= child_assertion_failed;
            match_evidence.merge_descendant_from(&child_match_evidence);
            local_evaluated_locations.merge_from(child_evaluated_locations);
            total_diagnostics.extend(diagnostics);
        }
    }

    if total_diagnostics.is_empty() && !assertion_failed {
        Ok(local_evaluated_locations)
    } else {
        Err(crate::Invalid {
            assertion_failed,
            match_evidence,
            diagnostics: total_diagnostics,
            local_evaluated_locations,
        })
    }
}

fn get_duplicated_spans(
    array_value: &tombi_document_tree_syntax::Array<'_>,
) -> Option<Vec<tombi_text::Span>> {
    let values = array_value
        .values()
        .iter()
        .map(crate::convert::value_to_json_value)
        .collect_vec();

    let duplicated_spans = array_value
        .values()
        .iter()
        .enumerate()
        .filter_map(|(index, value)| {
            let current = &values[index];
            let is_duplicated = values
                .iter()
                .enumerate()
                .any(|(other_index, other)| other_index != index && other == current);
            is_duplicated.then_some(value.span())
        })
        .collect_vec();

    (!duplicated_spans.is_empty()).then_some(duplicated_spans)
}
