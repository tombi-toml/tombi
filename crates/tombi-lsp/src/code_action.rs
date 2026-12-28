use tombi_document_tree_syntax::{TableKind, dig_accessors};
use tombi_schema_store::{Accessor, AccessorContext, AccessorKeyKind};
use tombi_text::IntoLsp;
use tower_lsp_server::gen_lsp_types::{
    CodeAction, CodeActionKind, DocumentChange, Edit, OptionalVersionedTextDocumentIdentifier,
    TextDocumentEdit, TextDocumentIdentifier, TextEdit, WorkspaceEdit,
};

mod table;

pub use table::{inline_table_to_table_code_action, table_to_inline_table_code_action};

pub enum CodeActionRefactorRewriteName {
    DottedKeysToInlineTable,
    InlineTableToDottedKeys,
    DottedKeysToTable,
    InlineTableToTable,
    TableToInlineTable,
    TableToDottedKeys,
}

impl std::fmt::Display for CodeActionRefactorRewriteName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CodeActionRefactorRewriteName::DottedKeysToInlineTable => {
                write!(f, "Convert Dotted Keys to Inline Table")
            }
            CodeActionRefactorRewriteName::InlineTableToDottedKeys => {
                write!(f, "Convert Inline Table to Dotted Keys")
            }
            CodeActionRefactorRewriteName::DottedKeysToTable => {
                write!(f, "Convert Dotted Keys to Table")
            }
            CodeActionRefactorRewriteName::InlineTableToTable => {
                write!(f, "Convert Inline Table to Table")
            }
            CodeActionRefactorRewriteName::TableToInlineTable => {
                write!(f, "Convert Table to Inline Table")
            }
            CodeActionRefactorRewriteName::TableToDottedKeys => {
                write!(f, "Convert Table to Dotted Keys")
            }
        }
    }
}

pub fn dot_keys_to_inline_table_code_action(
    text_document_uri: &tombi_uri::Uri,
    line_index: &tombi_text::LineIndex,
    encoding: tombi_text::EncodingKind,
    _root: &tombi_ast_syntax::Root<'_>,
    document_tree: &tombi_document_tree_syntax::DocumentTree<'_>,
    accessors: &[Accessor],
    contexts: &[AccessorContext],
) -> Option<CodeAction> {
    if accessors.len() < 2 {
        return None;
    }
    debug_assert!(accessors.len() == contexts.len());
    let AccessorContext::Key(parent_key_context) = &contexts[accessors.len() - 2] else {
        return None;
    };

    let (accessor, value) = dig_accessors(document_tree, &accessors[..accessors.len() - 1])?;

    match (accessor, value) {
        (Accessor::Key(_), tombi_document_tree_syntax::Value::Table(table))
            if table.len() == 1
                && matches!(
                    parent_key_context.kind,
                    AccessorKeyKind::Dotted | AccessorKeyKind::KeyValue
                )
                && !matches!(table.kind(), TableKind::InlineTable { .. }) =>
        {
            let (key, value) = table.key_values().iter().next().unwrap();
            // An inline table cannot be extended, so every key under it has to come from the
            // one key-value being converted.
            if !is_single_key_value(value) {
                return None;
            }
            // Copy the keys as written, so that quoted keys stay quoted.
            let source = line_index.text();

            Some(CodeAction {
                title: CodeActionRefactorRewriteName::DottedKeysToInlineTable.to_string(),
                kind: Some(CodeActionKind::RefactorRewrite),
                edit: Some(WorkspaceEdit {
                    changes: None,
                    document_changes: Some(vec![DocumentChange::TextDocumentEdit(
                        TextDocumentEdit {
                            text_document: OptionalVersionedTextDocumentIdentifier {
                                text_document_identifier: TextDocumentIdentifier {
                                    uri: text_document_uri.to_owned().into(),
                                },
                                version: None,
                            },
                            edits: vec![
                                Edit::TextEdit(TextEdit {
                                    range: tombi_text::Span::new(
                                        parent_key_context.span.start,
                                        value.span().start,
                                    )
                                    .into_lsp(line_index, encoding),
                                    new_text: format!(
                                        "{} = {{ {}{}",
                                        &source[parent_key_context.span],
                                        &source[key.span()],
                                        if table.kind() == TableKind::KeyValue {
                                            " = "
                                        } else {
                                            "."
                                        }
                                    ),
                                }),
                                Edit::TextEdit(TextEdit {
                                    range: tombi_text::Span::empty(value.symbol_span().end)
                                        .into_lsp(line_index, encoding),
                                    new_text: " }".to_string(),
                                }),
                            ],
                        },
                    )]),
                    change_annotations: None,
                }),
                ..Default::default()
            })
        }
        _ => None,
    }
}

/// Whether `value` is defined by one key-value, i.e. no dotted table under it has several keys.
fn is_single_key_value(value: &tombi_document_tree_syntax::Value<'_>) -> bool {
    match value {
        tombi_document_tree_syntax::Value::Table(table)
            if !matches!(table.kind(), TableKind::InlineTable { .. }) =>
        {
            table.len() == 1 && table.key_values().values().all(is_single_key_value)
        }
        _ => true,
    }
}

pub fn inline_table_to_dot_keys_code_action(
    text_document_uri: &tombi_uri::Uri,
    line_index: &tombi_text::LineIndex,
    encoding: tombi_text::EncodingKind,
    root: &tombi_ast_syntax::Root<'_>,
    document_tree: &tombi_document_tree_syntax::DocumentTree<'_>,
    accessors: &[Accessor],
    contexts: &[AccessorContext],
) -> Option<CodeAction> {
    if accessors.len() < 2 {
        return None;
    }
    debug_assert!(accessors.len() == contexts.len());
    let AccessorContext::Key(parent_context) = &contexts[accessors.len() - 2] else {
        return None;
    };

    let (_, value) = dig_accessors(document_tree, &accessors[..accessors.len() - 1])?;

    match value {
        tombi_document_tree_syntax::Value::Table(table)
            if table.len() == 1
                && matches!(table.kind(), TableKind::InlineTable { has_comment: false }) =>
        {
            let node = get_ast_inline_table_node(root, table)?;
            if node.has_inner_comments() {
                return None;
            }
            let (key, value) = table.key_values().iter().next()?;
            // Only the first key would get the parent key in front of it.
            if !is_single_key_value(value) {
                return None;
            }

            Some(CodeAction {
                title: CodeActionRefactorRewriteName::InlineTableToDottedKeys.to_string(),
                kind: Some(CodeActionKind::RefactorRewrite),
                edit: Some(WorkspaceEdit {
                    changes: None,
                    document_changes: Some(vec![DocumentChange::TextDocumentEdit(
                        TextDocumentEdit {
                            text_document: OptionalVersionedTextDocumentIdentifier {
                                text_document_identifier: TextDocumentIdentifier {
                                    uri: text_document_uri.to_owned().into(),
                                },
                                version: None,
                            },
                            edits: vec![
                                Edit::TextEdit(TextEdit {
                                    range: tombi_text::Span::new(
                                        parent_context.span.end,
                                        key.span().start,
                                    )
                                    .into_lsp(line_index, encoding),
                                    new_text: ".".to_string(),
                                }),
                                Edit::TextEdit(TextEdit {
                                    range: tombi_text::Span::new(
                                        value.span().end,
                                        table.symbol_span().end,
                                    )
                                    .into_lsp(line_index, encoding),
                                    new_text: "".to_string(),
                                }),
                            ],
                        },
                    )]),
                    change_annotations: None,
                }),
                ..Default::default()
            })
        }
        _ => None,
    }
}

fn get_ast_inline_table_node<'t>(
    root: &tombi_ast_syntax::Root<'t>,
    table: &tombi_document_tree_syntax::Table<'_>,
) -> Option<tombi_ast_syntax::InlineTable<'t>> {
    let target_span = table.span();
    root.inline_table_at_span(target_span)
}
