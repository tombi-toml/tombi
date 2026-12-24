use std::fmt::Debug;

use tombi_ast_syntax::TombiValueCommentDirective;
use tombi_comment_directive::value::CommonLintRules;
use tombi_document_tree_syntax::ValueImpl;
use tombi_future::{BoxFuture, Boxable};
use tombi_schema_store::CurrentSchema;

use crate::validate::{
    handle_deprecated, if_then_else::validate_if_then_else, merge_branch_diagnostics,
    not_schema::validate_not,
};

use super::Validate;

pub fn validate_all_of<'a: 'b, 'b, T>(
    value: &'a T,
    accessors: &'a [tombi_schema_store::Accessor],
    all_of_schema: &'a tombi_schema_store::AllOfSchema,
    current_schema: &'a CurrentSchema<'a>,
    schema_context: &'a tombi_schema_store::SchemaContext<'a>,
    comment_directives: Option<&'a [TombiValueCommentDirective]>,
    common_rules: Option<&'a CommonLintRules>,
) -> BoxFuture<'b, Result<crate::Valid, crate::Invalid>>
where
    T: Validate + ValueImpl + Sync + Send + Debug,
{
    log::trace!("value = {:?}", value);
    log::trace!("all_of_schema = {:?}", all_of_schema);

    async move {
        let mut total_diagnostics = vec![];
        let mut assertion_failed = false;
        let mut match_evidence = Box::<crate::MatchEvidence>::default();
        let mut evaluated_locations = crate::Valid::new();

        let Some((resolved_schemas, resolution_errors)) =
            tombi_schema_store::resolve_and_collect_schemas_with_errors_in_scope(
                &all_of_schema.schemas,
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
            return Ok(crate::Valid::new());
        };

        total_diagnostics.extend(resolution_errors.into_iter().filter_map(|err| {
            crate::validate::schema_resolution_diagnostic(&err, value.span(), common_rules)
        }));

        if all_of_schema.reference_siblings {
            match validate_reference_siblings(value, accessors, &resolved_schemas, schema_context)
                .await
            {
                Ok(result) => evaluated_locations.merge_from(result),
                Err(error) => {
                    if !error.assertion_failed {
                        evaluated_locations.merge_from(error.local_evaluated_locations.clone());
                    }
                    assertion_failed |= error.assertion_failed;
                    total_diagnostics.extend(error.diagnostics);
                    match_evidence.merge_from(*error.match_evidence);
                }
            }
        } else {
            let mut branch_diagnostics = Vec::with_capacity(resolved_schemas.len());
            for resolved_schema in &resolved_schemas {
                match value
                    .validate(accessors, Some(resolved_schema), schema_context)
                    .await
                {
                    Ok(result) => {
                        evaluated_locations.merge_from(result);
                        branch_diagnostics.push(Vec::new());
                    }
                    Err(error) => {
                        if !error.assertion_failed {
                            evaluated_locations.merge_from(error.local_evaluated_locations.clone());
                        }
                        assertion_failed |= error.assertion_failed;
                        branch_diagnostics.push(error.diagnostics);
                        match_evidence.merge_from(*error.match_evidence);
                    }
                }
            }
            total_diagnostics.extend(merge_branch_diagnostics(branch_diagnostics));
        }

        if crate::validate::has_no_reportable_diagnostics(&total_diagnostics)
            && all_of_schema.deprecation.is_some()
        {
            handle_deprecated(
                &mut total_diagnostics,
                all_of_schema.deprecation.as_ref(),
                accessors,
                value,
                Some(current_schema),
                schema_context,
                comment_directives,
                common_rules,
            );
        }

        if let Some(not_schema) = all_of_schema.not.as_ref()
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
            assertion_failed |= error.assertion_failed;
            total_diagnostics.extend(error.diagnostics);
        }

        if let Some(if_then_else_schema) = all_of_schema.if_then_else.as_ref() {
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
                Ok(result) => evaluated_locations.merge_from(result),
                Err(error) => {
                    if !error.assertion_failed {
                        evaluated_locations.merge_from(error.local_evaluated_locations.clone());
                    }
                    assertion_failed |= error.assertion_failed;
                    total_diagnostics.extend(error.diagnostics);
                    match_evidence.merge_from(*error.match_evidence);
                }
            }
        }

        if total_diagnostics.is_empty() && !assertion_failed {
            Ok(evaluated_locations)
        } else {
            match_evidence.merge_from(*evaluated_locations.match_evidence.clone());
            Err(crate::Invalid {
                assertion_failed,
                match_evidence,
                diagnostics: total_diagnostics,
                local_evaluated_locations: evaluated_locations,
            })
        }
    }
    .boxed()
}

fn validate_reference_siblings<'a: 'b, 'b, T>(
    value: &'a T,
    accessors: &'a [tombi_schema_store::Accessor],
    schemas: &'a [CurrentSchema<'a>],
    schema_context: &'a tombi_schema_store::SchemaContext<'a>,
) -> BoxFuture<'b, Result<crate::Valid, crate::Invalid>>
where
    T: Validate + ValueImpl + Sync + Send + Debug,
{
    async move {
        let Some((local, targets)) = schemas.split_first() else {
            return Ok(crate::Valid::new());
        };
        let Some(instance_type) =
            tombi_schema_store::SchemaType::from_value_type(value.value_type())
        else {
            return value.validate(accessors, Some(local), schema_context).await;
        };
        let Some(local) = local.for_instance_type(instance_type, schema_context.string_formats())
        else {
            return value.validate(accessors, Some(local), schema_context).await;
        };
        let targets = targets
            .iter()
            .map(|target| tombi_schema_store::Referable::Resolved {
                schema_base_uri: Some(target.schema_base_uri.as_ref().clone()),
                value: target.schema_view.clone(),
                semantic_schema: target.semantic_schema.clone(),
            })
            .collect();
        let current_schema = CurrentSchema {
            schema_view: std::sync::Arc::new(
                local
                    .schema_view
                    .as_ref()
                    .clone()
                    .with_reference_targets(targets),
            ),
            semantic_schema: None,
            schema_uri: local.schema_uri,
            schema_base_uri: local.schema_base_uri,
            schema_document_uri: local.schema_document_uri,
            line_index: local.line_index,
            definitions: local.definitions,
            strict: local.strict,
            dynamic_scope: local.dynamic_scope,
        };
        value
            .validate(accessors, Some(&current_schema), schema_context)
            .await
    }
    .boxed()
}
