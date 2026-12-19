use tombi_config::TomlVersion;

use crate::workspace::{
    SourceResolution, is_nagi_config, is_propagated_workspace_source, workspace_navigation,
    workspace_source_definition_location,
};

pub async fn goto_definition(
    text_document_uri: &tombi_uri::Uri,
    document_tree: &tombi_document_tree_syntax::DocumentTree<'_>,
    accessors: &[tombi_schema_store::Accessor],
    toml_version: TomlVersion,
    converter: tombi_extension::SpanConverter<'_, '_>,
    features: Option<&tombi_config::NagiSqlExtensionFeatures>,
) -> Result<Option<Vec<tombi_extension::Location>>, tower_lsp_server::jsonrpc::Error> {
    if !is_nagi_config(text_document_uri)
        || !features
            .and_then(|features| features.lsp())
            .and_then(|lsp| lsp.goto_definition())
            .map(|feature| feature.enabled())
            .unwrap_or_default()
            .value()
    {
        return Ok(None);
    }

    let mut locations = workspace_navigation(
        text_document_uri,
        document_tree,
        accessors,
        toml_version,
        converter,
        SourceResolution::Definition,
    );
    // A source passed down from a parent workspace is defined there, not here: when the
    // propagation cannot be resolved, it stays unresolved instead of pointing at itself.
    if locations.is_empty() && !is_propagated_workspace_source(document_tree, accessors) {
        locations.extend(get_current_declaration(
            text_document_uri,
            document_tree,
            accessors,
            converter,
        ));
    }
    Ok((!locations.is_empty()).then_some(locations))
}

pub fn get_current_declaration(
    text_document_uri: &tombi_uri::Uri,
    document_tree: &tombi_document_tree_syntax::DocumentTree<'_>,
    accessors: &[tombi_schema_store::Accessor],
    converter: tombi_extension::SpanConverter<'_, '_>,
) -> Option<tombi_extension::Location> {
    is_nagi_config(text_document_uri)
        .then(|| {
            workspace_source_definition_location(
                text_document_uri,
                document_tree,
                accessors,
                converter,
            )
        })
        .flatten()
}
