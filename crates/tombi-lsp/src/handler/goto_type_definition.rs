use itertools::Either;
use tombi_schema_store::SchemaContext;
use tombi_text::IntoLsp;
use tower_lsp_server::gen_lsp_types::TypeDefinitionParams;

use crate::{
    backend::Backend,
    config_manager::ConfigSchemaStore,
    goto_type_definition::{
        SchemaLocation, TypeDefinition, get_tombi_document_comment_directive_type_definition,
        get_type_definition, location_key,
    },
    handler::hover::get_hover_keys_with_span,
    remote_file::resolve_local_file_uri,
};

fn type_definition_locations(
    type_definitions: Vec<TypeDefinition>,
    encoding: tombi_text::EncodingKind,
) -> Vec<SchemaLocation> {
    let mut unique_type_definitions: Vec<TypeDefinition> =
        Vec::with_capacity(type_definitions.len());
    for type_definition in type_definitions {
        if !unique_type_definitions.iter().any(|existing| {
            location_key(&existing.schema_base_uri, span_of(existing))
                == location_key(&type_definition.schema_base_uri, span_of(&type_definition))
        }) {
            unique_type_definitions.push(type_definition);
        }
    }
    unique_type_definitions
        .into_iter()
        .map(|type_definition| SchemaLocation {
            uri: type_definition.schema_base_uri.into(),
            range: type_definition
                .span
                .map(|span| span.range(encoding))
                .unwrap_or_default(),
        })
        .collect()
}

fn span_of(type_definition: &TypeDefinition) -> Option<tombi_text::Span> {
    type_definition.span.as_ref().map(|span| span.span)
}

pub async fn handle_goto_type_definition(
    backend: &Backend,
    params: TypeDefinitionParams,
) -> Result<Option<Vec<SchemaLocation>>, tower_lsp_server::jsonrpc::Error> {
    let text_document_uri: tombi_uri::Uri = params
        .text_document_position_params
        .text_document
        .uri
        .clone()
        .into();

    let ConfigSchemaStore {
        config,
        schema_store,
        ..
    } = backend
        .config_manager
        .config_schema_store_for_uri(&text_document_uri)
        .await;

    let goto_type_definition = config
        .lsp
        .as_ref()
        .and_then(|lsp| lsp.goto_type_definition.as_ref());

    if !goto_type_definition
        .and_then(|goto_type_definition| goto_type_definition.enabled)
        .unwrap_or_default()
        .value()
    {
        log::debug!(
            "skip goto type definition because `lsp.goto_type_definition.enabled` is false."
        );
        return Ok(Default::default());
    }

    log::info!("handle_goto_type_definition");
    log::debug!("{:?}", params);

    let locations =
        get_type_definition_locations(backend, params, &text_document_uri, &schema_store).await?;

    if goto_type_definition
        .is_none_or(|goto_type_definition| goto_type_definition.create_remote_file_enabled())
    {
        return Ok(locations);
    }

    let mut local_locations = Vec::new();
    for location in locations.unwrap_or_default() {
        // A remote schema is cached under the URI it was fetched from, not under its `$id`.
        let uri = match location.uri.scheme() {
            "http" | "https" => schema_store
                .schema_document_uri_for(&location.uri.into())
                .await
                .into(),
            _ => location.uri,
        };
        if let Some(uri) = resolve_local_file_uri(uri).await {
            local_locations.push(SchemaLocation { uri, ..location });
        }
    }

    Ok((!local_locations.is_empty()).then_some(local_locations))
}

async fn get_type_definition_locations(
    backend: &Backend,
    params: TypeDefinitionParams,
    text_document_uri: &tombi_uri::Uri,
    schema_store: &tombi_schema_store::SchemaStore,
) -> Result<Option<Vec<SchemaLocation>>, tower_lsp_server::jsonrpc::Error> {
    let TypeDefinitionParams {
        text_document_position_params:
            tower_lsp_server::gen_lsp_types::TextDocumentPositionParams { position, .. },
        ..
    } = params;

    let Some(document_source) = backend.document_source(text_document_uri) else {
        return Ok(Default::default());
    };

    let root = document_source.ast();
    let toml_version = document_source.toml_version;
    let line_index = document_source.line_index();
    let encoding = document_source.encoding_kind();

    let offset: tombi_text::Offset = position.into_lsp(line_index, encoding);

    let type_definitions =
        get_tombi_document_comment_directive_type_definition(&root, offset).await;
    if !type_definitions.is_empty() {
        return Ok(Some(type_definition_locations(type_definitions, encoding)));
    }

    let source_schema = schema_store
        .resolve_source_schema_from_ast(&root, Some(Either::Left(text_document_uri)))
        .await
        .ok()
        .flatten();

    let Some((keys, span)) =
        get_hover_keys_with_span(&root, document_source.decoded(), offset, toml_version).await
    else {
        return Ok(Default::default());
    };

    if keys.is_empty() && span.is_none() {
        return Ok(Default::default());
    }

    let strict = tombi_validator::comment_directive::get_tombi_document_comment_directive(&root)
        .await
        .and_then(|directive| directive.schema.and_then(|schema| schema.strict));
    let schema_context = SchemaContext::from_source_schema(
        toml_version,
        source_schema.as_ref(),
        schema_store,
        strict,
    );

    let mut type_definitions = get_type_definition(
        document_source.document_tree(),
        crate::CursorPosition::new(offset, line_index),
        &keys,
        &schema_context,
    )
    .await;
    for type_definition in &mut type_definitions {
        if let Some(source_schema_uri) = schema_store
            .source_schema_uri(&type_definition.schema_base_uri)
            .await
        {
            type_definition.schema_base_uri = source_schema_uri;
        }
    }
    if type_definitions.is_empty() {
        Ok(None)
    } else {
        Ok(Some(type_definition_locations(type_definitions, encoding)))
    }
}
