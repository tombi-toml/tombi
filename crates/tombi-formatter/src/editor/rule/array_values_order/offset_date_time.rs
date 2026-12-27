use itertools::Itertools;
use tombi_ast_syntax::DanglingCommentGroupOr;
use tombi_schema_store::{Accessor, CurrentSchema, SchemaContext};

use crate::editor::rule::array_values_order::{
    OffsetDateTimeSortKey, SortFailReason, SortableValues,
    try_array_values_order_by_from_item_schema,
};

fn sort_key(node: &tombi_document_tree_syntax::OffsetDateTime) -> OffsetDateTimeSortKey {
    OffsetDateTimeSortKey {
        unix_timestamp_nanos: node.value().unix_timestamp_nanos(),
        text: node.to_string(),
    }
}

pub(super) async fn create_offset_date_time_sortable_values<'a, 't, 'd>(
    values_with_comma: Vec<(
        tombi_ast_syntax::Value<'t>,
        Option<tombi_ast_syntax::Comma<'t>>,
    )>,
    value_nodes: &'a [(usize, &'a tombi_document_tree_syntax::Value<'d>)],
    accessors: &'a [Accessor],
    current_schema: Option<&'a CurrentSchema<'a>>,
    schema_context: &'a SchemaContext<'a>,
) -> Result<SortableValues<'t>, SortFailReason> {
    let mut sortable_values = Vec::with_capacity(values_with_comma.len());
    for ((value, comma), (value_node_index, value_node)) in
        values_with_comma.into_iter().zip(value_nodes.iter())
    {
        match (value, value_node) {
            (
                tombi_ast_syntax::Value::OffsetDateTime(_),
                tombi_document_tree_syntax::Value::OffsetDateTime(offset_date_time_node),
            ) => sortable_values.push((sort_key(offset_date_time_node), value, comma)),
            (
                tombi_ast_syntax::Value::InlineTable(inline_table),
                tombi_document_tree_syntax::Value::Table(table_node),
            ) => {
                let array_values_order_by = try_array_values_order_by_from_item_schema(
                    table_node,
                    &accessors
                        .iter()
                        .cloned()
                        .chain(std::iter::once(Accessor::Index(*value_node_index)))
                        .collect_vec(),
                    current_schema,
                    schema_context,
                )
                .await?;

                let mut found = false;
                'outer: for group in inline_table.key_value_with_comma_groups() {
                    let DanglingCommentGroupOr::ItemGroup(group) = group else {
                        continue;
                    };

                    for key_value in group.key_values() {
                        let Some(keys) = key_value.keys() else {
                            continue;
                        };

                        let mut keys_iter = keys.keys();
                        if let (Some(key), None) = (keys_iter.next(), keys_iter.next()) {
                            let key_text = key.content_lossy(schema_context.toml_version);
                            if key_text == array_values_order_by
                                && let Some(tombi_document_tree_syntax::Value::OffsetDateTime(
                                    offset_date_time_node,
                                )) = table_node.get(&key_text)
                            {
                                sortable_values.push((
                                    sort_key(offset_date_time_node),
                                    value,
                                    comma,
                                ));

                                found = true;
                                break 'outer;
                            }
                        } else {
                            return Err(SortFailReason::DottedKeysInlineTableNotSupported);
                        }
                    }
                }

                if !found {
                    return Err(SortFailReason::ArrayValuesOrderByKeyNotFound);
                }
            }
            _ => return Err(SortFailReason::DifferentTypes),
        }
    }
    Ok(SortableValues::OffsetDateTime(sortable_values))
}
