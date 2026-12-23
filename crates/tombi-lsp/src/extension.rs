use tombi_text::IntoLsp as _;

pub trait IntoLsp {
    type Lsp;

    fn into_lsp_type(
        self,
        line_index: &tombi_text::LineIndex,
        encoding: tombi_text::EncodingKind,
    ) -> Self::Lsp;
}

impl IntoLsp for tombi_extension::DocumentLink {
    type Lsp = tower_lsp_server::gen_lsp_types::DocumentLink;

    fn into_lsp_type(
        self,
        line_index: &tombi_text::LineIndex,
        encoding: tombi_text::EncodingKind,
    ) -> Self::Lsp {
        Self::Lsp {
            range: self.span.into_lsp(line_index, encoding),
            target: Some(self.target.into()),
            tooltip: Some(self.tooltip.into_owned()),
            data: None,
        }
    }
}

impl IntoLsp for tombi_extension::InlayHint {
    type Lsp = tower_lsp_server::gen_lsp_types::InlayHint;

    fn into_lsp_type(
        self,
        line_index: &tombi_text::LineIndex,
        encoding: tombi_text::EncodingKind,
    ) -> Self::Lsp {
        Self::Lsp {
            position: self.offset.into_lsp(line_index, encoding),
            label: self.label.into(),
            kind: self.kind.map(|kind| match kind {
                tombi_extension::InlayHintKind::Type => {
                    tower_lsp_server::gen_lsp_types::InlayHintKind::Type
                }
                tombi_extension::InlayHintKind::Parameter => {
                    tower_lsp_server::gen_lsp_types::InlayHintKind::Parameter
                }
            }),
            text_edits: None,
            tooltip: self.tooltip.map(|value| {
                tower_lsp_server::gen_lsp_types::MarkupContent {
                    kind: tower_lsp_server::gen_lsp_types::MarkupKind::Markdown,
                    value,
                }
                .into()
            }),
            padding_left: self.padding_left,
            padding_right: self.padding_right,
            data: None,
        }
    }
}

impl IntoLsp for tombi_extension::TextEdit {
    type Lsp = tower_lsp_server::gen_lsp_types::TextEdit;

    fn into_lsp_type(
        self,
        line_index: &tombi_text::LineIndex,
        encoding: tombi_text::EncodingKind,
    ) -> Self::Lsp {
        Self::Lsp {
            range: self.span.into_lsp(line_index, encoding),
            new_text: self.new_text,
        }
    }
}

impl IntoLsp for tombi_extension::InsertReplaceEdit {
    type Lsp = tower_lsp_server::gen_lsp_types::InsertReplaceEdit;

    fn into_lsp_type(
        self,
        line_index: &tombi_text::LineIndex,
        encoding: tombi_text::EncodingKind,
    ) -> Self::Lsp {
        Self::Lsp {
            new_text: self.new_text,
            insert: self.insert.into_lsp(line_index, encoding),
            replace: self.replace.into_lsp(line_index, encoding),
        }
    }
}

impl IntoLsp for tombi_extension::CompletionTextEdit {
    type Lsp = tower_lsp_server::gen_lsp_types::CompletionItemTextEdit;

    fn into_lsp_type(
        self,
        line_index: &tombi_text::LineIndex,
        encoding: tombi_text::EncodingKind,
    ) -> Self::Lsp {
        match self {
            tombi_extension::CompletionTextEdit::Edit(edit) => {
                Self::Lsp::TextEdit(edit.into_lsp_type(line_index, encoding))
            }
            tombi_extension::CompletionTextEdit::InsertAndReplace(edit) => {
                Self::Lsp::InsertReplaceEdit(edit.into_lsp_type(line_index, encoding))
            }
        }
    }
}

impl IntoLsp for tombi_extension::CompletionContent {
    type Lsp = tower_lsp_server::gen_lsp_types::CompletionItem;

    // `CompletionItem::deprecated` is deprecated in LSP 3.15+, but is still set
    // to keep the wire format unchanged for clients that rely on it.
    #[allow(deprecated)]
    fn into_lsp_type(
        self,
        line_index: &tombi_text::LineIndex,
        encoding: tombi_text::EncodingKind,
    ) -> Self::Lsp {
        use tombi_extension::CompletionContentPriority as Priority;
        use tower_lsp_server::gen_lsp_types::{
            CompletionItem, CompletionItemLabelDetails, Documentation, InsertTextMode,
            MarkupContent, MarkupKind,
        };

        let sorted_text = format!("{}_{}", self.priority.as_prefix(), self.label);
        let omit_detail = self.documentation.is_some()
            && matches!(
                self.priority,
                Priority::TypeHint | Priority::TypeHintTrue | Priority::TypeHintFalse
            );

        let schema_text = self.schema_base_uri.as_ref().and_then(|schema_uri| {
            tombi_schema_store::get_schema_name(schema_uri)
                .map(|name| format!("Schema: [{name}]({schema_uri})\n"))
        });
        let documentation = match self.documentation {
            Some(documentation) => {
                let mut documentation = documentation.trim_end().to_string();
                if let Some(schema_text) = schema_text {
                    documentation.push_str("\n\n");
                    documentation.push_str(&schema_text);
                }
                Some(documentation)
            }
            None => schema_text,
        };

        let (insert_text_format, text_edit, additional_text_edits) = match self.edit {
            Some(edit) => (
                edit.insert_text_format.map(|format| match format {
                    tombi_extension::InsertTextFormat::PlainText => {
                        tower_lsp_server::gen_lsp_types::InsertTextFormat::PlainText
                    }
                    tombi_extension::InsertTextFormat::Snippet => {
                        tower_lsp_server::gen_lsp_types::InsertTextFormat::Snippet
                    }
                }),
                Some(edit.text_edit.into_lsp_type(line_index, encoding)),
                edit.additional_text_edits.map(|edits| {
                    edits
                        .into_iter()
                        .map(|edit| edit.into_lsp_type(line_index, encoding))
                        .collect()
                }),
            ),
            None => (None, None, None),
        };

        let label_details = match self.priority {
            Priority::Custom(_) => Some(CompletionItemLabelDetails {
                detail: None,
                description: self.detail.clone(),
            }),
            Priority::Default => Some(CompletionItemLabelDetails {
                detail: None,
                description: Some(match &self.detail {
                    Some(detail) => format!("[Default] {detail}"),
                    None => "Default".to_string(),
                }),
            }),
            Priority::Const => label_details("Const", &self.detail),
            Priority::Enum => label_details("Enum", &self.detail),
            Priority::Example => label_details("Example", &self.detail),
            Priority::Key => Some(CompletionItemLabelDetails {
                detail: None,
                description: self.detail.clone(),
            }),
            Priority::OptionalKey | Priority::AdditionalKey => Some(CompletionItemLabelDetails {
                detail: Some("?".to_string()),
                description: self.detail.clone(),
            }),
            Priority::TypeHint
            | Priority::TypeHintKey
            | Priority::TypeHintTrue
            | Priority::TypeHintFalse => Some(CompletionItemLabelDetails {
                detail: None,
                description: Some(match &self.detail {
                    Some(detail) if !detail.trim().is_empty() => detail.clone(),
                    _ => "Type Hint".to_string(),
                }),
            }),
        }
        .map(|mut details| {
            if let Some(emoji_icon) = self.emoji_icon {
                details.description = Some(format!(
                    "{} {}",
                    emoji_icon,
                    details.description.unwrap_or_default()
                ));
            }
            details
        });

        CompletionItem {
            label: self.label,
            label_details,
            kind: Some(completion_kind(self.kind)),
            detail: if omit_detail {
                None
            } else {
                self.detail.map(|detail| match self.emoji_icon {
                    Some(emoji_icon) => format!("{emoji_icon} {detail}"),
                    None => detail,
                })
            },
            documentation: documentation.map(|value| {
                Documentation::MarkupContent(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value,
                })
            }),
            sort_text: Some(sorted_text),
            filter_text: self.filter_text,
            insert_text_format,
            text_edit,
            insert_text_mode: Some(InsertTextMode::AdjustIndentation),
            additional_text_edits,
            preselect: self.preselect,
            deprecated: self.deprecated,
            ..Default::default()
        }
    }
}

impl IntoLsp for tombi_extension::CodeActionOrCommand {
    type Lsp = tower_lsp_server::gen_lsp_types::CodeActionResponse;

    fn into_lsp_type(
        self,
        line_index: &tombi_text::LineIndex,
        encoding: tombi_text::EncodingKind,
    ) -> Self::Lsp {
        match self {
            tombi_extension::CodeActionOrCommand::CodeAction(action) => {
                Self::Lsp::CodeAction(action.into_lsp_type(line_index, encoding))
            }
            tombi_extension::CodeActionOrCommand::Command(command) => {
                Self::Lsp::Command(tower_lsp_server::gen_lsp_types::Command {
                    title: command.title,
                    command: command.command,
                    arguments: command.arguments,
                    tooltip: None,
                })
            }
        }
    }
}

impl IntoLsp for tombi_extension::CodeAction {
    type Lsp = tower_lsp_server::gen_lsp_types::CodeAction;

    fn into_lsp_type(
        self,
        line_index: &tombi_text::LineIndex,
        encoding: tombi_text::EncodingKind,
    ) -> Self::Lsp {
        Self::Lsp {
            title: self.title,
            kind: self.kind.map(|kind| match kind {
                tombi_extension::CodeActionKind::RefactorRewrite => {
                    tower_lsp_server::gen_lsp_types::CodeActionKind::RefactorRewrite
                }
            }),
            edit: self
                .edit
                .map(|edit| edit.into_lsp_type(line_index, encoding)),
            disabled: self.disabled.map(|disabled| {
                tower_lsp_server::gen_lsp_types::CodeActionDisabled {
                    reason: disabled.reason,
                }
            }),
            ..Default::default()
        }
    }
}

impl IntoLsp for tombi_extension::WorkspaceEdit {
    type Lsp = tower_lsp_server::gen_lsp_types::WorkspaceEdit;

    fn into_lsp_type(
        self,
        line_index: &tombi_text::LineIndex,
        encoding: tombi_text::EncodingKind,
    ) -> Self::Lsp {
        Self::Lsp {
            changes: self.changes.map(|changes| {
                changes
                    .into_iter()
                    .map(|(uri, document_edits)| {
                        (
                            uri.into(),
                            document_edits
                                .edits
                                .into_iter()
                                .map(range_text_edit)
                                .collect(),
                        )
                    })
                    .collect()
            }),
            document_changes: self.document_changes.map(|changes| match changes {
                tombi_extension::DocumentChanges::Edits(edits) => edits
                    .into_iter()
                    .map(|edit| {
                        tower_lsp_server::gen_lsp_types::DocumentChange::TextDocumentEdit(
                            edit.into_lsp_type(line_index, encoding),
                        )
                    })
                    .collect(),
            }),
            change_annotations: None,
        }
    }
}

impl IntoLsp for tombi_extension::TextDocumentEdit {
    type Lsp = tower_lsp_server::gen_lsp_types::TextDocumentEdit;

    fn into_lsp_type(
        self,
        _line_index: &tombi_text::LineIndex,
        _encoding: tombi_text::EncodingKind,
    ) -> Self::Lsp {
        Self::Lsp {
            text_document:
                tower_lsp_server::gen_lsp_types::OptionalVersionedTextDocumentIdentifier {
                    text_document_identifier:
                        tower_lsp_server::gen_lsp_types::TextDocumentIdentifier {
                            uri: self.text_document.uri.into(),
                        },
                    version: self.text_document.version,
                },
            edits: self
                .edits
                .into_iter()
                .map(|edit| match edit {
                    tombi_extension::OneOf::Left(edit) => {
                        tower_lsp_server::gen_lsp_types::Edit::TextEdit(range_text_edit(edit))
                    }
                    tombi_extension::OneOf::Right(edit) => {
                        tower_lsp_server::gen_lsp_types::Edit::AnnotatedTextEdit(
                            tower_lsp_server::gen_lsp_types::AnnotatedTextEdit {
                                text_edit: range_text_edit(edit.text_edit),
                                annotation_id: edit.annotation_id,
                            },
                        )
                    }
                })
                .collect(),
        }
    }
}

fn range_text_edit(
    edit: tombi_extension::RangeTextEdit,
) -> tower_lsp_server::gen_lsp_types::TextEdit {
    tower_lsp_server::gen_lsp_types::TextEdit {
        range: tower_lsp_server::gen_lsp_types::Range::new(
            tower_lsp_server::gen_lsp_types::Position::new(
                edit.range.start.line,
                edit.range.start.column,
            ),
            tower_lsp_server::gen_lsp_types::Position::new(
                edit.range.end.line,
                edit.range.end.column,
            ),
        ),
        new_text: edit.new_text,
    }
}

fn label_details(
    default: &str,
    detail: &Option<String>,
) -> Option<tower_lsp_server::gen_lsp_types::CompletionItemLabelDetails> {
    Some(
        tower_lsp_server::gen_lsp_types::CompletionItemLabelDetails {
            detail: None,
            description: Some(detail.clone().unwrap_or_else(|| default.to_string())),
        },
    )
}

fn completion_kind(
    kind: tombi_extension::CompletionKind,
) -> tower_lsp_server::gen_lsp_types::CompletionItemKind {
    use tombi_extension::CompletionKind as Kind;
    use tower_lsp_server::gen_lsp_types::CompletionItemKind;

    match kind {
        Kind::Boolean => CompletionItemKind::Constant,
        Kind::Integer | Kind::Float => CompletionItemKind::Value,
        Kind::String => CompletionItemKind::Text,
        Kind::Enum => CompletionItemKind::EnumMember,
        Kind::OffsetDateTime | Kind::LocalDateTime | Kind::LocalDate | Kind::LocalTime => {
            CompletionItemKind::Event
        }
        Kind::Array | Kind::Table => CompletionItemKind::Struct,
        Kind::Key => CompletionItemKind::Field,
        Kind::MagicTrigger => CompletionItemKind::Method,
        Kind::CommentDirective => CompletionItemKind::Keyword,
        Kind::File => CompletionItemKind::File,
    }
}

#[cfg(test)]
mod tests {
    use super::IntoLsp as _;

    #[test]
    fn inlay_hint_tooltip_uses_markdown_markup_content() {
        let source = "a = 1";
        let line_index = tombi_text::LineIndex::new(source);
        let hint = tombi_extension::InlayHint {
            offset: tombi_text::Offset::new(0),
            label: " + [\"std\"]".to_string(),
            kind: Some(tombi_extension::InlayHintKind::TYPE),
            tooltip: Some("Default Features:\n  - `std`".to_string()),
            padding_left: Some(true),
            padding_right: Some(false),
        };

        let lsp_hint = hint.into_lsp_type(&line_index, tombi_text::EncodingKind::Utf16);

        assert_eq!(
            lsp_hint.tooltip,
            Some(
                tower_lsp_server::gen_lsp_types::MarkupContent {
                    kind: tower_lsp_server::gen_lsp_types::MarkupKind::Markdown,
                    value: "Default Features:\n  - `std`".to_string(),
                }
                .into()
            )
        );
    }
}
