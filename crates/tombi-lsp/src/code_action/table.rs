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

    /// The groups of key-values, separated by blank lines or dangling comments.
    fn key_value_groups(&self) -> Vec<tombi_ast_syntax::KeyValueGroup<'t>> {
        let groups = match self {
            Section::Root(root) => root.key_value_groups().collect_vec(),
            Section::Table(table) => table.key_value_groups().collect_vec(),
            Section::ArrayOfTable(array_of_table) => {
                array_of_table.key_value_groups().collect_vec()
            }
        };
        groups
            .into_iter()
            .filter_map(tombi_ast_syntax::DanglingCommentGroupOr::into_item_group)
            .collect()
    }

    /// The end of the key-values and dangling comments of the section, if any.
    ///
    /// New content goes after it, so that a dangling comment stays below the content it was
    /// written after.
    fn body_end(&self, source: &str) -> Option<tombi_text::Offset> {
        let end = match self {
            Section::Root(root) => root
                .table_or_array_of_tables()
                .next()
                .map_or(tombi_text::Offset::of(source), |item| {
                    item.syntax().span().start
                }),
            Section::Table(table) => table.syntax().span().end,
            Section::ArrayOfTable(array_of_table) => array_of_table.syntax().span().end,
        };
        let end = content_end(source, end);
        let header_end = self.header_end();
        if usize::from(end) == 0 || header_end.is_some_and(|header_end| end <= header_end) {
            return None;
        }
        Some(end)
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
/// The action is offered on a key of a key-value owned by a section (not inside an inline
/// table), whose value at that key is a table: the inline table value, or the table of a key
/// followed by other dotted keys. The key under the cursor is the last key of the new table
/// header.
///
/// For dotted keys, every key-value of the section under the same keys moves into the table,
/// with the keys after the header keys and its own comments. The action is offered only when
/// those key-values are all in the same group (key-values not separated by a blank line or a
/// dangling comment) as the key-value under the cursor.
///
/// Before
///
/// ```toml
/// [dependencies]
/// serde█ = { version = "1.0", features = ["derive"] }
/// ```
///
/// After applying "Convert Inline Table to Table" (named "Convert Dotted Keys to Table" when
/// the key under the cursor is followed by other dotted keys)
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
    toml_version: TomlVersion,
) -> Option<CodeAction> {
    let source = root.syntax().line_index().text();

    let SectionKeyValue {
        outer: key_value,
        path,
        inner,
        key_count,
        section,
    } = section_key_value_at(root, offset)?;
    let inner_keys = inner.keys()?.keys().collect_vec();
    // The action is named after what the key under the cursor holds: the inline table value
    // for the last key, or the following dotted keys otherwise.
    let name = if key_count < inner_keys.len() {
        CodeActionRefactorRewriteName::DottedKeysToTable
    } else {
        CodeActionRefactorRewriteName::InlineTableToTable
    };
    let section_key_values = section.key_values();

    let mut lines = Vec::new();
    let moved_key_values = if !path.is_empty() || key_count == inner_keys.len() {
        // The key-value under the cursor is the only one in its table: the new table holds the
        // rest of it, and the comments of the outer key-value belong to the header.
        let header_keys = path
            .iter()
            .chain(&inner_keys[..key_count])
            .copied()
            .collect_vec();
        lines.extend(
            key_value
                .leading_comments()
                .map(|comment| comment.syntax().text().to_string()),
        );
        let mut header_line = format!("[{}]", header_text(&section, &header_keys));
        if let Some(comment) = key_value.trailing_comment() {
            header_line.push(' ');
            header_line.push_str(comment.syntax().text());
        }
        lines.push(header_line);
        if key_count == inner_keys.len() {
            let tombi_ast_syntax::Value::InlineTable(inline_table) = inner.value()? else {
                return None;
            };
            if inline_table.has_inner_comments() {
                return None;
            }
            for kv in inline_table.key_values() {
                lines.push(key_value_text(source, &kv)?.to_string());
            }
        } else {
            lines.push(format!(
                "{} = {}",
                join_keys(inner_keys[key_count..].iter().copied()),
                value_text(source, &inner)?
            ));
        }
        vec![key_value]
    } else {
        // The table of dotted keys gathers every key-value of the section under the same keys.
        // Each key-value keeps its own comments.
        let key_list = inner_keys;
        let prefix = key_contents(key_list[..key_count].iter().copied(), toml_version);
        let moved_key_values = section_key_values
            .iter()
            .filter(|kv| is_under(kv, &prefix, toml_version))
            .copied()
            .collect_vec();
        // Only key-values gathered in the group of the key under the cursor are merged: moving
        // one across a blank line or a dangling comment would detach it from its context.
        let group_span = section
            .key_value_groups()
            .into_iter()
            .map(|group| group.span())
            .find(|span| span.contains_span(key_value.syntax().span()))?;
        if moved_key_values
            .iter()
            .any(|kv| !group_span.contains_span(kv.syntax().span()))
        {
            return None;
        }
        lines.push(format!(
            "[{}]",
            header_text(&section, &key_list[..key_count])
        ));
        for kv in &moved_key_values {
            lines.extend(
                kv.leading_comments()
                    .map(|comment| comment.syntax().text().to_string()),
            );
            let mut line = format!(
                "{} = {}",
                join_keys(kv.keys()?.keys().skip(key_count)),
                value_text(source, kv)?
            );
            if let Some(comment) = kv.trailing_comment() {
                line.push(' ');
                line.push_str(comment.syntax().text());
            }
            lines.push(line);
        }
        moved_key_values
    };
    let block = lines.join("\n");

    // Rewrite the key-values of the section: the moved ones are cut out, and the new table
    // follows the others, separated by a blank line.
    let region = tombi_text::Span::new(
        line_start(source, key_value_start(section_key_values.first()?)?),
        section.body_end(source)?,
    );
    let mut remaining = String::new();
    let mut piece_start = region.start;
    for kv in &moved_key_values {
        let cut_start = line_start(source, key_value_start(kv)?);
        let cut_end = after_line_break(source, key_value_end(kv)?).min(region.end);
        push_without_blank_lines(
            &mut remaining,
            &source[tombi_text::Span::new(piece_start, cut_start)],
        );
        piece_start = cut_end;
    }
    push_without_blank_lines(
        &mut remaining,
        &source[tombi_text::Span::new(piece_start, region.end)],
    );
    let remaining = remaining.trim_end();

    let mut new_text = if remaining.is_empty() {
        block
    } else {
        format!("{remaining}\n\n{block}")
    };
    if next_line_has_content(source, region.end) {
        new_text.push('\n');
    }
    let edits = vec![(region, new_text)];

    finish_rewrite(
        name,
        root,
        text_document_uri,
        line_index,
        encoding,
        edits,
        toml_version,
    )
}

/// The key-value with the key at `offset`, as seen from the section owning it.
struct SectionKeyValue<'t> {
    /// The key-value owned directly by the section.
    outer: tombi_ast_syntax::KeyValue<'t>,
    /// The keys of the key-values enclosing the key-value with the key at `offset`, from the
    /// outer one. Empty when that key-value is `outer` itself.
    path: Vec<tombi_ast_syntax::Key<'t>>,
    /// The key-value with the key at `offset`.
    inner: tombi_ast_syntax::KeyValue<'t>,
    /// The number of keys of `inner` up to the key at `offset`.
    key_count: usize,
    section: Section<'t>,
}

/// The key-value with the key at `offset`, and the section owning it.
///
/// The key-value may be inside inline tables when each of them holds only that one key-value
/// and no comments: the keys of the enclosing key-values then lead the new table header.
/// A key-value in an inline table with other key-values is not returned: a table header
/// cannot extend an inline table.
fn section_key_value_at<'t>(
    root: &tombi_ast_syntax::Root<'t>,
    offset: tombi_text::Offset,
) -> Option<SectionKeyValue<'t>> {
    // `nodes_at_offset` yields nodes from the innermost. A string key may come before its keys.
    let mut nodes = root
        .nodes_at_offset(offset)
        .skip_while(|node| !matches!(node, tombi_ast_syntax::TomlNode::Keys(_)));
    let tombi_ast_syntax::TomlNode::Keys(keys) = nodes.next()? else {
        return None;
    };
    let tombi_ast_syntax::TomlNode::KeyValue(inner) = nodes.next()? else {
        return None;
    };
    let key_count = keys
        .keys()
        .position(|key| span_touches(key.syntax().span(), offset))?
        + 1;

    let mut outer = inner;
    let mut enclosing = Vec::new();
    let section = loop {
        match nodes.next()? {
            tombi_ast_syntax::TomlNode::InlineTable(inline_table) => {
                if inline_table.has_inner_comments() || inline_table.key_values().count() != 1 {
                    return None;
                }
                let tombi_ast_syntax::TomlNode::KeyValue(key_value) = nodes.next()? else {
                    return None;
                };
                outer = key_value;
                enclosing.push(key_value);
            }
            node => break Section::from_node(node)?,
        }
    };
    let mut path = Vec::new();
    for key_value in enclosing.iter().rev() {
        path.extend(key_value.keys()?.keys());
    }

    Some(SectionKeyValue {
        outer,
        path,
        inner,
        key_count,
        section,
    })
}

/// Whether `offset` is in `span`, including its end, where the cursor is just after the text.
fn span_touches(span: tombi_text::Span, offset: tombi_text::Offset) -> bool {
    span.start <= offset && offset <= span.end
}

/// Convert a table to an inline table.
///
/// The action is offered on a header key: the key under the cursor is the first key of the
/// new key-value, which goes into the table named by the header keys before it (the root for
/// the first key). When that table has no header, the header of the table becomes it.
///
/// Before
///
/// ```toml
/// [dependencies]
///
/// [dependencies.serde█]
/// version = "1.0"
/// features = ["derive"]
/// ```
///
/// After applying "Convert Table to Inline Table" (named "Convert Table to Dotted Keys" when
/// the key under the cursor is not the last header key)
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
    let prefix_len = header_keys
        .iter()
        .position(|key| span_touches(key.syntax().span(), offset))?;
    // The action is named after what the key under the cursor becomes: an inline table for the
    // last key, or dotted keys followed by the other keys otherwise.
    let name = if prefix_len + 1 < header_keys.len() {
        CodeActionRefactorRewriteName::TableToDottedKeys
    } else {
        CodeActionRefactorRewriteName::TableToInlineTable
    };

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

    let header_contents = key_contents(header_keys.iter().copied(), toml_version);
    let parent = find_parent_section(root, &table, &header_contents, prefix_len, toml_version);

    let key_offset = parent
        .as_ref()
        .map_or(prefix_len, |(_, key_offset)| *key_offset);
    let mut key_value_line = join_keys(header_keys[key_offset..].iter().copied());
    if key_value_texts.is_empty() {
        key_value_line.push_str(" = {}");
    } else {
        key_value_line.push_str(&format!(" = {{ {} }}", key_value_texts.iter().join(", ")));
    }
    if let Some(comment) = trailing_comment {
        key_value_line.push(' ');
        key_value_line.push_str(comment.syntax().text());
    }

    let Some((section, _)) = parent else {
        // The parent table has no header: the header of the table becomes it, in place.
        let header_start = table.bracket_start()?.span().start;
        let table_end = table
            .key_values()
            .last()
            .and_then(|key_value| key_value_end(&key_value))
            .or_else(|| Section::Table(table).header_end())?;
        let new_text = format!(
            "[{}]\n{key_value_line}",
            join_keys(header_keys[..prefix_len].iter().copied())
        );
        let edits = vec![(tombi_text::Span::new(header_start, table_end), new_text)];
        return finish_rewrite(
            name,
            root,
            text_document_uri,
            line_index,
            encoding,
            edits,
            toml_version,
        );
    };

    let block = leading_comments
        .iter()
        .map(|comment| format!("{}\n", comment.syntax().text()))
        .chain([key_value_line])
        .join("");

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
    let (insertion_offset, insertion_text) = match section.body_end(source) {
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
        // At the start of the document, the blank lines before the next item must go too.
        let removal = if usize::from(removal.start) == 0 {
            tombi_text::Span::new(removal.start, next_item_start)
        } else {
            removal
        };
        vec![
            (removal, String::new()),
            (tombi_text::Span::empty(insertion_offset), insertion_text),
        ]
    };

    finish_rewrite(
        name,
        root,
        text_document_uri,
        line_index,
        encoding,
        edits,
        toml_version,
    )
}

/// Find the section declaring the first `prefix_len` keys of `header_contents` (the root for
/// none), which receives the table as a key-value.
///
/// When that table has no header but is defined by dotted keys in the nearest declared
/// ancestor section, that section is returned instead. With the section comes the number of
/// header keys it covers: the rest are the keys of the new key-value.
///
/// Returns `None` when the table is neither declared by a header nor by dotted keys.
///
/// Sub-tables of the table (e.g. `[a.b.c]` for `[a.b]`) are not checked here: they would extend
/// the new inline table, which the validation of the rewrite rejects.
fn find_parent_section<'t>(
    root: &tombi_ast_syntax::Root<'t>,
    table: &tombi_ast_syntax::Table<'t>,
    header_contents: &[String],
    prefix_len: usize,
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
                .map(|header| key_contents(header.keys(), toml_version))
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
    let scoped_items = &items[scope];

    let declared_section = |len: usize| {
        if len == 0 {
            return Some(Section::Root(*root));
        }
        let prefix = &header_contents[..len];
        // Only the element header itself can own key-values of an array of tables.
        let (item, _, _) = scoped_items
            .iter()
            .enumerate()
            .find(|(index, (_, header, is_array_of_table))| {
                header.as_slice() == prefix && (!*is_array_of_table || *index == 0)
            })
            .map(|(_, item)| item)?;
        Some(match item {
            tombi_ast_syntax::TableOrArrayOfTable::Table(table) => Section::Table(*table),
            tombi_ast_syntax::TableOrArrayOfTable::ArrayOfTable(array_of_table) => {
                Section::ArrayOfTable(*array_of_table)
            }
        })
    };

    if let Some(section) = declared_section(prefix_len) {
        return Some((section, prefix_len));
    }
    // The parent table may be defined by dotted keys in the nearest declared ancestor.
    // The root is always declared, so this ends there at the latest.
    for len in (0..prefix_len).rev() {
        let Some(section) = declared_section(len) else {
            continue;
        };
        let dotted_keys = &header_contents[len..prefix_len];
        let defined = section
            .key_values()
            .iter()
            .any(|key_value| is_under(key_value, dotted_keys, toml_version));
        return defined.then_some((section, len));
    }
    None
}

/// Whether applying `edits` keeps the document valid, with the same document directives
/// (`#:schema`, `#:tombi`).
///
/// Document directives are read from the comments at the top of the document, so moving
/// items or comments around may enable or disable them.
fn is_valid_rewrite(
    root: &tombi_ast_syntax::Root<'_>,
    edits: &[(tombi_text::Span, String)],
    toml_version: TomlVersion,
) -> bool {
    let source = root.syntax().line_index().text();
    let mut new_source = source.to_string();
    for (span, new_text) in edits
        .iter()
        .sorted_by_key(|(span, _)| std::cmp::Reverse(span.start))
    {
        new_source.replace_range(usize::from(span.start)..usize::from(span.end), new_text);
    }

    let new = tombi_document_snapshot::DocumentSnapshot::parse(new_source, toml_version);
    if !new.ast_errors().is_empty() || !new.document_tree_errors().is_empty() {
        return false;
    }

    document_directive_texts(root) == document_directive_texts(&new.ast())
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

/// The header keys of a table under `section`.
fn header_text(section: &Section<'_>, keys: &[tombi_ast_syntax::Key<'_>]) -> String {
    join_keys(
        section
            .header()
            .into_iter()
            .flat_map(|header| header.keys().collect_vec())
            .chain(keys.iter().copied()),
    )
}

/// The keys as written in the source, joined by dots.
fn join_keys<'t>(keys: impl IntoIterator<Item = tombi_ast_syntax::Key<'t>>) -> String {
    keys.into_iter().map(|key| key.syntax().text()).join(".")
}

/// The contents of the keys, which compare equal however the keys are quoted.
fn key_contents<'t>(
    keys: impl IntoIterator<Item = tombi_ast_syntax::Key<'t>>,
    toml_version: TomlVersion,
) -> Vec<String> {
    keys.into_iter()
        .map(|key| key.content_lossy(toml_version))
        .collect()
}

/// Whether the keys of `key_value` go below `prefix`, as `a.b` does for `a`.
fn is_under(
    key_value: &tombi_ast_syntax::KeyValue<'_>,
    prefix: &[String],
    toml_version: TomlVersion,
) -> bool {
    key_value.keys().is_some_and(|keys| {
        let contents = key_contents(keys.keys(), toml_version);
        contents.len() > prefix.len() && contents.starts_with(prefix)
    })
}

/// Append `piece` to `text`, without leaving blank lines at the start or two in a row.
fn push_without_blank_lines(text: &mut String, mut piece: &str) {
    if text.trim().is_empty() {
        text.clear();
        while let Some(rest) = strip_blank_line(piece) {
            piece = rest;
        }
    } else if ends_with_blank_line(text) {
        piece = strip_blank_line(piece).unwrap_or(piece);
    }
    text.push_str(piece);
}

/// `text` without its first line, when that line is blank.
fn strip_blank_line(text: &str) -> Option<&str> {
    let trimmed = text.trim_start_matches([' ', '\t']);
    trimmed
        .strip_prefix("\r\n")
        .or_else(|| trimmed.strip_prefix('\n'))
}

/// The start of a key-value, including its leading comments.
fn key_value_start(key_value: &tombi_ast_syntax::KeyValue<'_>) -> Option<tombi_text::Offset> {
    // The key-value span also covers the line breaks before its leading comments.
    key_value
        .leading_comments()
        .next()
        .map(|comment| comment.syntax().span().start)
        .or_else(|| key_value.keys().map(|keys| keys.span().start))
}

/// The source text of a key-value without its comments.
fn key_value_text<'s>(
    source: &'s str,
    key_value: &tombi_ast_syntax::KeyValue<'_>,
) -> Option<&'s str> {
    text_until_comment(source, key_value.keys()?.span().start, key_value)
}

/// The source text of the value of a key-value without its trailing comment.
fn value_text<'s>(source: &'s str, key_value: &tombi_ast_syntax::KeyValue<'_>) -> Option<&'s str> {
    text_until_comment(source, key_value.value()?.span().start, key_value)
}

/// The source text from `start` to the end of the value of a key-value, without the trailing
/// comment that the value node also covers.
fn text_until_comment<'s>(
    source: &'s str,
    start: tombi_text::Offset,
    key_value: &tombi_ast_syntax::KeyValue<'_>,
) -> Option<&'s str> {
    let end = match key_value.trailing_comment() {
        Some(comment) => comment.syntax().span().start,
        None => key_value.value()?.span().end,
    };
    Some(source[tombi_text::Span::new(start, end)].trim_end())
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

/// The code action applying `edits`, if they keep the document valid.
fn finish_rewrite(
    name: CodeActionRefactorRewriteName,
    root: &tombi_ast_syntax::Root<'_>,
    text_document_uri: &tombi_uri::Uri,
    line_index: &tombi_text::LineIndex,
    encoding: tombi_text::EncodingKind,
    edits: Vec<(tombi_text::Span, String)>,
    toml_version: TomlVersion,
) -> Option<CodeAction> {
    if !is_valid_rewrite(root, &edits, toml_version) {
        return None;
    }
    Some(build_code_action(
        name,
        root.syntax().line_index().text(),
        text_document_uri,
        line_index,
        encoding,
        edits,
    ))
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
