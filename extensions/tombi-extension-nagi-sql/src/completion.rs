use std::path::Path;

use tombi_document_tree_syntax::{Value, dig_accessors};
use tombi_extension::{CompletionContent, CompletionHint, completion_file_path_from_base_dir};
use tombi_schema_store::{Accessor, matches_accessors};

use crate::workspace::{config_root, is_nagi_config};

pub async fn completion(
    text_document_uri: &tombi_uri::Uri,
    document_tree: &tombi_document_tree_syntax::DocumentTree<'_>,
    offset: tombi_text::Offset,
    accessors: &[Accessor],
    _completion_hint: Option<CompletionHint>,
    in_comment: bool,
    features: Option<&tombi_config::NagiSqlExtensionFeatures>,
) -> Result<Option<Vec<CompletionContent>>, tower_lsp_server::jsonrpc::Error> {
    if in_comment || !is_nagi_config(text_document_uri) {
        return Ok(None);
    }

    if !features
        .and_then(|features| features.lsp())
        .and_then(|lsp| lsp.completion())
        .map(|feature| feature.enabled())
        .unwrap_or_default()
        .value()
    {
        return Ok(None);
    }

    let Some(base_dir) = text_document_uri
        .to_file_path()
        .ok()
        .and_then(|config_path| config_root(&config_path).map(Path::to_path_buf))
    else {
        return Ok(None);
    };

    // `allowed_extensions`: `None` completes directories only, `Some(&[])` any file.
    let completions = if is_directory_path(accessors) {
        completion_file_path_from_base_dir(&base_dir, document_tree, offset, accessors, None)
    } else if is_dbt_target_path(accessors) {
        // `dbt.target-path` is relative to `dbt.project-root`, not to the base directory.
        dbt_project_root(document_tree, accessors).and_then(|project_root| {
            completion_file_path_from_base_dir(
                &base_dir.join(project_root),
                document_tree,
                offset,
                accessors,
                None,
            )
        })
    } else if is_path(accessors) {
        completion_file_path_from_base_dir(&base_dir, document_tree, offset, accessors, Some(&[]))
    } else {
        None
    };

    Ok(completions)
}

fn is_directory_path(accessors: &[Accessor]) -> bool {
    matches_accessors!(accessors, ["workspace", "members", _])
        || matches_accessors!(accessors, ["workspace", "exclude", _])
        || matches_accessors!(accessors, ["sources", _, "dbt", "project-root"])
        || matches_accessors!(
            accessors,
            ["workspace", "sources", _, "dbt", "project-root"]
        )
}

fn is_dbt_target_path(accessors: &[Accessor]) -> bool {
    matches_accessors!(accessors, ["sources", _, "dbt", "target-path"])
        || matches_accessors!(accessors, ["workspace", "sources", _, "dbt", "target-path"])
}

/// The `dbt.project-root` next to the `dbt.target-path` at `accessors`.
fn dbt_project_root<'a>(
    document_tree: &'a tombi_document_tree_syntax::DocumentTree<'_>,
    accessors: &[Accessor],
) -> Option<&'a str> {
    let (_, accessors) = accessors.split_last()?;
    let mut project_root_accessors = accessors.to_vec();
    project_root_accessors.push(Accessor::Key("project-root".to_string()));

    match dig_accessors(document_tree, &project_root_accessors)? {
        (_, Value::String(project_root)) => Some(project_root.value()),
        _ => None,
    }
}

fn is_path(accessors: &[Accessor]) -> bool {
    matches_accessors!(accessors, ["sources", _, "lineage", "output-files", _])
        || matches_accessors!(
            accessors,
            ["workspace", "sources", _, "lineage", "output-files", _]
        )
        || matches_accessors!(accessors, ["sources", _, "include", _])
        || matches_accessors!(accessors, ["sources", _, "exclude", _])
        || matches_accessors!(accessors, ["sources", _, "migration", "include", _])
        || matches_accessors!(accessors, ["sources", _, "migration", "exclude", _])
        || matches_accessors!(accessors, ["sources", _, "overrides", _, "include", _])
        || matches_accessors!(accessors, ["sources", _, "overrides", _, "exclude", _])
        || matches_accessors!(accessors, ["workspace", "sources", _, "include", _])
        || matches_accessors!(accessors, ["workspace", "sources", _, "exclude", _])
        || matches_accessors!(
            accessors,
            ["workspace", "sources", _, "migration", "include", _]
        )
        || matches_accessors!(
            accessors,
            ["workspace", "sources", _, "migration", "exclude", _]
        )
        || matches_accessors!(
            accessors,
            ["workspace", "sources", _, "overrides", _, "include", _]
        )
        || matches_accessors!(
            accessors,
            ["workspace", "sources", _, "overrides", _, "exclude", _]
        )
}
