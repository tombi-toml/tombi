use std::fmt::Debug;

use tombi_ast_syntax::TombiValueCommentDirective;
use tombi_comment_directive::value::CommonLintRules;
use tombi_document_tree_syntax::ValueImpl;
use tombi_future::{BoxFuture, Boxable};
use tombi_schema_store::{CurrentSchema, OneOfSchema};
use tombi_severity_level::SeverityLevelDefaultError;

use super::Validate;
use crate::validate::{
    handle_deprecated, if_then_else::validate_if_then_else, is_assertion_success,
    not_schema::validate_not, validate_resolved_schema,
};

pub fn validate_one_of<'a: 'b, 'b, T>(
    value: &'a T,
    accessors: &'a [tombi_schema_store::Accessor],
    one_of_schema: &'a OneOfSchema,
    current_schema: &'a CurrentSchema<'a>,
    schema_context: &'a tombi_schema_store::SchemaContext<'a>,
    comment_directives: Option<&'a [TombiValueCommentDirective]>,
    common_rules: Option<&'a CommonLintRules>,
) -> BoxFuture<'b, Result<crate::Valid, crate::Invalid>>
where
    T: Validate + ValueImpl + Sync + Send + Debug,
{
    async move {
        let mut total_diagnostics = vec![];
        let mut adjacent_assertion_failed = false;
        let mut base_evaluated_locations = crate::Valid::new();

        if let Some(not_schema) = one_of_schema.not.as_ref()
            && let Err(error) = validate_not(
                value,
                accessors,
                not_schema,
                current_schema,
                schema_context,
                comment_directives.map(|directives| directives.iter()),
                common_rules,
            )
            .await
        {
            adjacent_assertion_failed |= error.assertion_failed;
            total_diagnostics.extend(error.diagnostics);
        }

        if let Some(if_then_else_schema) = one_of_schema.if_then_else.as_ref() {
            match validate_if_then_else(
                value,
                accessors,
                if_then_else_schema,
                current_schema,
                schema_context,
                common_rules,
            )
            .await
            {
                Ok(result) => base_evaluated_locations.merge_from(result),
                Err(error) => {
                    adjacent_assertion_failed |= error.assertion_failed;
                    if !error.assertion_failed {
                        base_evaluated_locations
                            .merge_from(error.local_evaluated_locations.clone());
                    }
                    total_diagnostics.extend(error.diagnostics);
                }
            }
        }

        let mut valid_count = 0;

        let Some((resolved_schemas, resolution_errors)) =
            tombi_schema_store::resolve_and_collect_schemas_with_errors_in_scope(
                &one_of_schema.schemas,
                current_schema.schema_base_uri.clone(),
                current_schema.definitions.clone(),
                current_schema.strict,
                schema_context.store,
                &schema_context.schema_visits,
                accessors,
                Some(&current_schema.dynamic_scope),
            )
            .await
        else {
            if total_diagnostics.is_empty() && !adjacent_assertion_failed {
                return Ok(base_evaluated_locations);
            } else {
                return Err(crate::Invalid {
                    assertion_failed: adjacent_assertion_failed,
                    match_evidence: Default::default(),
                    diagnostics: total_diagnostics,
                    local_evaluated_locations: base_evaluated_locations,
                });
            }
        };
        let has_resolution_errors = !resolution_errors.is_empty();
        total_diagnostics.extend(resolution_errors.into_iter().filter_map(|err| {
            crate::validate::schema_resolution_diagnostic(&err, value.span(), common_rules)
        }));

        let total_count = resolved_schemas.len();
        if total_count == 0 {
            if !has_resolution_errors {
                crate::Diagnostic {
                    kind: Box::new(crate::DiagnosticKind::OneOfNoMatch { total_count }),
                    span: value.span(),
                }
                .push_diagnostic_with_level(
                    SeverityLevelDefaultError::default(),
                    &mut total_diagnostics,
                );
            }
            return Err(crate::Invalid {
                assertion_failed: adjacent_assertion_failed || !has_resolution_errors,
                match_evidence: Default::default(),
                diagnostics: total_diagnostics,
                local_evaluated_locations: base_evaluated_locations,
            });
        }

        let mut each_results = Vec::with_capacity(resolved_schemas.len());
        for resolved_schema in &resolved_schemas {
            let Some(result) = validate_resolved_schema(
                value,
                accessors,
                resolved_schema,
                schema_context,
                comment_directives,
                common_rules,
            )
            .await
            else {
                continue;
            };

            if is_assertion_success(&result) {
                valid_count += 1;
            }

            each_results.push(result);
        }

        if valid_count == 1 {
            for result in each_results {
                match result {
                    Ok(mut result)
                        if total_diagnostics.is_empty() && !adjacent_assertion_failed =>
                    {
                        result.merge_from(base_evaluated_locations);
                        return Ok(result);
                    }
                    Ok(result) => {
                        let mut evaluated_locations = base_evaluated_locations;
                        evaluated_locations.merge_from(result);
                        return Err(crate::Invalid {
                            assertion_failed: adjacent_assertion_failed,
                            match_evidence: Default::default(),
                            diagnostics: total_diagnostics,
                            local_evaluated_locations: evaluated_locations,
                        });
                    }
                    Err(mut error) if !error.assertion_failed => {
                        error.prepend_diagnostics(total_diagnostics);
                        error
                            .local_evaluated_locations
                            .merge_from(base_evaluated_locations);
                        return Err(error);
                    }
                    Err(_) => {}
                }
            }

            unreachable!("one_of_schema must have exactly one valid schema");
        } else {
            if valid_count > 1 {
                crate::Diagnostic {
                    kind: Box::new(crate::DiagnosticKind::OneOfMultipleMatch {
                        valid_count,
                        total_count,
                    }),
                    span: value.span(),
                }
                .push_diagnostic_with_level(
                    common_rules
                        .and_then(|rules| rules.one_of_multiple_match.as_ref())
                        .map(SeverityLevelDefaultError::from)
                        .unwrap_or_default(),
                    &mut total_diagnostics,
                );

                return Err(crate::Invalid {
                    // `oneOf` cardinality is an assertion independently of
                    // whether its diagnostic is enabled.
                    assertion_failed: true,
                    match_evidence: Default::default(),
                    diagnostics: total_diagnostics,
                    local_evaluated_locations: base_evaluated_locations,
                });
            }

            let mut error = each_results
                .into_iter()
                .fold(crate::Invalid::new(), |mut a, b| {
                    if let Err(error) = b {
                        a.combine(error);
                    }
                    a
                });

            if crate::validate::has_no_reportable_diagnostics(&error.diagnostics)
                && one_of_schema.deprecation.is_some()
            {
                handle_deprecated(
                    &mut error.diagnostics,
                    one_of_schema.deprecation.as_ref(),
                    accessors,
                    value,
                    Some(current_schema),
                    schema_context,
                    comment_directives,
                    common_rules,
                );
            }

            error.prepend_diagnostics(total_diagnostics);
            error
                .local_evaluated_locations
                .merge_from(base_evaluated_locations);
            Err(error)
        }
    }
    .boxed()
}
