use itertools::Itertools;
use tombi_ast_syntax::{AstNode, AstToken};
use tombi_config::TomlVersion;
use tombi_text::IntoLsp;
use tower_lsp_server::gen_lsp_types::{
    CodeAction, CodeActionKind, DocumentChange, Edit, OptionalVersionedTextDocumentIdentifier,
    TextDocumentEdit, TextDocumentIdentifier, TextEdit, WorkspaceEdit,
};

use super::CodeActionRefactorRewriteName;

/// The section (root or `[table]` / `[[array_of_tables]]` header) owning key-values.
enum Section<'t> {
    Root(tombi_ast_syntax::Root<'t>),
    Table(tombi_ast_syntax::Table<'t>),
    ArrayOfTable(tombi_ast_syntax::ArrayOfTable<'t>),
}

impl<'t> Section<'t> {
    fn from_node(node: tombi_ast_syntax::TomlNode<'t>) -> Option<Self> {
        match node {
            tombi_ast_syntax::TomlNode::Root(root) => Some(Section::Root(root)),
            tombi_ast_syntax::TomlNode::Table(table) => Some(Section::Table(table)),
            tombi_ast_syntax::TomlNode::ArrayOfTable(array_of_table) => {
                Some(Section::ArrayOfTable(array_of_table))
            }
            _ => None,
        }
    }

    fn header(&self) -> Option<tombi_ast_syntax::Keys<'t>> {
        match self {
            Section::Root(_) => None,
            Section::Table(table) => table.header(),
            Section::ArrayOfTable(array_of_table) => array_of_table.header(),
        }
    }

    fn key_values(&self) -> Vec<tombi_ast_syntax::KeyValue<'t>> {
        match self {
            Section::Root(root) => root.key_values().collect(),
            Section::Table(table) => table.key_values().collect(),
            Section::ArrayOfTable(array_of_table) => array_of_table.key_values().collect(),
        }
    }

    /// The end of the header line, without its trailing comment.
    fn header_end(&self) -> Option<tombi_text::Offset> {
        match self {
            Section::Root(_) => None,
            Section::Table(table) => table
                .header_trailing_comment()
                .map(|comment| comment.syntax().span().end)
                .or_else(|| table.bracket_end().map(|token| token.span().end)),
            Section::ArrayOfTable(array_of_table) => array_of_table
                .header_trailing_comment()
                .map(|comment| comment.syntax().span().end)
                .or_else(|| {
                    array_of_table
                        .double_bracket_end()
                        .map(|token| token.span().end)
                }),
        }
    }
}

/// Convert an inline table to a table.
///
/// Before
///
/// ```toml
/// [dependencies]
/// serde = { version = "1.0", features = ["derive"] }
/// ```
///
/// After applying "Convert Inline Table to Table"
///
/// ```toml
/// [dependencies]
///
/// [dependencies.serde]
/// version = "1.0"
/// features = ["derive"]
/// ```
pub fn inline_table_to_table_code_action(
    text_document_uri: &tombi_uri::Uri,
    line_index: &tombi_text::LineIndex,
    encoding: tombi_text::EncodingKind,
    root: &tombi_ast_syntax::Root<'_>,
    offset: tombi_text::Offset,
) -> Option<CodeAction> {
    let source = root.syntax().line_index().text();

    // `nodes_at_offset` yields nodes from the innermost, so a key-value directly
    // owned by a section is followed by that section.
    let (key_value, section) =
        root.nodes_at_offset(offset)
            .tuple_windows()
            .find_map(|(node, parent)| match node {
                tombi_ast_syntax::TomlNode::KeyValue(key_value) => {
                    Section::from_node(parent).map(|section| (key_value, section))
                }
                _ => None,
            })?;

    let Some(tombi_ast_syntax::Value::InlineTable(inline_table)) = key_value.value() else {
        return None;
    };
    let keys = key_value.keys()?;
    let [key] = keys.keys().collect_vec()[..] else {
        return None;
    };
    if inline_table.has_inner_comments() {
        return None;
    }

    let mut header_keys = section
        .header()
        .map(|header| header.keys().map(|key| key.syntax().text()).collect_vec())
        .unwrap_or_default();
    header_keys.push(key.syntax().text());

    let leading_comments = key_value.leading_comments().collect_vec();
    let trailing_comment = key_value.trailing_comment();
    // The key-value span also covers the line breaks before its leading comments.
    let block_start = leading_comments
        .first()
        .map(|comment| comment.syntax().span().start)
        .unwrap_or(keys.span().start);
    let block_end = trailing_comment
        .as_ref()
        .map(|comment| comment.syntax().span().end)
        .unwrap_or(inline_table.span().end);

    let mut lines = leading_comments
        .iter()
        .map(|comment| comment.syntax().text().to_string())
        .collect_vec();
    let mut header_line = format!("[{}]", header_keys.iter().join("."));
    if let Some(comment) = &trailing_comment {
        header_line.push(' ');
        header_line.push_str(comment.syntax().text());
    }
    lines.push(header_line);
    for inner_key_value in inline_table.key_values() {
        lines.push(key_value_text(source, &inner_key_value)?.to_string());
    }
    let block = lines.join("\n");

    let section_key_values = section.key_values();
    let position = section_key_values
        .iter()
        .position(|kv| kv.span() == key_value.span())?;
    let last_key_value_end = key_value_end(section_key_values.last()?)?;

    // The new table is separated from the surrounding items by blank lines.
    let edits = if position + 1 == section_key_values.len() {
        let mut new_text = if position == 0 {
            block
        } else {
            format!("\n{block}")
        };
        if next_line_has_content(source, block_end) {
            new_text.push('\n');
        }
        vec![(
            tombi_text::Span::new(line_start(source, block_start), block_end),
            new_text,
        )]
    } else {
        let removal_start = line_start(source, block_start);
        let mut removal_end = after_line_break(source, block_end);
        // Removing a key-value group must not leave two blank lines in a row.
        let after_blank_line =
            position == 0 || ends_with_blank_line(&source[..usize::from(removal_start)]);
        if after_blank_line && !next_line_has_content(source, block_end) {
            removal_end = after_line_break(source, removal_end);
        }
        let mut new_text = format!("\n\n{block}");
        if next_line_has_content(source, last_key_value_end) {
            new_text.push('\n');
        }
        vec![
            (
                tombi_text::Span::new(removal_start, removal_end),
                String::new(),
            ),
            (tombi_text::Span::empty(last_key_value_end), new_text),
        ]
    };

    if !preserves_document_directives(root, &edits) {
        return None;
    }

    Some(build_code_action(
        CodeActionRefactorRewriteName::InlineTableToTable,
        source,
        text_document_uri,
        line_index,
        encoding,
        edits,
    ))
}

/// Convert a table to an inline table.
///
/// Before
///
/// ```toml
/// [dependencies]
///
/// [dependencies.serde]
/// version = "1.0"
/// features = ["derive"]
/// ```
///
/// After applying "Convert Table to Inline Table"
///
/// ```toml
/// [dependencies]
/// serde = { version = "1.0", features = ["derive"] }
/// ```
pub fn table_to_inline_table_code_action(
    text_document_uri: &tombi_uri::Uri,
    line_index: &tombi_text::LineIndex,
    encoding: tombi_text::EncodingKind,
    root: &tombi_ast_syntax::Root<'_>,
    offset: tombi_text::Offset,
    toml_version: TomlVersion,
) -> Option<CodeAction> {
    let source = root.syntax().line_index().text();

    let table = root.nodes_at_offset(offset).find_map(|node| match node {
        tombi_ast_syntax::TomlNode::Table(table) if table.contains_header(offset) => Some(table),
        _ => None,
    })?;

    let header_keys = table.header()?.keys().collect_vec();
    if header_keys.is_empty() {
        return None;
    }

    // Only the header comments can be carried over to the new key-value.
    let leading_comments = table.header_leading_comments().collect_vec();
    let trailing_comment = table.header_trailing_comment();
    let table_span = table.span();
    let comment_count = root
        .comments()
        .filter(|comment| table_span.contains(comment.syntax().span().start))
        .count();
    if comment_count != leading_comments.len() + usize::from(trailing_comment.is_some()) {
        return None;
    }

    let key_value_texts = table
        .key_values()
        .map(|key_value| key_value_text(source, &key_value))
        .collect::<Option<Vec<_>>>()?;

    let header_contents = header_keys
        .iter()
        .map(|key| key.content_lossy(toml_version))
        .collect_vec();
    let (section, prefix_len) = find_parent_section(root, &table, &header_contents, toml_version)?;

    let mut block = leading_comments
        .iter()
        .map(|comment| format!("{}\n", comment.syntax().text()))
        .join("");
    block.push_str(
        &header_keys[prefix_len..]
            .iter()
            .map(|key| key.syntax().text())
            .join("."),
    );
    if key_value_texts.is_empty() {
        block.push_str(" = {}");
    } else {
        block.push_str(&format!(" = {{ {} }}", key_value_texts.iter().join(", ")));
    }
    if let Some(comment) = trailing_comment {
        block.push(' ');
        block.push_str(comment.syntax().text());
    }

    // Remove the table with the blank lines before it, so that the blank lines before
    // the next header (or the end of the document) are kept.
    let next_item_start = root
        .table_or_array_of_tables()
        .map(|item| item.syntax().span().start)
        .find(|start| *start >= table_span.end)
        .unwrap_or(tombi_text::Offset::of(source));
    let removal = tombi_text::Span::new(
        content_end(source, table_span.start),
        content_end(source, next_item_start),
    );

    // The new key-value is separated from the other key-values by a blank line.
    let (insertion_offset, insertion_text) =
        match section.key_values().last().and_then(key_value_end) {
            Some(end) => (end, format!("\n\n{block}")),
            None => match section.header_end() {
                Some(end) => (end, format!("\n{block}")),
                None => {
                    // A root without key-values: put the key-value before the first header.
                    let first_item_start = root
                        .table_or_array_of_tables()
                        .next()?
                        .syntax()
                        .span()
                        .start;
                    (first_item_start, format!("{block}\n\n"))
                }
            },
        };

    let edits = if removal.start <= insertion_offset && insertion_offset <= table_span.start {
        // The key-value goes right where the table was.
        let mut new_text = format!(
            "{}{}",
            &source[tombi_text::Span::new(removal.start, insertion_offset)],
            insertion_text.trim_end()
        );
        if next_line_has_content(source, removal.end) {
            new_text.push('\n');
        }
        vec![(removal, new_text)]
    } else if removal.start < insertion_offset && insertion_offset < removal.end {
        return None;
    } else {
        let mut insertion_text = insertion_text;
        if next_line_has_content(source, insertion_offset) {
            insertion_text.push('\n');
        }
        vec![
            (removal, String::new()),
            (tombi_text::Span::empty(insertion_offset), insertion_text),
        ]
    };

    if !preserves_document_directives(root, &edits) {
        return None;
    }

    Some(build_code_action(
        CodeActionRefactorRewriteName::TableToInlineTable,
        source,
        text_document_uri,
        line_index,
        encoding,
        edits,
    ))
}

/// Find the nearest section explicitly declaring an ancestor table of `header_contents`.
///
/// Returns the section and the number of header keys it covers, or `None` when the
/// table cannot be inlined because another header defines one of its sub-tables.
fn find_parent_section<'t>(
    root: &tombi_ast_syntax::Root<'t>,
    table: &tombi_ast_syntax::Table<'t>,
    header_contents: &[String],
    toml_version: TomlVersion,
) -> Option<(Section<'t>, usize)> {
    let items = root
        .table_or_array_of_tables()
        .map(|item| {
            let (header, is_array_of_table) = match &item {
                tombi_ast_syntax::TableOrArrayOfTable::Table(table) => (table.header(), false),
                tombi_ast_syntax::TableOrArrayOfTable::ArrayOfTable(array_of_table) => {
                    (array_of_table.header(), true)
                }
            };
            let header = header
                .map(|header| {
                    header
                        .keys()
                        .map(|key| key.content_lossy(toml_version))
                        .collect_vec()
                })
                .unwrap_or_default();
            (item, header, is_array_of_table)
        })
        .collect_vec();
    let target = items
        .iter()
        .position(|(item, _, _)| item.syntax().span() == table.span())?;

    // A header under `[[a]]` belongs to its last element, which spans up to the next `[[a]]`.
    // Restrict the search to the element of each array of tables enclosing the table.
    let mut scope = 0..items.len();
    for (index, (_, header, is_array_of_table)) in items.iter().enumerate() {
        if *is_array_of_table
            && header.len() < header_contents.len()
            && header_contents.starts_with(header)
        {
            if index < target {
                scope.start = scope.start.max(index);
            } else {
                scope.end = scope.end.min(index);
            }
        }
    }
    let scoped_items = &items[scope.clone()];

    // Any other header under the table (e.g. `[a.b.c]` for `[a.b]`) would conflict
    // with the inline table, wherever it appears in the scope.
    if scoped_items.iter().any(|(_, header, _)| {
        header.len() > header_contents.len() && header.starts_with(header_contents)
    }) {
        return None;
    }

    for prefix_len in (1..header_contents.len()).rev() {
        let prefix = &header_contents[..prefix_len];
        // Only the element header itself can own key-values of an array of tables.
        let candidate = scoped_items
            .iter()
            .enumerate()
            .find(|(index, (_, header, is_array_of_table))| {
                header.as_slice() == prefix && (!*is_array_of_table || *index == 0)
            })
            .map(|(_, item)| item);

        match candidate {
            Some((tombi_ast_syntax::TableOrArrayOfTable::Table(table), _, _)) => {
                return Some((Section::Table(*table), prefix_len));
            }
            Some((tombi_ast_syntax::TableOrArrayOfTable::ArrayOfTable(array_of_table), _, _)) => {
                return Some((Section::ArrayOfTable(*array_of_table), prefix_len));
            }
            None => {}
        }
    }

    Some((Section::Root(*root), 0))
}

/// Whether applying `edits` keeps the document directives (`#:schema`, `#:tombi`) as they are.
///
/// Document directives are read from the comments at the top of the document, so moving
/// items or comments around may enable or disable them.
fn preserves_document_directives(
    root: &tombi_ast_syntax::Root<'_>,
    edits: &[(tombi_text::Span, String)],
) -> bool {
    let source = root.syntax().line_index().text();
    let mut new_source = source.to_string();
    for (span, new_text) in edits
        .iter()
        .sorted_by_key(|(span, _)| std::cmp::Reverse(span.start))
    {
        new_source.replace_range(usize::from(span.start)..usize::from(span.end), new_text);
    }
    let parsed = tombi_parser::parse(&new_source);

    document_directive_texts(root) == document_directive_texts(&parsed.root())
}

fn document_directive_texts(root: &tombi_ast_syntax::Root<'_>) -> Vec<String> {
    root.dangling_comment_groups()
        .flat_map(|group| {
            group
                .into_comments()
                .map(|comment| *comment.as_ref())
                .collect_vec()
        })
        .chain(
            root.first_item_leading_comments()
                .map(|comment| *comment.as_ref()),
        )
        .filter(|comment| {
            comment.get_document_schema_directive(None).is_some()
                || comment.get_tombi_document_directive().is_some()
        })
        .map(|comment| comment.syntax().text().to_string())
        .collect()
}

/// The source text of a key-value without its comments.
fn key_value_text<'s>(
    source: &'s str,
    key_value: &tombi_ast_syntax::KeyValue<'_>,
) -> Option<&'s str> {
    let span = tombi_text::Span::new(
        key_value.keys()?.span().start,
        key_value.value()?.span().end,
    );
    Some(&source[span])
}

/// The end of a key-value, including its trailing comment.
fn key_value_end(key_value: &tombi_ast_syntax::KeyValue<'_>) -> Option<tombi_text::Offset> {
    key_value
        .trailing_comment()
        .map(|comment| comment.syntax().span().end)
        .or_else(|| key_value.value().map(|value| value.span().end))
}

/// The end of the content before `offset`, skipping whitespace and line breaks.
fn content_end(source: &str, offset: tombi_text::Offset) -> tombi_text::Offset {
    tombi_text::Offset::of(source[..usize::from(offset)].trim_end())
}

/// Whether the line after the one ending at `offset` has content, so that a blank line
/// must be inserted to separate it.
fn next_line_has_content(source: &str, offset: tombi_text::Offset) -> bool {
    let next_line_start = usize::from(after_line_break(source, offset));
    next_line_start > usize::from(offset)
        && source[next_line_start..]
            .lines()
            .next()
            .is_some_and(|line| !line.trim().is_empty())
}

/// Whether `text` ends with a blank line (or is empty).
fn ends_with_blank_line(text: &str) -> bool {
    let text = text.trim_end_matches([' ', '\t']);
    text.is_empty() || text.ends_with("\n\n") || text.ends_with("\n\r\n")
}

/// The start of the line containing `offset` when only indentation precedes it.
fn line_start(source: &str, offset: tombi_text::Offset) -> tombi_text::Offset {
    let before = &source[..usize::from(offset)];
    let trimmed = before.trim_end_matches([' ', '\t']);
    if trimmed.is_empty() || trimmed.ends_with('\n') {
        tombi_text::Offset::of(trimmed)
    } else {
        offset
    }
}

/// The offset just after the line break following `offset`, skipping trailing whitespace.
fn after_line_break(source: &str, offset: tombi_text::Offset) -> tombi_text::Offset {
    let start = usize::from(offset);
    let rest = &source[start..];
    let trimmed = rest.trim_start_matches([' ', '\t']);
    let skipped = rest.len() - trimmed.len();
    let line_break_len = if trimmed.starts_with("\r\n") {
        2
    } else if trimmed.starts_with('\n') {
        1
    } else {
        0
    };
    tombi_text::Offset::of(&source[..start + skipped + line_break_len])
}

fn build_code_action(
    name: CodeActionRefactorRewriteName,
    source: &str,
    text_document_uri: &tombi_uri::Uri,
    line_index: &tombi_text::LineIndex,
    encoding: tombi_text::EncodingKind,
    edits: Vec<(tombi_text::Span, String)>,
) -> CodeAction {
    CodeAction {
        title: name.to_string(),
        kind: Some(CodeActionKind::RefactorRewrite),
        edit: Some(WorkspaceEdit {
            changes: None,
            document_changes: Some(vec![DocumentChange::TextDocumentEdit(TextDocumentEdit {
                text_document: OptionalVersionedTextDocumentIdentifier {
                    text_document_identifier: TextDocumentIdentifier {
                        uri: text_document_uri.to_owned().into(),
                    },
                    version: None,
                },
                edits: edits
                    .into_iter()
                    .map(|(span, new_text)| {
                        // Follow the line ending of the document for the generated lines.
                        let new_text = if source.contains("\r\n") {
                            new_text.replace("\r\n", "\n").replace('\n', "\r\n")
                        } else {
                            new_text
                        };
                        Edit::TextEdit(TextEdit {
                            range: span.into_lsp(line_index, encoding),
                            new_text,
                        })
                    })
                    .collect(),
            })]),
            change_annotations: None,
        }),
        ..Default::default()
    }
}
