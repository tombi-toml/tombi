mod boolean;
mod integer;
mod local_date;
mod local_date_time;
mod local_time;
mod offset_date_time;
mod string;

use itertools::Itertools;
use tombi_ast_syntax::AstNode;
use tombi_comment_directive::value::{
    ArrayCommonFormatRules, ArrayCommonLintRules, TombiValueDirectiveContent,
};
use tombi_future::{BoxFuture, Boxable};
use tombi_schema_store::{
    Accessor, AllOfSchema, AnyOfSchema, CurrentSchema, OneOfSchema, SchemaContext, SchemaView,
    TableSchema, XTombiArrayValuesOrder,
};
use tombi_x_keyword::{ArrayValuesOrder, ArrayValuesOrderBy, ArrayValuesOrderGroup};

use boolean::create_boolean_sortable_values;
use integer::create_integer_sortable_values;
use local_date::create_local_date_sortable_values;
use local_date_time::create_local_date_time_sortable_values;
use local_time::create_local_time_sortable_values;
use offset_date_time::create_offset_date_time_sortable_values;
use string::create_string_sortable_values;

use crate::editor::change::SourcePart;
use crate::editor::rule::array_comma_trailing_comment::array_comma_trailing_comment;
use tombi_schema_store::ArrayOrderOverrides;

pub(in crate::editor) async fn array_values_order<'a, 't, 'd>(
    nodes: Vec<(usize, &'a tombi_document_tree_syntax::Value<'d>)>,
    values_with_comma: Vec<(
        tombi_ast_syntax::Value<'t>,
        Option<tombi_ast_syntax::Comma<'t>>,
    )>,
    accessors: &'a [Accessor],
    current_schema: Option<&'a CurrentSchema<'a>>,
    schema_context: &'a SchemaContext<'a>,
    array_schema_values_order: Option<XTombiArrayValuesOrder>,
    comment_directive: Option<
        TombiValueDirectiveContent<ArrayCommonFormatRules, ArrayCommonLintRules>,
    >,
    array_order_overrides: Option<&'a ArrayOrderOverrides>,
) -> Vec<crate::editor::Change> {
    if values_with_comma.is_empty() {
        return Vec::new();
    }

    if comment_directive
        .as_ref()
        .and_then(|content| content.array_values_order_disabled())
        .unwrap_or_default()
    {
        return Vec::new();
    }

    let comment_directive_order: Option<ArrayValuesOrder> = comment_directive
        .as_ref()
        .and_then(|comment_directive| comment_directive.array_values_order().map(Into::into));

    let comment_directive_override =
        array_order_overrides.and_then(|overrides| overrides.find(accessors));
    let schema_override = schema_context.array_order_override(current_schema, accessors);
    if comment_directive_override.is_some_and(|override_item| override_item.disabled)
        || schema_override.is_some_and(|override_item| override_item.disabled)
    {
        return Vec::new();
    }

    let override_order = comment_directive_override
        .and_then(|override_item| override_item.order)
        .or(comment_directive_order)
        .or_else(|| schema_override.and_then(|override_item| override_item.order));
    let schema_override_enabled =
        schema_override.is_some_and(|override_item| !override_item.disabled);
    let values_order = if let Some(order) = override_order {
        Some(XTombiArrayValuesOrder::All(order))
    } else if schema_override_enabled
        || schema_context.schema_array_values_order_enabled(current_schema)
    {
        array_schema_values_order
    } else {
        None
    };

    let Some(values_order) = values_order else {
        return Vec::new();
    };

    let old_order = values_with_comma
        .iter()
        .map(|(value, _)| value.syntax().span())
        .collect_vec();
    let mut changes = vec![];

    let is_last_comma = values_with_comma
        .last()
        .map(|(_, comma)| comma.is_some())
        .unwrap_or_default();

    let old_first = *values_with_comma.first().unwrap().0.syntax();
    let old_last = *values_with_comma.last().unwrap().0.syntax();
    let sorted_values_with_comma = match values_order {
        XTombiArrayValuesOrder::All(values_order) => {
            get_sorted_values_order_all(
                values_with_comma,
                nodes,
                accessors,
                current_schema,
                schema_context,
                values_order,
            )
            .await
        }
        XTombiArrayValuesOrder::Groups(values_order_group) => {
            get_sorted_values_order_groups(
                values_with_comma,
                nodes,
                accessors,
                current_schema,
                schema_context,
                values_order_group,
            )
            .await
        }
    };

    let Some(mut sorted_values_with_comma) = sorted_values_with_comma else {
        return Vec::new();
    };

    if old_order.into_iter().eq(sorted_values_with_comma
        .iter()
        .map(|(value, _)| value.syntax().span()))
    {
        return Vec::new();
    }

    if let Some((_, comma)) = sorted_values_with_comma.last_mut()
        && !is_last_comma
        && let Some(new_last_comma) = comma
        && new_last_comma.trailing_comment().is_none()
        && new_last_comma.leading_comments().next().is_none()
    {
        *comma = None;
    }

    let sorted_len = sorted_values_with_comma.len();
    for (i, (value, comma)) in sorted_values_with_comma.iter().enumerate() {
        changes.extend(array_comma_trailing_comment(
            value,
            comma.as_ref(),
            is_last_comma || i + 1 != sorted_len,
        ));
    }

    let mut new = Vec::with_capacity(sorted_len * 2);
    for (i, (value, comma)) in sorted_values_with_comma.iter().enumerate() {
        new.push(SourcePart::node(value));
        if let Some(comma) = comma
            && (is_last_comma
                || i + 1 != sorted_len
                || comma.leading_comments().next().is_some()
                || comma.trailing_comment().is_some())
        {
            new.push(SourcePart::node(comma));
        }
    }

    changes.insert(
        0,
        crate::editor::Change::replace_span(&old_first, &old_last, new),
    );

    changes
}

async fn get_sorted_values_order_all<'a, 't, 'd>(
    values_with_comma: Vec<(
        tombi_ast_syntax::Value<'t>,
        Option<tombi_ast_syntax::Comma<'t>>,
    )>,
    value_nodes: Vec<(usize, &'a tombi_document_tree_syntax::Value<'d>)>,
    accessors: &'a [Accessor],
    current_schema: Option<&'a CurrentSchema<'a>>,
    schema_context: &'a SchemaContext<'a>,
    order: ArrayValuesOrder,
) -> Option<
    Vec<(
        tombi_ast_syntax::Value<'t>,
        Option<tombi_ast_syntax::Comma<'t>>,
    )>,
> {
    let sortable_values = match SortableValues::try_new(
        values_with_comma,
        value_nodes.as_slice(),
        accessors,
        current_schema,
        schema_context,
    )
    .await
    {
        Ok(sortable_values) => sortable_values,
        Err(reason) => {
            log::debug!("{reason}");
            return None;
        }
    };
    Some(sort_array_values(sortable_values, order))
}

async fn get_sorted_values_order_groups<'a, 't, 'd>(
    mut values_with_comma: Vec<(
        tombi_ast_syntax::Value<'t>,
        Option<tombi_ast_syntax::Comma<'t>>,
    )>,
    mut value_nodes: Vec<(usize, &'a tombi_document_tree_syntax::Value<'d>)>,
    accessors: &'a [Accessor],
    current_schema: Option<&'a CurrentSchema<'a>>,
    schema_context: &'a SchemaContext<'a>,
    values_order_group: ArrayValuesOrderGroup,
) -> Option<
    Vec<(
        tombi_ast_syntax::Value<'t>,
        Option<tombi_ast_syntax::Comma<'t>>,
    )>,
> {
    let current_schema = current_schema?;

    match (values_order_group, current_schema.schema_view.as_ref()) {
        (
            ArrayValuesOrderGroup::OneOf(group_orders),
            SchemaView::OneOf(OneOfSchema { schemas, .. }),
        )
        | (
            ArrayValuesOrderGroup::AnyOf(group_orders),
            SchemaView::AnyOf(AnyOfSchema { schemas, .. }),
        ) => {
            let mut sorted_values_with_comma = Vec::with_capacity(values_with_comma.len());
            let Some(resolved_schemas) = tombi_schema_store::resolve_and_collect_schemas_in_scope(
                schemas,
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
                return Some(values_with_comma);
            };

            let mut value_schemas = Vec::with_capacity(value_nodes.len());
            for (_, value_node) in &value_nodes {
                value_schemas.push(
                    crate::editor::find_matching_schema(
                        *value_node,
                        &[],
                        &resolved_schemas,
                        schema_context,
                    )
                    .await,
                );
            }

            for (group_order, current_schema) in group_orders.iter().zip(resolved_schemas.iter()) {
                let mut group_values_with_comma = Vec::new();
                let mut group_value_nodes = Vec::new();

                let mut i = 0;
                while i < values_with_comma.len() {
                    // check if the value is compatible with the schema
                    if value_schemas[i].is_some_and(|schema| std::ptr::eq(schema, current_schema)) {
                        group_values_with_comma.push(values_with_comma.remove(i));
                        group_value_nodes.push(value_nodes.remove(i));
                        value_schemas.remove(i);
                    } else {
                        i += 1;
                    }
                }

                // Sort group values
                if !group_values_with_comma.is_empty() {
                    match SortableValues::try_new(
                        group_values_with_comma.clone(),
                        group_value_nodes.as_slice(),
                        accessors,
                        Some(current_schema),
                        schema_context,
                    )
                    .await
                    {
                        Ok(sortable_values) => {
                            sorted_values_with_comma
                                .append(&mut sort_array_values(sortable_values, *group_order));
                        }
                        Err(warning) => {
                            log::warn!("{warning}");
                            sorted_values_with_comma.append(&mut group_values_with_comma);
                        }
                    }
                }
            }

            // Append remaining values
            sorted_values_with_comma.append(&mut values_with_comma);
            Some(sorted_values_with_comma)
        }
        _ => None,
    }
}

fn sort_array_values<'t>(
    sortable_values: SortableValues<'t>,
    values_order: ArrayValuesOrder,
) -> Vec<(
    tombi_ast_syntax::Value<'t>,
    Option<tombi_ast_syntax::Comma<'t>>,
)> {
    match values_order {
        ArrayValuesOrder::Ascending => sortable_values.sorted(),
        ArrayValuesOrder::Descending => sortable_values.sorted().into_iter().rev().collect_vec(),
        ArrayValuesOrder::VersionSort => sortable_values.sorted_version(),
    }
}

fn try_array_values_order_by_from_item_schema<'a: 'b, 'b, 'd>(
    table_node: &'a tombi_document_tree_syntax::Table<'d>,
    accessors: &'a [Accessor],
    current_schema: Option<&'a CurrentSchema<'a>>,
    schema_context: &'a SchemaContext<'a>,
) -> BoxFuture<'b, Result<ArrayValuesOrderBy, SortFailReason>> {
    async move {
        if let Some(current_schema) = current_schema {
            match current_schema.schema_view.as_ref() {
                SchemaView::Table(TableSchema {
                    array_values_order_by: Some(array_values_order_by),
                    ..
                }) => {
                    return Ok(array_values_order_by.to_owned());
                }
                SchemaView::AllOf(AllOfSchema { schemas, .. })
                | SchemaView::AnyOf(AnyOfSchema { schemas, .. })
                | SchemaView::OneOf(OneOfSchema { schemas, .. }) => {
                    if let Some(resolved_schemas) =
                        tombi_schema_store::resolve_and_collect_schemas_in_scope(
                            schemas,
                            current_schema.schema_base_uri.clone(),
                            current_schema.definitions.clone(),
                            current_schema.strict,
                            schema_context.store,
                            &schema_context.schema_visits,
                            accessors,
                            Some(&current_schema.dynamic_scope),
                        )
                        .await
                        && let Some(current_schema) = crate::editor::find_matching_schema(
                            table_node,
                            accessors,
                            &resolved_schemas,
                            schema_context,
                        )
                        .await
                    {
                        return try_array_values_order_by_from_item_schema(
                            table_node,
                            accessors,
                            Some(current_schema),
                            schema_context,
                        )
                        .await;
                    }
                }
                _ => {}
            }
        }

        Err(SortFailReason::ArrayValuesOrderByRequired)
    }
    .boxed()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum SortableType {
    Boolean,
    Integer,
    String,
    OffsetDateTime,
    LocalDateTime,
    LocalDate,
    LocalTime,
}

/// Compared field by field, from top to bottom.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct OffsetDateTimeSortKey {
    unix_timestamp_nanos: i128,
    /// Tie-breaker, so that equal timestamps keep a fixed order.
    text: String,
}

enum SortableValues<'t> {
    Boolean(
        Vec<(
            bool,
            tombi_ast_syntax::Value<'t>,
            Option<tombi_ast_syntax::Comma<'t>>,
        )>,
    ),
    Integer(
        Vec<(
            i64,
            tombi_ast_syntax::Value<'t>,
            Option<tombi_ast_syntax::Comma<'t>>,
        )>,
    ),
    String(
        Vec<(
            String,
            tombi_ast_syntax::Value<'t>,
            Option<tombi_ast_syntax::Comma<'t>>,
        )>,
    ),
    OffsetDateTime(
        Vec<(
            OffsetDateTimeSortKey,
            tombi_ast_syntax::Value<'t>,
            Option<tombi_ast_syntax::Comma<'t>>,
        )>,
    ),
    LocalDateTime(
        Vec<(
            String,
            tombi_ast_syntax::Value<'t>,
            Option<tombi_ast_syntax::Comma<'t>>,
        )>,
    ),
    LocalDate(
        Vec<(
            String,
            tombi_ast_syntax::Value<'t>,
            Option<tombi_ast_syntax::Comma<'t>>,
        )>,
    ),
    LocalTime(
        Vec<(
            String,
            tombi_ast_syntax::Value<'t>,
            Option<tombi_ast_syntax::Comma<'t>>,
        )>,
    ),
}

impl SortableType {
    fn try_new<'a: 'b, 'b, 't, 'd>(
        value: &'a tombi_ast_syntax::Value<'t>,
        value_node: &'a tombi_document_tree_syntax::Value<'d>,
        accessors: &'a [Accessor],
        current_schema: Option<&'a CurrentSchema<'a>>,
        schema_context: &'a SchemaContext<'a>,
    ) -> BoxFuture<'b, Result<Self, SortFailReason>> {
        async move {
            match (value, value_node) {
                (
                    tombi_ast_syntax::Value::Boolean(_),
                    tombi_document_tree_syntax::Value::Boolean(_),
                ) => Ok(SortableType::Boolean),
                (
                    tombi_ast_syntax::Value::IntegerBin(_)
                    | tombi_ast_syntax::Value::IntegerOct(_)
                    | tombi_ast_syntax::Value::IntegerDec(_)
                    | tombi_ast_syntax::Value::IntegerHex(_),
                    tombi_document_tree_syntax::Value::Integer(_),
                ) => Ok(SortableType::Integer),
                (
                    tombi_ast_syntax::Value::BasicString(_)
                    | tombi_ast_syntax::Value::LiteralString(_)
                    | tombi_ast_syntax::Value::MultiLineBasicString(_)
                    | tombi_ast_syntax::Value::MultiLineLiteralString(_),
                    tombi_document_tree_syntax::Value::String(_),
                ) => Ok(SortableType::String),
                (
                    tombi_ast_syntax::Value::OffsetDateTime(_),
                    tombi_document_tree_syntax::Value::OffsetDateTime(_),
                ) => Ok(SortableType::OffsetDateTime),
                (
                    tombi_ast_syntax::Value::LocalDateTime(_),
                    tombi_document_tree_syntax::Value::LocalDateTime(_),
                ) => Ok(SortableType::LocalDateTime),
                (
                    tombi_ast_syntax::Value::LocalDate(_),
                    tombi_document_tree_syntax::Value::LocalDate(_),
                ) => Ok(SortableType::LocalDate),
                (
                    tombi_ast_syntax::Value::LocalTime(_),
                    tombi_document_tree_syntax::Value::LocalTime(_),
                ) => Ok(SortableType::LocalTime),
                (
                    tombi_ast_syntax::Value::InlineTable(inline_table),
                    tombi_document_tree_syntax::Value::Table(table_node),
                ) => {
                    let array_values_order_by = try_array_values_order_by_from_item_schema(
                        table_node,
                        accessors,
                        current_schema,
                        schema_context,
                    )
                    .await?;

                    for key_value in inline_table.key_values() {
                        if let Some(keys) = key_value.keys() {
                            let mut keys_iter = keys.keys();
                            let Some(key_text) = keys_iter
                                .next()
                                .map(|key| key.content_lossy(schema_context.toml_version))
                            else {
                                continue;
                            };
                            if key_text != array_values_order_by {
                                continue;
                            }
                            // dotted keys is not supported
                            if keys_iter.next().is_some() {
                                return Err(SortFailReason::DottedKeysInlineTableNotSupported);
                            }
                            if let (Some(value), Some(value_node)) =
                                (&key_value.value(), table_node.get(&key_text))
                            {
                                return SortableType::try_new(
                                    value,
                                    value_node,
                                    accessors,
                                    current_schema,
                                    schema_context,
                                )
                                .await;
                            } else {
                                return Err(SortFailReason::Incomplete);
                            }
                        }
                    }
                    Err(SortFailReason::ArrayValuesOrderByKeyNotFound)
                }
                (
                    tombi_ast_syntax::Value::Float(_),
                    tombi_document_tree_syntax::Value::Float(_),
                )
                | (
                    tombi_ast_syntax::Value::Array(_),
                    tombi_document_tree_syntax::Value::Array(_),
                ) => Err(SortFailReason::UnsupportedTypes),
                _ => Err(SortFailReason::UnsupportedTypes),
            }
        }
        .boxed()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
enum SortFailReason {
    #[error("Cannot sort array values because the values are incomplete.")]
    Incomplete,

    #[error(
        "Cannot sort array values because the values only support the following types: [Boolean, Integer, String, OffsetDateTime, LocalDateTime, LocalDate, LocalTime, InlineTable(need `x-tombi-array-values-order-by`)]"
    )]
    UnsupportedTypes,

    #[error("Cannot sort array values because the values have different types.")]
    DifferentTypes,

    #[error("Cannot sort array tables because the `x-tombi-array-values-order-by` is required.")]
    ArrayValuesOrderByRequired,

    #[error(
        "Cannot sort array tables because the sort-key defined in `x-tombi-array-values-order-by` is not found."
    )]
    ArrayValuesOrderByKeyNotFound,

    #[error("Cannot sort array values because the values have dotted keys inline table.")]
    DottedKeysInlineTableNotSupported,
}

impl<'t> SortableValues<'t> {
    async fn try_new<'a, 'd>(
        values_with_comma: Vec<(
            tombi_ast_syntax::Value<'t>,
            Option<tombi_ast_syntax::Comma<'t>>,
        )>,
        value_nodes: &'a [(usize, &'a tombi_document_tree_syntax::Value<'d>)],
        accessors: &'a [Accessor],
        current_schema: Option<&'a CurrentSchema<'a>>,
        schema_context: &'a SchemaContext<'a>,
    ) -> Result<Self, SortFailReason> {
        let mut values_with_comma_iter = values_with_comma.iter().zip(value_nodes.iter());

        let sortable_type = if let Some(((value, _), &(value_node_index, value_node))) =
            values_with_comma_iter.next()
        {
            SortableType::try_new(
                value,
                value_node,
                &accessors
                    .iter()
                    .cloned()
                    .chain(std::iter::once(Accessor::Index(value_node_index)))
                    .collect_vec(),
                current_schema,
                schema_context,
            )
            .await?
        } else {
            unreachable!("values_with_comma is not empty");
        };

        for ((value, _), &(value_node_index, value_node)) in values_with_comma_iter {
            if SortableType::try_new(
                value,
                value_node,
                &accessors
                    .iter()
                    .cloned()
                    .chain(std::iter::once(Accessor::Index(value_node_index)))
                    .collect_vec(),
                current_schema,
                schema_context,
            )
            .await
                != Ok(sortable_type)
            {
                return Err(SortFailReason::DifferentTypes);
            }
        }

        let sortable_values = match sortable_type {
            SortableType::Boolean => {
                create_boolean_sortable_values(
                    values_with_comma,
                    value_nodes,
                    accessors,
                    current_schema,
                    schema_context,
                )
                .await?
            }
            SortableType::Integer => {
                create_integer_sortable_values(
                    values_with_comma,
                    value_nodes,
                    accessors,
                    current_schema,
                    schema_context,
                )
                .await?
            }
            SortableType::OffsetDateTime => {
                create_offset_date_time_sortable_values(
                    values_with_comma,
                    value_nodes,
                    accessors,
                    current_schema,
                    schema_context,
                )
                .await?
            }
            SortableType::LocalDateTime => {
                create_local_date_time_sortable_values(
                    values_with_comma,
                    value_nodes,
                    accessors,
                    current_schema,
                    schema_context,
                )
                .await?
            }
            SortableType::LocalDate => {
                create_local_date_sortable_values(
                    values_with_comma,
                    value_nodes,
                    accessors,
                    current_schema,
                    schema_context,
                )
                .await?
            }

            SortableType::LocalTime => {
                create_local_time_sortable_values(
                    values_with_comma,
                    value_nodes,
                    accessors,
                    current_schema,
                    schema_context,
                )
                .await?
            }

            SortableType::String => {
                create_string_sortable_values(
                    values_with_comma,
                    value_nodes,
                    accessors,
                    current_schema,
                    schema_context,
                )
                .await?
            }
        };

        Ok(sortable_values)
    }

    fn sorted(
        self,
    ) -> Vec<(
        tombi_ast_syntax::Value<'t>,
        Option<tombi_ast_syntax::Comma<'t>>,
    )> {
        match self {
            Self::Boolean(mut sortable_values) => {
                sortable_values.sort_by_key(|(key, _, _)| *key);

                sortable_values
                    .into_iter()
                    .map(|(_, value, comma)| (value, comma))
                    .collect_vec()
            }
            Self::Integer(mut sortable_values) => {
                sortable_values.sort_by_key(|(key, _, _)| *key);

                sortable_values
                    .into_iter()
                    .map(|(_, value, comma)| (value, comma))
                    .collect_vec()
            }
            Self::String(mut sortable_values) => {
                sortable_values.sort_by_key(|(key, _, _)| key.clone());

                sortable_values
                    .into_iter()
                    .map(|(_, value, comma)| (value, comma))
                    .collect_vec()
            }
            Self::OffsetDateTime(mut sortable_values) => {
                sortable_values.sort_by_key(|(key, _, _)| key.clone());

                sortable_values
                    .into_iter()
                    .map(|(_, value, comma)| (value, comma))
                    .collect_vec()
            }
            Self::LocalDateTime(mut sortable_values) => {
                sortable_values.sort_by_key(|(key, _, _)| key.clone());

                sortable_values
                    .into_iter()
                    .map(|(_, value, comma)| (value, comma))
                    .collect_vec()
            }
            Self::LocalDate(mut sortable_values) => {
                sortable_values.sort_by_key(|(key, _, _)| key.clone());

                sortable_values
                    .into_iter()
                    .map(|(_, value, comma)| (value, comma))
                    .collect_vec()
            }
            Self::LocalTime(mut sortable_values) => {
                sortable_values.sort_by_key(|(key, _, _)| key.clone());

                sortable_values
                    .into_iter()
                    .map(|(_, value, comma)| (value, comma))
                    .collect_vec()
            }
        }
    }

    fn sorted_version(
        self,
    ) -> Vec<(
        tombi_ast_syntax::Value<'t>,
        Option<tombi_ast_syntax::Comma<'t>>,
    )> {
        match self {
            Self::String(mut sortable_values) => {
                sortable_values
                    .sort_by(|(a, _, _), (b, _, _)| tombi_version_sort::version_sort(a, b));
                sortable_values
                    .into_iter()
                    .map(|(_, value, comma)| (value, comma))
                    .collect_vec()
            }
            _ => self.sorted(),
        }
    }
}
