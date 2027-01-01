use tombi_ast_syntax::AstNode;
use tombi_document_tree_syntax::TryIntoDocumentTree;
use tombi_schema_store::{Accessor, CurrentSchema, SchemaContext};
use tombi_validator::Validate;

mod change;
mod edit;
mod rule;

use change::Change;
use edit::Edit;

/// Applies the formatter rewrite rules to `root`.
///
/// Returns the rewritten source, or `None` when nothing has to be rewritten.
/// The caller parses the returned source again, since the new syntax tree
/// has to borrow the new source.
pub(crate) async fn edit<'a>(
    root: tombi_ast_syntax::Root<'_>,
    source_path: Option<&'a std::path::Path>,
    schema_context: &'a SchemaContext<'a>,
) -> Option<String> {
    let decoded = root.decode_strings(schema_context.toml_version);
    let Ok(document_tree) = root.try_into_document_tree(schema_context.toml_version, &decoded)
    else {
        return None;
    };
    let current_schema = schema_context
        .root_schema
        .and_then(|document_schema| document_schema.as_current_schema());

    let document_value = tombi_document_tree_syntax::Value::from(document_tree);
    let changes = root
        .edit(
            &document_value,
            &[],
            source_path,
            current_schema.as_ref(),
            schema_context,
        )
        .await;
    if changes.is_empty() {
        return None;
    }

    match change::apply(root.syntax(), changes) {
        Ok(source) => Some(source),
        Err(error) => {
            log::error!("failed to apply formatter source rewrite: {error:?}");
            None
        }
    }
}

/// Returns the schema in `schemas` that `value` matches.
///
/// A schema that reports nothing wins. Otherwise the first schema without a failed
/// JSON Schema assertion is used, so a value that only gets a warning,
/// such as `deprecated`, still matches.
async fn find_matching_schema<'a, 's: 'a, T>(
    value: &'a T,
    accessors: &'a [Accessor],
    schemas: &'a [CurrentSchema<'s>],
    schema_context: &'a SchemaContext<'_>,
) -> Option<&'a CurrentSchema<'s>>
where
    T: Validate + Sync,
{
    let mut warned_schema = None;
    for schema in schemas {
        match value
            .validate(accessors, Some(schema), schema_context)
            .await
        {
            Ok(_) => return Some(schema),
            Err(invalid) if !invalid.assertion_failed => {
                warned_schema.get_or_insert(schema);
            }
            Err(_) => {}
        }
    }
    warned_schema
}
