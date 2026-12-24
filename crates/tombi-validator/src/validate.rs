mod all_of;
mod any_of;
mod array;
mod boolean;
mod float;
mod if_then_else;
mod integer;
mod local_date;
mod local_date_time;
mod local_time;
mod not_schema;
mod offset_date_time;
mod one_of;
mod string;
mod table;
mod value;

pub mod format {
    pub mod date;
    pub mod date_time;
    pub mod email;
    pub mod hostname;
    pub mod ipv4;
    pub mod ipv6;
    pub mod json_pointer;
    pub mod local_date_time;
    pub mod local_time;
    pub mod regex;
    pub mod time;
    pub mod uri;
    pub mod uri_reference;
    pub mod uuid;
}

use std::borrow::Cow;

pub use all_of::validate_all_of;
pub use any_of::validate_any_of;
use itertools::Itertools;
pub use one_of::validate_one_of;
use tombi_ast_syntax::AstNode as _;
use tombi_comment_directive::TOMBI_COMMENT_DIRECTIVE_TOML_VERSION;
use tombi_document_tree_syntax::{TryIntoDocumentTree, dig_keys};
use tombi_future::{BoxFuture, Boxable};
use tombi_severity_level::{SeverityLevel, SeverityLevelDefaultError, SeverityLevelDefaultWarn};

pub fn validate<'a: 'b, 'b>(
    tree: tombi_document_tree_syntax::DocumentTree<'b>,
    source_schema: Option<&'a tombi_schema_store::SourceSchema>,
    schema_context: &'a tombi_schema_store::SchemaContext,
) -> BoxFuture<'b, Result<(), Vec<tombi_diagnostic::Diagnostic>>> {
    async move {
        let current_schema = source_schema.as_ref().and_then(|source_schema| {
            source_schema
                .root_schema
                .as_deref()
                .and_then(|root_schema| root_schema.as_current_schema())
        });

        if let Err(crate::Invalid {
            mut diagnostics, ..
        }) = tree
            .validate(&[], current_schema.as_ref(), schema_context)
            .await
        {
            resolve_used_noqa(&mut diagnostics);
            Err(diagnostics.into_iter().unique().collect_vec())
        } else {
            Ok(())
        }
    }
    .boxed()
}

pub trait Validate {
    fn validate<'a: 'b, 'b>(
        &'a self,
        accessors: &'a [tombi_schema_store::Accessor],
        current_schema: Option<&'a tombi_schema_store::CurrentSchema<'a>>,
        schema_context: &'a tombi_schema_store::SchemaContext,
    ) -> BoxFuture<'b, Result<crate::Valid, crate::Invalid>>;
}

#[inline]
fn check_maximum<T: PartialOrd>(value: &T, maximum: &T) -> bool {
    value <= maximum
}

#[inline]
fn check_minimum<T: PartialOrd>(value: &T, minimum: &T) -> bool {
    value >= minimum
}

#[inline]
fn check_exclusive_maximum<T: PartialOrd>(value: &T, exclusive_maximum: &T) -> bool {
    value < exclusive_maximum
}

#[inline]
fn check_exclusive_minimum<T: PartialOrd>(value: &T, exclusive_minimum: &T) -> bool {
    value > exclusive_minimum
}

pub fn project_current_schema_for_value(
    value: &impl tombi_document_tree_syntax::ValueImpl,
    current_schema: Option<&tombi_schema_store::CurrentSchema<'_>>,
    schema_context: &tombi_schema_store::SchemaContext<'_>,
) -> Option<tombi_schema_store::CurrentSchema<'static>> {
    let current_schema = current_schema?;
    let is_boolean_schema = matches!(
        current_schema.semantic_schema.as_deref(),
        Some(tombi_schema_store::SemanticSchema::Boolean(_))
    );
    let matches_instance = match value.value_type() {
        tombi_document_tree_syntax::ValueType::Boolean => {
            matches!(
                current_schema.schema_view.as_ref(),
                tombi_schema_store::SchemaView::Boolean(_)
            )
        }
        tombi_document_tree_syntax::ValueType::Integer => matches!(
            current_schema.schema_view.as_ref(),
            tombi_schema_store::SchemaView::Integer(_) | tombi_schema_store::SchemaView::Float(_)
        ),
        tombi_document_tree_syntax::ValueType::Float => {
            matches!(
                current_schema.schema_view.as_ref(),
                tombi_schema_store::SchemaView::Float(_)
            )
        }
        tombi_document_tree_syntax::ValueType::String => matches!(
            current_schema.schema_view.as_ref(),
            tombi_schema_store::SchemaView::String(_)
                | tombi_schema_store::SchemaView::LocalDate(_)
                | tombi_schema_store::SchemaView::LocalDateTime(_)
                | tombi_schema_store::SchemaView::LocalTime(_)
                | tombi_schema_store::SchemaView::OffsetDateTime(_)
        ),
        tombi_document_tree_syntax::ValueType::OffsetDateTime => matches!(
            current_schema.schema_view.as_ref(),
            tombi_schema_store::SchemaView::OffsetDateTime(_)
        ),
        tombi_document_tree_syntax::ValueType::LocalDateTime => matches!(
            current_schema.schema_view.as_ref(),
            tombi_schema_store::SchemaView::LocalDateTime(_)
        ),
        tombi_document_tree_syntax::ValueType::LocalDate => matches!(
            current_schema.schema_view.as_ref(),
            tombi_schema_store::SchemaView::LocalDate(_)
        ),
        tombi_document_tree_syntax::ValueType::LocalTime => matches!(
            current_schema.schema_view.as_ref(),
            tombi_schema_store::SchemaView::LocalTime(_)
        ),
        tombi_document_tree_syntax::ValueType::Array => {
            matches!(
                current_schema.schema_view.as_ref(),
                tombi_schema_store::SchemaView::Array(_)
            )
        }
        tombi_document_tree_syntax::ValueType::Table => {
            matches!(
                current_schema.schema_view.as_ref(),
                tombi_schema_store::SchemaView::Table(_)
            )
        }
        tombi_document_tree_syntax::ValueType::Incomplete => true,
    } || matches!(
        current_schema.schema_view.as_ref(),
        tombi_schema_store::SchemaView::Anything(_) | tombi_schema_store::SchemaView::Nothing(_)
            if is_boolean_schema
    );
    let instance_type = tombi_schema_store::SchemaType::from_value_type(value.value_type())?;
    if current_schema.has_reference_projection_siblings(instance_type)
        && let Some(semantic_schema) = current_schema
            .semantic_schema
            .as_deref()
            .filter(|schema| !schema.accepts_instance_type(instance_type))
    {
        return Some(tombi_schema_store::CurrentSchema {
            schema_view: std::sync::Arc::new(tombi_schema_store::SchemaView::Nothing(
                semantic_schema.span(),
            )),
            semantic_schema: None,
            schema_uri: Cow::Owned(current_schema.schema_uri.as_ref().clone()),
            schema_base_uri: Cow::Owned(current_schema.schema_base_uri.as_ref().clone()),
            schema_document_uri: Cow::Owned(current_schema.schema_document_uri.as_ref().clone()),
            line_index: current_schema.line_index.clone(),
            definitions: Cow::Owned(current_schema.definitions.as_ref().clone()),
            strict: current_schema.strict,
            dynamic_scope: current_schema.dynamic_scope.clone(),
        });
    }
    if matches_instance && !current_schema.requires_instance_projection(instance_type) {
        return None;
    }

    if matches!(
        current_schema.schema_view.as_ref(),
        tombi_schema_store::SchemaView::OneOf(_)
            | tombi_schema_store::SchemaView::AnyOf(_)
            | tombi_schema_store::SchemaView::AllOf(_)
    ) && !current_schema
        .semantic_schema
        .as_deref()
        .is_some_and(|schema| {
            schema.has_direct_type_assertion()
                || schema.has_direct_constraints_for_type(instance_type)
        })
    {
        return None;
    }
    let mut projected_schema =
        current_schema.for_instance_type(instance_type, schema_context.string_formats())?;
    // This node has already been materialized for the observed value. Nested
    // schemas retain their own semantic sources when they are resolved.
    projected_schema.semantic_schema = None;
    Some(projected_schema)
}

fn resolve_deprecated_lint_level(
    common_rules: Option<&tombi_comment_directive::value::CommonLintRules>,
    current_schema: Option<&tombi_schema_store::CurrentSchema<'_>>,
    accessors: &[tombi_schema_store::Accessor],
    schema_context: &tombi_schema_store::SchemaContext<'_>,
) -> SeverityLevelDefaultWarn {
    common_rules
        .and_then(|rules| {
            rules
                .deprecated
                .as_ref()
                .map(SeverityLevelDefaultWarn::from)
        })
        .or_else(|| schema_context.deprecated_lint_level(current_schema, accessors))
        .unwrap_or_default()
}

pub fn handle_deprecated<'a, T>(
    diagnostics: &mut Vec<tombi_diagnostic::Diagnostic>,
    deprecation: Option<&tombi_schema_store::Deprecation>,
    accessors: &[tombi_schema_store::Accessor],
    value: &T,
    current_schema: Option<&tombi_schema_store::CurrentSchema<'_>>,
    schema_context: &tombi_schema_store::SchemaContext<'_>,
    comment_directives: Option<
        impl IntoIterator<Item = &'a tombi_ast_syntax::TombiValueCommentDirective> + 'a,
    >,
    common_rules: Option<&tombi_comment_directive::value::CommonLintRules>,
) where
    T: tombi_document_tree_syntax::ValueImpl,
{
    if let Some(deprecation) = deprecation {
        let level =
            resolve_deprecated_lint_level(common_rules, current_schema, accessors, schema_context);

        let schema_accessors = tombi_schema_store::SchemaAccessors::from(accessors);
        let kind = match deprecation.message() {
            Some(message) => crate::DiagnosticKind::DeprecatedWithMessage {
                schema_accessors,
                message: message.to_string(),
            },
            None => crate::DiagnosticKind::Deprecated { schema_accessors },
        };

        crate::Diagnostic {
            kind: Box::new(kind),
            span: value.span(),
        }
        .push_diagnostic_with_level(level, diagnostics);
    } else if common_rules
        .and_then(|rules| rules.deprecated.as_ref())
        .and_then(|rules| rules.disabled)
        == Some(true)
    {
        handle_unused_noqa(diagnostics, comment_directives, common_rules, "deprecated");
    }
}

pub fn handle_deprecated_value<'a, T>(
    diagnostics: &mut Vec<tombi_diagnostic::Diagnostic>,
    deprecation: Option<&tombi_schema_store::Deprecation>,
    accessors: &[tombi_schema_store::Accessor],
    value: &T,
    current_schema: Option<&tombi_schema_store::CurrentSchema<'_>>,
    schema_context: &tombi_schema_store::SchemaContext<'_>,
    comment_directives: Option<
        impl IntoIterator<Item = &'a tombi_ast_syntax::TombiValueCommentDirective> + 'a,
    >,
    common_rules: Option<&tombi_comment_directive::value::CommonLintRules>,
) where
    T: tombi_document_tree_syntax::ValueImpl + ToString,
{
    if let Some(deprecation) = deprecation {
        let level =
            resolve_deprecated_lint_level(common_rules, current_schema, accessors, schema_context);

        let schema_accessors = tombi_schema_store::SchemaAccessors::from(accessors);
        let value_string = value.to_string();
        let kind = match deprecation.message() {
            Some(message) => crate::DiagnosticKind::DeprecatedValueWithMessage {
                schema_accessors,
                value: value_string,
                message: message.to_string(),
            },
            None => crate::DiagnosticKind::DeprecatedValue {
                schema_accessors,
                value: value_string,
            },
        };

        crate::Diagnostic {
            kind: Box::new(kind),
            span: value.span(),
        }
        .push_diagnostic_with_level(level, diagnostics);
    } else if common_rules
        .and_then(|rules| rules.deprecated.as_ref())
        .and_then(|rules| rules.disabled)
        == Some(true)
    {
        handle_unused_noqa(diagnostics, comment_directives, common_rules, "deprecated");
    }
}

/// Report `type-mismatch` comment directives as unused, unless [`validate`] finds
/// that one of them suppressed a type mismatch.
///
/// A directive can be shared by several validations (a value, its key, the implicit
/// parent tables, adjacent schemas), so none of them can tell on its own that the
/// directive is unused. See [`mark_used_type_mismatch_noqa`].
pub(crate) fn handle_unused_type_mismatch_noqa<'a>(
    diagnostics: &mut Vec<tombi_diagnostic::Diagnostic>,
    current_schema: Option<&tombi_schema_store::CurrentSchema<'_>>,
    comment_directives: Option<
        impl IntoIterator<Item = &'a tombi_ast_syntax::TombiValueCommentDirective> + 'a,
    >,
    common_rules: Option<&tombi_comment_directive::value::CommonLintRules>,
) {
    if current_schema.is_none()
        || !is_type_mismatch_disabled(common_rules)
        || is_unused_noqa_disabled(common_rules)
    {
        return;
    }
    for span in disabled_rule_spans(comment_directives, TYPE_MISMATCH_RULE_NAME) {
        push_unused_noqa(diagnostics, TYPE_MISMATCH_RULE_NAME, span);
    }
}

const TYPE_MISMATCH_RULE_NAME: &str = "type-mismatch";

/// Code of the internal diagnostics that mark a comment directive as used.
///
/// They stand in for the suppressed diagnostic, so they are kept or dropped by the
/// combinators just like it, and [`resolve_used_noqa`] removes them in the end.
const USED_NOQA_CODE: &str = "internal/used-noqa";

fn is_type_mismatch_disabled(
    common_rules: Option<&tombi_comment_directive::value::CommonLintRules>,
) -> bool {
    common_rules
        .and_then(|rules| rules.type_mismatch.as_ref())
        .and_then(|rules| rules.disabled)
        .unwrap_or_default()
}

fn mark_used_type_mismatch_noqa<'a>(
    diagnostics: &mut Vec<tombi_diagnostic::Diagnostic>,
    comment_directives: Option<
        impl IntoIterator<Item = &'a tombi_ast_syntax::TombiValueCommentDirective> + 'a,
    >,
    common_rules: Option<&tombi_comment_directive::value::CommonLintRules>,
) {
    if !is_type_mismatch_disabled(common_rules) {
        return;
    }
    diagnostics.extend(
        disabled_rule_spans(comment_directives, TYPE_MISMATCH_RULE_NAME)
            .map(|span| tombi_diagnostic::Diagnostic::new_warning("", USED_NOQA_CODE, span)),
    );
}

/// Whether nothing is left to report once [`resolve_used_noqa`] has run.
pub(crate) fn has_no_reportable_diagnostics(diagnostics: &[tombi_diagnostic::Diagnostic]) -> bool {
    let used_spans = used_noqa_spans(diagnostics);
    diagnostics
        .iter()
        .all(|diagnostic| is_resolved_by_used_noqa(diagnostic, &used_spans))
}

/// Remove the used-noqa marks and the `unused-noqa` diagnostics they refute.
fn resolve_used_noqa(diagnostics: &mut Vec<tombi_diagnostic::Diagnostic>) {
    let used_spans = used_noqa_spans(diagnostics);
    if !used_spans.is_empty() {
        diagnostics.retain(|diagnostic| !is_resolved_by_used_noqa(diagnostic, &used_spans));
    }
}

fn used_noqa_spans(diagnostics: &[tombi_diagnostic::Diagnostic]) -> Vec<tombi_text::Span> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code() == USED_NOQA_CODE)
        .map(|diagnostic| diagnostic.span())
        .collect()
}

fn is_resolved_by_used_noqa(
    diagnostic: &tombi_diagnostic::Diagnostic,
    used_spans: &[tombi_text::Span],
) -> bool {
    diagnostic.code() == USED_NOQA_CODE
        || (diagnostic.code() == "comment/unused-noqa" && used_spans.contains(&diagnostic.span()))
}

#[allow(clippy::result_large_err)]
fn handle_type_mismatch<'a>(
    expected: tombi_schema_store::ValueType,
    actual: tombi_document_tree_syntax::ValueType,
    span: tombi_text::Span,
    comment_directives: Option<
        impl IntoIterator<Item = &'a tombi_ast_syntax::TombiValueCommentDirective> + 'a,
    >,
    common_rules: Option<&tombi_comment_directive::value::CommonLintRules>,
) -> Result<crate::Valid, crate::Invalid> {
    let mut diagnostics = vec![];

    let level = common_rules
        .and_then(|common_rules| {
            common_rules
                .type_mismatch
                .as_ref()
                .map(SeverityLevelDefaultError::from)
        })
        .unwrap_or_default();

    crate::Diagnostic {
        kind: Box::new(crate::DiagnosticKind::TypeMismatch { expected, actual }),
        span,
    }
    .push_diagnostic_with_level(level, &mut diagnostics);
    mark_used_type_mismatch_noqa(&mut diagnostics, comment_directives, common_rules);

    let mut match_evidence = Box::<crate::MatchEvidence>::default();
    match_evidence.mark_type_assertion(false);
    Err(crate::Invalid {
        assertion_failed: true,
        match_evidence,
        diagnostics,
        local_evaluated_locations: crate::Valid::default(),
    })
}

#[allow(clippy::result_large_err)]
#[inline]
pub(crate) fn handle_anything_schema<T>(_value: &T) -> Result<crate::Valid, crate::Invalid>
where
    T: tombi_document_tree_syntax::ValueImpl,
{
    Ok(crate::Valid::new())
}

#[allow(clippy::result_large_err)]
pub(crate) fn handle_nothing_schema<T>(value: &T) -> Result<crate::Valid, crate::Invalid>
where
    T: tombi_document_tree_syntax::ValueImpl,
{
    let mut diagnostics = vec![];
    crate::Diagnostic {
        kind: Box::new(crate::DiagnosticKind::AlwaysFails),
        span: value.span(),
    }
    .push_diagnostic_with_level(SeverityLevelDefaultError::default(), &mut diagnostics);
    Err(diagnostics.into())
}

fn handle_unused_noqa<'a>(
    diagnostics: &mut Vec<tombi_diagnostic::Diagnostic>,
    comment_directives: Option<
        impl IntoIterator<Item = &'a tombi_ast_syntax::TombiValueCommentDirective> + 'a,
    >,
    common_rules: Option<&tombi_comment_directive::value::CommonLintRules>,
    rule_name: &'static str,
) {
    if is_unused_noqa_disabled(common_rules) {
        return;
    }
    if let Some(span) = disabled_rule_spans(comment_directives, rule_name).next() {
        push_unused_noqa(diagnostics, rule_name, span);
    }
}

fn is_unused_noqa_disabled(
    common_rules: Option<&tombi_comment_directive::value::CommonLintRules>,
) -> bool {
    common_rules
        .and_then(|rules| rules.unused_noqa.as_ref())
        .and_then(|rules| rules.disabled)
        .unwrap_or_default()
}

fn push_unused_noqa(
    diagnostics: &mut Vec<tombi_diagnostic::Diagnostic>,
    rule_name: &'static str,
    span: tombi_text::Span,
) {
    crate::Diagnostic {
        kind: Box::new(crate::DiagnosticKind::UnusedNoqa { rule_name }),
        span,
    }
    .push_diagnostic_with_level(SeverityLevel::Warn, diagnostics);
}

/// Spans of `<rule_name>.disabled = ...` in the comment directives.
fn disabled_rule_spans<'a>(
    comment_directives: Option<
        impl IntoIterator<Item = &'a tombi_ast_syntax::TombiValueCommentDirective> + 'a,
    >,
    rule_name: &'static str,
) -> impl Iterator<Item = tombi_text::Span> + 'a {
    comment_directives.into_iter().flatten().filter_map(
        move |tombi_ast_syntax::TombiValueCommentDirective {
                  content,
                  content_span,
                  ..
              }| {
            let parsed = tombi_parser::parse(content);
            let root = parsed.try_root().ok()?;

            let decoded = root.decode_strings(TOMBI_COMMENT_DIRECTIVE_TOML_VERSION);
            let document_tree = root
                .try_into_document_tree(TOMBI_COMMENT_DIRECTIVE_TOML_VERSION, &decoded)
                .ok()?;

            let (key, value) = dig_keys(&document_tree, &["lint", "rules", rule_name, "disabled"])?;
            let span = key.span() + value.span();
            Some(tombi_text::Span::new(
                content_span.start + span.start,
                content_span.start + span.end,
            ))
        },
    )
}

/// Merge diagnostics from combinator branches.
///
/// A comment directive is unused only if every branch reports it as unused,
/// so `unused-noqa` diagnostics are kept only when all branches agree.
pub(crate) fn merge_branch_diagnostics(
    branch_diagnostics: Vec<Vec<tombi_diagnostic::Diagnostic>>,
) -> Vec<tombi_diagnostic::Diagnostic> {
    fn is_same_diagnostic(
        a: &tombi_diagnostic::Diagnostic,
        b: &tombi_diagnostic::Diagnostic,
    ) -> bool {
        a.code() == b.code() && a.message() == b.message() && a.span() == b.span()
    }

    if !branch_diagnostics
        .iter()
        .flatten()
        .any(|diagnostic| diagnostic.code() == "comment/unused-noqa")
    {
        return branch_diagnostics.into_iter().flatten().collect();
    }

    let mut merged: Vec<tombi_diagnostic::Diagnostic> = Vec::new();
    for diagnostic in branch_diagnostics.iter().flatten() {
        let keep = diagnostic.code() != "comment/unused-noqa"
            || (branch_diagnostics.iter().all(|others| {
                others
                    .iter()
                    .any(|other| is_same_diagnostic(diagnostic, other))
            }) && !merged
                .iter()
                .any(|other| is_same_diagnostic(diagnostic, other)));
        if keep {
            merged.push(diagnostic.clone());
        }
    }
    merged
}

#[allow(clippy::result_large_err)]
pub(crate) fn with_lint_diagnostics(
    result: Result<crate::Valid, crate::Invalid>,
    lint_rules_diagnostics: Vec<tombi_diagnostic::Diagnostic>,
) -> Result<crate::Valid, crate::Invalid> {
    match result {
        Ok(result) => {
            if lint_rules_diagnostics.is_empty() {
                Ok(result)
            } else {
                Err(crate::Invalid {
                    assertion_failed: false,
                    match_evidence: Default::default(),
                    diagnostics: lint_rules_diagnostics,
                    local_evaluated_locations: result,
                })
            }
        }
        Err(mut error) => {
            error.prepend_diagnostics(lint_rules_diagnostics);
            Err(error)
        }
    }
}

pub(crate) fn schema_resolution_diagnostic(
    error: &tombi_schema_store::Error,
    span: tombi_text::Span,
    common_rules: Option<&tombi_comment_directive::value::CommonLintRules>,
) -> Option<tombi_diagnostic::Diagnostic> {
    (!common_rules
        .and_then(|rules| rules.schema_resolution.as_ref())
        .and_then(|rule| rule.disabled)
        .unwrap_or_default())
    .then(|| error.to_warning_diagnostic(span))
}

/// Drops the annotations a subschema produced when its own assertions failed —
/// such a subschema contributes nothing to `unevaluatedProperties` /
/// `unevaluatedItems`. Annotations its successful siblings produced are
/// untouched, so a parent applicator must apply this per subschema result
/// rather than to the merged result of the whole applicator.
///
/// This resets the whole `local_evaluated_locations`, including the match
/// evidence nested in it; callers that need the failure's own match evidence
/// read it from `Invalid::match_evidence`.
pub(crate) fn discard_failed_annotations(result: &mut Result<crate::Valid, crate::Invalid>) {
    if let Err(error) = result
        && error.assertion_failed
    {
        error.local_evaluated_locations = crate::Valid::new();
    }
}

pub(crate) fn is_assertion_success(result: &Result<crate::Valid, crate::Invalid>) -> bool {
    match result {
        Ok(_) => true,
        Err(error) => !error.assertion_failed,
    }
}

#[inline]
pub(crate) fn match_evidence(
    result: &Result<crate::Valid, crate::Invalid>,
) -> &crate::MatchEvidence {
    match result {
        Ok(valid) => &valid.match_evidence,
        Err(invalid) => &invalid.match_evidence,
    }
}

#[inline]
#[allow(clippy::result_large_err)]
fn mark_type_match(
    mut result: Result<crate::Valid, crate::Invalid>,
    has_type_assertion: bool,
    matched: bool,
) -> Result<crate::Valid, crate::Invalid> {
    if has_type_assertion {
        match &mut result {
            Ok(valid) => valid.match_evidence.mark_type_assertion(matched),
            Err(invalid) => invalid.match_evidence.mark_type_assertion(matched),
        }
    }
    result
}

fn is_multiple_of_with_tolerance(value: f64, multiple_of: f64) -> bool {
    if !value.is_finite() || !multiple_of.is_finite() {
        return false;
    }
    if multiple_of <= 0.0 {
        return true;
    }

    let quotient = value / multiple_of;
    let nearest = quotient.round();
    let tolerance = f64::EPSILON * quotient.abs().max(1.0) * 8.0;
    (quotient - nearest).abs() <= tolerance
}

#[allow(clippy::result_large_err)]
fn validate_deprecated<'a, T>(
    deprecation: Option<&tombi_schema_store::Deprecation>,
    accessors: &[tombi_schema_store::Accessor],
    value: &T,
    current_schema: Option<&tombi_schema_store::CurrentSchema<'_>>,
    schema_context: &tombi_schema_store::SchemaContext<'_>,
    comment_directives: Option<
        impl IntoIterator<Item = &'a tombi_ast_syntax::TombiValueCommentDirective> + 'a,
    >,
    common_rules: Option<&tombi_comment_directive::value::CommonLintRules>,
) -> Result<crate::Valid, crate::Invalid>
where
    T: tombi_document_tree_syntax::ValueImpl,
{
    let mut diagnostics = Vec::with_capacity(1);
    handle_deprecated(
        &mut diagnostics,
        deprecation,
        accessors,
        value,
        current_schema,
        schema_context,
        comment_directives,
        common_rules,
    );

    if diagnostics.is_empty() {
        Ok(crate::Valid::new())
    } else {
        Err(crate::Invalid {
            assertion_failed: false,
            match_evidence: Default::default(),
            diagnostics,
            local_evaluated_locations: Default::default(),
        })
    }
}

#[allow(clippy::result_large_err)]
pub(crate) fn merge_validation_results(
    primary: Result<crate::Valid, crate::Invalid>,
    secondary: Result<crate::Valid, crate::Invalid>,
) -> Result<crate::Valid, crate::Invalid> {
    match (primary, secondary) {
        (Ok(mut left), Ok(right)) => {
            left.merge_from(right);
            Ok(left)
        }
        (Err(mut error), Ok(result)) | (Ok(result), Err(mut error)) => {
            error.local_evaluated_locations.merge_from(result);
            Err(error)
        }
        (Err(mut left), Err(right)) => {
            left.assertion_failed |= right.assertion_failed;
            left.match_evidence.merge_from(*right.match_evidence);
            left.diagnostics.extend(right.diagnostics);
            left.local_evaluated_locations
                .merge_from(right.local_evaluated_locations);
            Err(left)
        }
    }
}

#[allow(clippy::result_large_err)]
pub(crate) fn filter_table_strict_additional_diagnostics(
    mut error: crate::Invalid,
) -> Result<crate::Valid, crate::Invalid> {
    error
        .diagnostics
        .retain(|diagnostic| diagnostic.code() != "jsonschema/table-strict-additional-keys");

    if error.diagnostics.is_empty() && !error.assertion_failed {
        Ok(error.local_evaluated_locations)
    } else {
        Err(error)
    }
}

pub fn validate_adjacent_applicators<'a: 'b, 'b, T>(
    value: &'a T,
    accessors: &'a [tombi_schema_store::Accessor],
    one_of_schema: Option<&'a tombi_schema_store::OneOfSchema>,
    any_of_schema: Option<&'a tombi_schema_store::AnyOfSchema>,
    all_of_schema: Option<&'a tombi_schema_store::AllOfSchema>,
    not_schema: Option<&'a tombi_schema_store::NotSchema>,
    current_schema: &'a tombi_schema_store::CurrentSchema<'a>,
    schema_context: &'a tombi_schema_store::SchemaContext<'a>,
    comment_directives: Option<&'a [tombi_ast_syntax::TombiValueCommentDirective]>,
    common_rules: Option<&'a tombi_comment_directive::value::CommonLintRules>,
) -> BoxFuture<'b, Result<crate::Valid, crate::Invalid>>
where
    T: Validate + tombi_document_tree_syntax::ValueImpl + Sync + Send + std::fmt::Debug,
{
    async move {
        if one_of_schema.is_none()
            && any_of_schema.is_none()
            && all_of_schema.is_none()
            && not_schema.is_none()
        {
            return Ok(crate::Valid::new());
        }

        let mut result = Ok(crate::Valid::new());

        if let Some(one_of_schema) = one_of_schema {
            let adjacent_result = validate_one_of(
                value,
                accessors,
                one_of_schema,
                current_schema,
                schema_context,
                comment_directives,
                common_rules,
            )
            .await;
            result = merge_validation_results(result, adjacent_result);
        }
        if let Some(any_of_schema) = any_of_schema {
            let adjacent_result = validate_any_of(
                value,
                accessors,
                any_of_schema,
                current_schema,
                schema_context,
                comment_directives,
                common_rules,
            )
            .await;
            result = merge_validation_results(result, adjacent_result);
        }
        if let Some(all_of_schema) = all_of_schema {
            let adjacent_result = validate_all_of(
                value,
                accessors,
                all_of_schema,
                current_schema,
                schema_context,
                comment_directives,
                common_rules,
            )
            .await;
            result = merge_validation_results(result, adjacent_result);
        }
        if let Some(not_schema) = not_schema {
            result = merge_validation_results(
                result,
                not_schema::validate_not(
                    value,
                    accessors,
                    not_schema,
                    current_schema,
                    schema_context,
                    comment_directives.map(|directives| directives.iter()),
                    common_rules,
                )
                .await,
            );
        }

        result
    }
    .boxed()
}

pub fn validate_mismatched_schema<'a: 'b, 'b, T>(
    value: &'a T,
    accessors: &'a [tombi_schema_store::Accessor],
    current_schema: &'a tombi_schema_store::CurrentSchema<'a>,
    schema_context: &'a tombi_schema_store::SchemaContext<'a>,
    comment_directives: Option<&'a [tombi_ast_syntax::TombiValueCommentDirective]>,
    common_rules: Option<&'a tombi_comment_directive::value::CommonLintRules>,
) -> BoxFuture<'b, Result<crate::Valid, crate::Invalid>>
where
    T: Validate + tombi_document_tree_syntax::ValueImpl + Sync + Send + std::fmt::Debug,
{
    async move {
        if current_schema
            .semantic_schema
            .as_deref()
            .is_some_and(|schema| {
                !schema.has_type_assertion() && !schema.has_direct_literal_assertion()
            })
        {
            let (one_of, any_of, all_of, not) = current_schema.schema_view.adjacent_applicators();
            validate_adjacent_applicators(
                value,
                accessors,
                one_of,
                any_of,
                all_of,
                not,
                current_schema,
                schema_context,
                comment_directives,
                common_rules,
            )
            .await
        } else {
            handle_type_mismatch(
                current_schema.schema_view.value_type().await,
                value.value_type(),
                value.span(),
                comment_directives,
                common_rules,
            )
        }
    }
    .boxed()
}

pub fn validate_resolved_schema<'a: 'b, 'b, T>(
    value: &'a T,
    accessors: &'a [tombi_schema_store::Accessor],
    resolved_schema: &'a tombi_schema_store::CurrentSchema<'a>,
    schema_context: &'a tombi_schema_store::SchemaContext<'a>,
    comment_directives: Option<&'a [tombi_ast_syntax::TombiValueCommentDirective]>,
    common_rules: Option<&'a tombi_comment_directive::value::CommonLintRules>,
) -> BoxFuture<'b, Option<Result<crate::Valid, crate::Invalid>>>
where
    T: Validate + tombi_document_tree_syntax::ValueImpl + Sync + Send + std::fmt::Debug,
{
    async move {
        let _cycle_guard = schema_context
            .schema_visits
            .get_schema_view_cycle_guard(&resolved_schema.schema_view, accessors)?;

        match (value.value_type(), resolved_schema.schema_view.as_ref()) {
            (
                tombi_document_tree_syntax::ValueType::Boolean,
                tombi_schema_store::SchemaView::Boolean(_),
            )
            | (
                tombi_document_tree_syntax::ValueType::Integer,
                tombi_schema_store::SchemaView::Integer(_)
                | tombi_schema_store::SchemaView::Float(_),
            )
            | (
                tombi_document_tree_syntax::ValueType::Float,
                tombi_schema_store::SchemaView::Float(_),
            )
            | (
                tombi_document_tree_syntax::ValueType::String,
                tombi_schema_store::SchemaView::String(_),
            )
            | (
                tombi_document_tree_syntax::ValueType::OffsetDateTime,
                tombi_schema_store::SchemaView::OffsetDateTime(_),
            )
            | (
                tombi_document_tree_syntax::ValueType::LocalDateTime,
                tombi_schema_store::SchemaView::LocalDateTime(_),
            )
            | (
                tombi_document_tree_syntax::ValueType::LocalDate,
                tombi_schema_store::SchemaView::LocalDate(_),
            )
            | (
                tombi_document_tree_syntax::ValueType::LocalTime,
                tombi_schema_store::SchemaView::LocalTime(_),
            )
            | (
                tombi_document_tree_syntax::ValueType::Table,
                tombi_schema_store::SchemaView::Table(_),
            )
            | (
                tombi_document_tree_syntax::ValueType::Array,
                tombi_schema_store::SchemaView::Array(_),
            ) => {
                let result = value
                    .validate(accessors, Some(resolved_schema), schema_context)
                    .await;
                Some(mark_type_match(
                    result,
                    resolved_schema
                        .semantic_schema
                        .as_deref()
                        .is_some_and(|schema| schema.has_direct_type_assertion()),
                    true,
                ))
            }
            (_, tombi_schema_store::SchemaView::Null) => None,
            (_, tombi_schema_store::SchemaView::Anything(_)) => {
                if let Some(projected_schema) =
                    project_current_schema_for_value(value, Some(resolved_schema), schema_context)
                {
                    Some(
                        value
                            .validate(accessors, Some(&projected_schema), schema_context)
                            .await,
                    )
                } else {
                    Some(handle_anything_schema(value))
                }
            }
            (_, tombi_schema_store::SchemaView::Nothing(_)) => Some(handle_nothing_schema(value)),
            (_, tombi_schema_store::SchemaView::Boolean(_))
            | (_, tombi_schema_store::SchemaView::Integer(_))
            | (_, tombi_schema_store::SchemaView::Float(_))
            | (_, tombi_schema_store::SchemaView::String(_))
            | (_, tombi_schema_store::SchemaView::OffsetDateTime(_))
            | (_, tombi_schema_store::SchemaView::LocalDateTime(_))
            | (_, tombi_schema_store::SchemaView::LocalDate(_))
            | (_, tombi_schema_store::SchemaView::LocalTime(_))
            | (_, tombi_schema_store::SchemaView::Table(_))
            | (_, tombi_schema_store::SchemaView::Array(_)) => {
                let result = validate_mismatched_schema(
                    value,
                    accessors,
                    resolved_schema,
                    schema_context,
                    comment_directives,
                    common_rules,
                )
                .await;
                Some(mark_type_match(
                    result,
                    resolved_schema
                        .semantic_schema
                        .as_deref()
                        .is_some_and(|schema| schema.has_direct_type_assertion()),
                    false,
                ))
            }
            (_, tombi_schema_store::SchemaView::OneOf(one_of_schema)) => Some(
                validate_one_of(
                    value,
                    accessors,
                    one_of_schema,
                    resolved_schema,
                    schema_context,
                    comment_directives,
                    common_rules,
                )
                .await,
            ),
            (_, tombi_schema_store::SchemaView::AnyOf(any_of_schema)) => Some(
                validate_any_of(
                    value,
                    accessors,
                    any_of_schema,
                    resolved_schema,
                    schema_context,
                    comment_directives,
                    common_rules,
                )
                .await,
            ),
            (_, tombi_schema_store::SchemaView::AllOf(all_of_schema)) => Some(
                validate_all_of(
                    value,
                    accessors,
                    all_of_schema,
                    resolved_schema,
                    schema_context,
                    comment_directives,
                    common_rules,
                )
                .await,
            ),
        }
    }
    .boxed()
}

#[cfg(test)]
mod tests {
    use super::{
        filter_table_strict_additional_diagnostics, is_assertion_success,
        is_multiple_of_with_tolerance, merge_validation_results, with_lint_diagnostics,
    };

    use pretty_assertions::assert_eq;

    #[test]
    fn assertion_success_allows_warning_only_invalid() {
        let warning_only_invalid = crate::Invalid {
            assertion_failed: false,
            match_evidence: Default::default(),
            diagnostics: vec![tombi_diagnostic::Diagnostic::new_warning(
                "warn",
                "jsonschema/warn-code",
                tombi_text::Span::default(),
            )],
            local_evaluated_locations: crate::Valid::default(),
        };
        assert!(is_assertion_success(&Ok(crate::Valid::new())));
        assert!(is_assertion_success(&Err(warning_only_invalid)));
    }

    #[test]
    fn assertion_success_is_independent_of_diagnostic_level() {
        let lint_only_error = crate::Invalid {
            assertion_failed: false,
            match_evidence: Default::default(),
            diagnostics: vec![tombi_diagnostic::Diagnostic::new_error(
                "lint error",
                "jsonschema/lint-code",
                tombi_text::Span::default(),
            )],
            local_evaluated_locations: crate::Valid::default(),
        };

        assert!(is_assertion_success(&Err(lint_only_error)));
    }

    #[test]
    fn multiple_of_tolerance_handles_common_fp_noise() {
        assert!(is_multiple_of_with_tolerance(0.3, 0.1));
        assert!(is_multiple_of_with_tolerance(1.2, 0.3));
        assert!(!is_multiple_of_with_tolerance(0.31, 0.1));
    }

    #[test]
    fn filter_drops_only_table_strict_additional_diagnostics() {
        let result = filter_table_strict_additional_diagnostics(crate::Invalid {
            assertion_failed: false,
            match_evidence: Default::default(),
            diagnostics: vec![
                tombi_diagnostic::Diagnostic::new_warning(
                    "strict additional",
                    "jsonschema/table-strict-additional-keys",
                    tombi_text::Span::default(),
                ),
                tombi_diagnostic::Diagnostic::new_warning(
                    "other warning",
                    "jsonschema/deprecated",
                    tombi_text::Span::default(),
                ),
            ],
            local_evaluated_locations: crate::Valid::default(),
        });

        let err = result.expect_err("non-strict diagnostics should remain");
        assert_eq!(err.diagnostics.len(), 1);
        assert_eq!(err.diagnostics[0].code(), "jsonschema/deprecated");
    }

    #[test]
    fn filter_turns_strict_additional_only_invalid_into_success() {
        let result = filter_table_strict_additional_diagnostics(crate::Invalid {
            assertion_failed: false,
            match_evidence: Default::default(),
            diagnostics: vec![tombi_diagnostic::Diagnostic::new_warning(
                "strict additional",
                "jsonschema/table-strict-additional-keys",
                tombi_text::Span::default(),
            )],
            local_evaluated_locations: crate::Valid::default(),
        });

        assert!(result.is_ok());
    }

    #[test]
    fn filter_keeps_suppressed_assertion_failure_invalid() {
        let result = filter_table_strict_additional_diagnostics(crate::Invalid {
            assertion_failed: true,
            match_evidence: Default::default(),
            diagnostics: vec![],
            local_evaluated_locations: crate::Valid::default(),
        });

        assert!(result.is_err());
    }

    #[test]
    fn merge_validation_results_combines_evaluated_locations() {
        let mut left = crate::Valid::new();
        left.mark_property("foo");

        let mut right = crate::Valid::new();
        right.mark_index(2);

        let merged = merge_validation_results(Ok(left), Ok(right)).expect("merge should succeed");

        assert!(merged.properties.contains("foo"));
        assert!(merged.indices.contains(&2));
    }

    #[test]
    fn with_lint_diagnostics_preserves_evaluated_locations() {
        let mut evaluated_locations = crate::Valid::new();
        evaluated_locations.mark_property("foo");

        let result = with_lint_diagnostics(
            Ok(evaluated_locations),
            vec![tombi_diagnostic::Diagnostic::new_warning(
                "lint warning",
                "jsonschema/lint-warning",
                tombi_text::Span::default(),
            )],
        )
        .expect_err("lint warnings should still surface");

        assert!(result.local_evaluated_locations.properties.contains("foo"));
    }
}
