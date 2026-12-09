mod all_of;
mod any_of;
mod comment;
pub(crate) mod constraints;
pub(crate) mod display_value;
mod one_of;
mod value;

use std::{fmt::Debug, ops::Deref};

pub use comment::get_document_comment_directive_hover_content;
use constraints::ValueConstraints;
use itertools::Itertools;

use crate::schema_tooltip::{SchemaTooltip, SchemaTooltipContent, SchemaTooltipContext};
use tombi_document_tree_syntax::{DocumentTree, Key, Value, dig_accessors};
use tombi_schema_store::{
    Accessor, Accessors, AllOfSchema, AnyOfSchema, CurrentSchema, OneOfSchema, SchemaUri,
    SchemaView, ValueType, get_schema_name,
};
use tombi_text::{FromLsp, IntoLsp};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CompositeKind {
    Any,
    One,
    All,
}

pub async fn get_hover_content(
    tree: &DocumentTree<'_>,
    source: &str,
    offset: tombi_text::Offset,
    keys: &[Key<'_>],
    schema_context: &tombi_schema_store::SchemaContext<'_>,
) -> Option<HoverContent> {
    let current_schema = schema_context
        .root_schema
        .and_then(|schema| schema.as_current_schema());
    let mut hover_content = tree
        .deref()
        .get_hover_content(offset, keys, &[], current_schema.as_ref(), schema_context)
        .await?;

    if let HoverContent::Value(content) = &mut hover_content
        && let Some((_, Value::String(string))) = dig_accessors(tree, content.accessors.as_ref())
        && string.value() != &source[string.unquoted_span()]
    {
        content.string_value = Some(string.value().to_owned());
    }

    Some(hover_content)
}

pub(super) trait GetHoverContent {
    fn get_hover_content<'a: 'b, 'b>(
        &'a self,
        offset: tombi_text::Offset,
        keys: &'a [tombi_document_tree_syntax::Key<'_>],
        accessors: &'a [Accessor],
        current_schema: Option<&'a CurrentSchema<'a>>,
        schema_context: &'a tombi_schema_store::SchemaContext,
    ) -> tombi_future::BoxFuture<'b, Option<HoverContent>>;
}

/// A link to the start of `schema_span` in the JSON Schema document of `schema_uri`,
/// whose line index is `line_index`.
pub(crate) fn schema_link_uri(
    schema_uri: &SchemaUri,
    line_index: &tombi_text::OwnedLineIndex,
    schema_span: tombi_text::Span,
) -> SchemaUri {
    // The column of a link is counted in UTF-16, the default position encoding of LSP.
    let position = line_index
        .as_line_index()
        .position(schema_span.start, tombi_text::EncodingKind::Utf16);
    tombi_extension::get_schema_link_uri(schema_uri, position).into()
}

/// A link to the schema view of `current_schema` in its JSON Schema document.
pub(crate) fn schema_view_link_uri(current_schema: &CurrentSchema<'_>) -> SchemaUri {
    schema_link_uri(
        current_schema.schema_document_uri.as_ref(),
        &current_schema.line_index,
        current_schema.schema_view.span(),
    )
}

pub(super) fn current_schema_link_uri(
    current_schema: Option<&CurrentSchema<'_>>,
) -> Option<SchemaUri> {
    current_schema.map(schema_view_link_uri)
}

fn merge_optional_vec<T: PartialEq>(
    base: Option<Vec<T>>,
    adjacent: Option<Vec<T>>,
) -> Option<Vec<T>> {
    let mut values = base.unwrap_or_default();
    for value in adjacent.unwrap_or_default() {
        if !values.contains(&value) {
            values.push(value);
        }
    }

    (!values.is_empty()).then_some(values)
}

fn merge_constraints(
    base: Option<ValueConstraints>,
    adjacent: Option<ValueConstraints>,
) -> Option<ValueConstraints> {
    match (base, adjacent) {
        (Some(mut base), Some(adjacent)) => {
            base.r#enum = merge_optional_vec(base.r#enum, adjacent.r#enum);
            base.default = base.default.or(adjacent.default);
            base.examples = merge_optional_vec(base.examples, adjacent.examples);
            base.minimum = base.minimum.or(adjacent.minimum);
            base.maximum = base.maximum.or(adjacent.maximum);
            base.exclusive_minimum = base.exclusive_minimum.or(adjacent.exclusive_minimum);
            base.exclusive_maximum = base.exclusive_maximum.or(adjacent.exclusive_maximum);
            base.multiple_of = base.multiple_of.or(adjacent.multiple_of);
            base.min_length = base.min_length.or(adjacent.min_length);
            base.max_length = base.max_length.or(adjacent.max_length);
            base.format = base.format.or(adjacent.format);
            base.pattern = base.pattern.or(adjacent.pattern);
            base.min_items = base.min_items.or(adjacent.min_items);
            base.max_items = base.max_items.or(adjacent.max_items);
            base.unique_items = base.unique_items.or(adjacent.unique_items);
            base.values_order = base.values_order.or(adjacent.values_order);
            base.required_keys = merge_optional_vec(base.required_keys, adjacent.required_keys);
            base.min_keys = base.min_keys.or(adjacent.min_keys);
            base.max_keys = base.max_keys.or(adjacent.max_keys);
            base.key_patterns = merge_optional_vec(base.key_patterns, adjacent.key_patterns);
            base.additional_keys = base.additional_keys.or(adjacent.additional_keys);
            base.pattern_keys |= adjacent.pattern_keys;
            base.keys_order = base.keys_order.or(adjacent.keys_order);
            base.array_values_order_by = base
                .array_values_order_by
                .or(adjacent.array_values_order_by);
            Some(base)
        }
        (Some(base), None) => Some(base),
        (None, Some(adjacent)) => Some(adjacent),
        (None, None) => None,
    }
}

/// `prefer_adjacent_annotations` lets the branch selected by an adjacent
/// `oneOf` / `anyOf` describe the value, e.g. the per-value description of
/// `oneOf: [{ "const": "red", "description": "..." }]`.
pub(super) fn merge_hover_value_content(
    mut base: HoverValueContent,
    mut adjacent: HoverValueContent,
    prefer_adjacent_annotations: bool,
) -> HoverValueContent {
    base.schema_tooltip = match (base.schema_tooltip.take(), adjacent.schema_tooltip.take()) {
        (Some(base), Some(adjacent)) => Some(base.combine(adjacent)),
        (Some(tooltip), None) | (None, Some(tooltip)) => Some(tooltip),
        (None, None) => None,
    };
    if prefer_adjacent_annotations && (adjacent.title.is_some() || adjacent.description.is_some()) {
        base.title = adjacent.title;
        base.description = adjacent.description;
    } else {
        base.title = base.title.or(adjacent.title);
        base.description = base.description.or(adjacent.description);
    }
    base.constraints = merge_constraints(base.constraints, adjacent.constraints);
    base.schema_document_uri = base.schema_document_uri.or(adjacent.schema_document_uri);
    base.span = base.span.or(adjacent.span);
    base
}

pub(super) fn first_most_specific_hover_value_content(
    contents: Vec<HoverValueContent>,
    applicator: CompositeKind,
) -> Option<HoverValueContent> {
    let max_depth = contents
        .iter()
        .map(|content| content.accessors.as_ref().len())
        .max()?;
    let contents = contents
        .into_iter()
        .filter(|content| content.accessors.as_ref().len() == max_depth)
        .collect_vec();
    if contents.len() == 1 {
        return contents.into_iter().next();
    }

    let value_types = contents
        .iter()
        .map(|content| content.value_type.clone())
        .collect::<tombi_hashmap::IndexSet<_>>();
    let tooltip_contents = if applicator == CompositeKind::All
        && contents.iter().any(HoverValueContent::has_tooltip_details)
    {
        contents
            .iter()
            .filter(|content| content.has_tooltip_details())
            .collect_vec()
    } else {
        contents.iter().collect_vec()
    };

    if tooltip_contents.len() == 1 {
        let mut selected = tooltip_contents[0].clone();
        if value_types.len() > 1 {
            selected.value_type = ValueType::AllOf(value_types.into_iter().collect());
        }
        return Some(selected);
    }

    let tooltips = tooltip_contents
        .into_iter()
        .map(HoverValueContent::schema_tooltip)
        .collect_vec();
    let mut selected = None;
    let mut schema_document_uri = None;
    let mut span = None;
    for mut content in contents {
        schema_document_uri = schema_document_uri.or_else(|| content.schema_document_uri.take());
        span = span.or(content.span);
        selected.get_or_insert(content);
    }

    let mut selected = selected?;
    selected.title = None;
    selected.description = None;
    selected.constraints = None;
    selected.schema_document_uri = schema_document_uri;
    selected.span = span;
    if value_types.len() > 1 {
        selected.value_type = match applicator {
            CompositeKind::Any => ValueType::AnyOf(value_types.into_iter().collect()),
            CompositeKind::One => ValueType::OneOf(value_types.into_iter().collect()),
            CompositeKind::All => ValueType::AllOf(value_types.into_iter().collect()),
        };
    }
    selected.schema_tooltip = SchemaTooltip::composite(tooltips);
    Some(selected)
}

/// The value type of a property: its schema's type, nullable when the key is optional.
pub(crate) async fn property_value_type(schema_view: &SchemaView, required: bool) -> ValueType {
    let mut value_type = schema_view.value_type().await;
    if !required {
        value_type.set_nullable();
    }
    value_type
}

pub(super) fn inherit_matching_nullable_type(composite: &ValueType, value_type: &mut ValueType) {
    if value_type.is_nullable() {
        return;
    }
    let value_type_simplified = value_type.simplify();
    let composite_simplified = composite.simplify();
    let types = match &composite_simplified {
        ValueType::OneOf(types) | ValueType::AnyOf(types) => types,
        _ => return,
    };
    if types.iter().any(|candidate| {
        !matches!(candidate, ValueType::Null) && candidate.simplify() == value_type_simplified
    }) && types
        .iter()
        .any(|candidate| matches!(candidate, ValueType::Null))
    {
        value_type.set_nullable();
    }
}

fn merge_hover_content(
    base: Option<HoverContent>,
    adjacent: Option<HoverContent>,
    prefer_adjacent_annotations: bool,
) -> Option<HoverContent> {
    match (base, adjacent) {
        (Some(HoverContent::Value(base)), Some(HoverContent::Value(adjacent))) => {
            Some(HoverContent::Value(merge_hover_value_content(
                base,
                adjacent,
                prefer_adjacent_annotations,
            )))
        }
        (
            Some(HoverContent::DirectiveContent(base)),
            Some(HoverContent::DirectiveContent(adjacent)),
        ) => Some(HoverContent::DirectiveContent(merge_hover_value_content(
            base,
            adjacent,
            prefer_adjacent_annotations,
        ))),
        (Some(HoverContent::Value(base)), Some(HoverContent::DirectiveContent(adjacent)))
        | (Some(HoverContent::DirectiveContent(base)), Some(HoverContent::Value(adjacent))) => {
            Some(HoverContent::Value(merge_hover_value_content(
                base,
                adjacent,
                prefer_adjacent_annotations,
            )))
        }
        (Some(base), None) => Some(base),
        (None, Some(adjacent)) => Some(adjacent),
        (Some(base), Some(_)) => Some(base),
        (None, None) => None,
    }
}

pub(super) async fn merge_adjacent_hover_content<
    T: GetHoverContent
        + Sync
        + Send
        + tombi_document_tree_syntax::ValueImpl
        + tombi_validator::Validate
        + std::fmt::Debug,
>(
    value: &T,
    offset: tombi_text::Offset,
    keys: &[tombi_document_tree_syntax::Key<'_>],
    accessors: &[Accessor],
    current_schema: Option<&CurrentSchema<'_>>,
    schema_context: &tombi_schema_store::SchemaContext<'_>,
    base_hover_content: Option<HoverContent>,
    one_of_schema: Option<&OneOfSchema>,
    any_of_schema: Option<&AnyOfSchema>,
    all_of_schema: Option<&AllOfSchema>,
) -> Option<HoverContent> {
    let Some(current_schema) = current_schema else {
        return base_hover_content;
    };

    let mut hover_content = base_hover_content;

    if let Some(one_of_schema) = one_of_schema {
        hover_content = merge_hover_content(
            hover_content,
            one_of::get_one_of_hover_content(
                value,
                offset,
                keys,
                accessors,
                one_of_schema,
                current_schema,
                schema_context,
            )
            .await,
            true,
        );
    }
    if let Some(any_of_schema) = any_of_schema {
        hover_content = merge_hover_content(
            hover_content,
            any_of::get_any_of_hover_content(
                value,
                offset,
                keys,
                accessors,
                any_of_schema,
                current_schema,
                schema_context,
            )
            .await,
            true,
        );
    }
    if let Some(all_of_schema) = all_of_schema {
        hover_content = merge_hover_content(
            hover_content,
            all_of::get_all_of_hover_content(
                value,
                offset,
                keys,
                accessors,
                all_of_schema,
                current_schema,
                schema_context,
            )
            .await,
            false,
        );
    }

    hover_content
}

#[derive(Debug, Clone)]
pub enum HoverContent {
    Value(HoverValueContent),
    Directive(HoverDirectiveContent),
    DirectiveContent(HoverValueContent),
}

impl FromLsp<HoverContent> for tower_lsp_server::gen_lsp_types::Hover {
    fn from_lsp(
        source: HoverContent,
        line_index: &tombi_text::LineIndex,
        encoding: tombi_text::EncodingKind,
    ) -> Self {
        match source {
            HoverContent::Value(content) => content.into_lsp(line_index, encoding),
            HoverContent::Directive(content) => content.into_lsp(line_index, encoding),
            HoverContent::DirectiveContent(content) => content.into_lsp(line_index, encoding),
        }
    }
}

#[derive(Debug, Clone)]
pub struct HoverDirectiveContent {
    pub title: String,
    pub description: String,
    pub span: tombi_text::Span,
}

impl FromLsp<HoverDirectiveContent> for tower_lsp_server::gen_lsp_types::Hover {
    fn from_lsp(
        source: HoverDirectiveContent,
        line_index: &tombi_text::LineIndex,
        encoding: tombi_text::EncodingKind,
    ) -> Self {
        tower_lsp_server::gen_lsp_types::Hover {
            contents: tower_lsp_server::gen_lsp_types::Contents::MarkupContent(
                tower_lsp_server::gen_lsp_types::MarkupContent {
                    kind: tower_lsp_server::gen_lsp_types::MarkupKind::Markdown,
                    value: format!("#### {}\n\n{}", source.title, source.description),
                },
            ),
            range: Some(source.span.into_lsp(line_index, encoding)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct HoverValueContent {
    pub title: Option<String>,
    pub description: Option<String>,
    pub accessors: Accessors,
    pub value_type: ValueType,
    pub string_value: Option<String>,
    pub constraints: Option<ValueConstraints>,
    pub schema_document_uri: Option<SchemaUri>,
    pub span: Option<tombi_text::Span>,
    pub(super) schema_tooltip: Option<SchemaTooltip>,
}

impl HoverValueContent {
    fn has_tooltip_details(&self) -> bool {
        self.title.is_some()
            || self.description.is_some()
            || self
                .constraints
                .as_ref()
                .is_some_and(|constraints| constraints != &ValueConstraints::default())
            || self.schema_document_uri.is_some()
            || self.schema_tooltip.is_some()
    }

    pub(crate) fn schema_tooltip(&self) -> SchemaTooltip {
        let schema = self.schema_document_uri.as_ref().and_then(|schema_uri| {
            get_schema_name(schema_uri).map(|name| format!("Schema: [{name}]({schema_uri})"))
        });
        let common = SchemaTooltipContent {
            title: self.title.clone(),
            description: self.description.clone(),
            value_type: self.value_type.to_string(),
            constraints: self.constraints.as_ref().and_then(|constraints| {
                let constraints = constraints.to_string();
                (!constraints.is_empty()).then_some(constraints)
            }),
            schema,
        };
        match self.schema_tooltip.clone() {
            Some(tooltip)
                if common.title.is_some()
                    || common.description.is_some()
                    || common.constraints.is_some() =>
            {
                tooltip.with_common_content(common)
            }
            Some(tooltip) => tooltip,
            None => SchemaTooltip::Content(common),
        }
    }
}

impl PartialEq for HoverValueContent {
    fn eq(&self, other: &Self) -> bool {
        self.title == other.title
            && self.description == other.description
            && self.accessors == other.accessors
            && self.value_type == other.value_type
            && self.string_value == other.string_value
            && self.constraints == other.constraints
            && self.schema_tooltip == other.schema_tooltip
            && self.span == other.span
    }
}

impl Eq for HoverValueContent {}

impl std::hash::Hash for HoverValueContent {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.title.hash(state);
        self.description.hash(state);
        self.accessors.hash(state);
        self.value_type.hash(state);
        self.string_value.hash(state);
        self.constraints.hash(state);
        self.schema_tooltip.hash(state);
        self.span.hash(state);
    }
}

impl std::fmt::Display for HoverValueContent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let keys = (!self.accessors.is_empty()).then(|| self.accessors.to_string());
        f.write_str(&self.schema_tooltip().render(SchemaTooltipContext::Hover {
            keys: keys.as_deref(),
            string_value: self.string_value.as_deref(),
        }))
    }
}

impl FromLsp<HoverValueContent> for tower_lsp_server::gen_lsp_types::Hover {
    fn from_lsp(
        source: HoverValueContent,
        line_index: &tombi_text::LineIndex,
        encoding: tombi_text::EncodingKind,
    ) -> Self {
        tower_lsp_server::gen_lsp_types::Hover {
            contents: tower_lsp_server::gen_lsp_types::Contents::MarkupContent(
                tower_lsp_server::gen_lsp_types::MarkupContent {
                    kind: tower_lsp_server::gen_lsp_types::MarkupKind::Markdown,
                    value: source.to_string(),
                },
            ),
            range: source.span.map(|span| span.into_lsp(line_index, encoding)),
        }
    }
}

#[cfg(test)]
mod test {
    use std::str::FromStr;

    use rstest::rstest;
    use tombi_schema_store::SchemaUri;

    use super::*;

    #[rstest]
    #[case(concat!("https://", tombi_uri::schemastore_hostname!(), "/tombi.json"))]
    #[case("file://./folder/tombi.json")]
    #[case("file://./tombi.json")]
    #[case("file://tombi.json")]
    fn url_content(#[case] url: &str) {
        let url = SchemaUri::from_str(url).unwrap();
        pretty_assertions::assert_eq!(get_schema_name(&url).unwrap(), "tombi.json");
    }
}
