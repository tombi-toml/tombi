use tombi_test_lib::{cargo_feature_navigation_fixture_path, project_root_path};

mod goto_declaration_tests {
    use super::*;

    mod nagi_workspace {
        use super::*;

        fn fixture_path() -> std::path::PathBuf {
            project_root_path().join("crates/tombi-lsp/tests/fixtures/nagi-workspace")
        }

        test_goto_declaration!(
            #[tokio::test]
            async fn workspace_member_opens_member_config(
                r#"
                [workspace]
                members = ["members/a█pp"]
                "#,
                SourcePath(fixture_path().join("nagi.toml")),
            ) -> Ok([
                fixture_path().join("members/app/nagi.toml"),
            ]);
        );

        test_goto_declaration!(
            #[tokio::test]
            async fn inherited_source_opens_workspace_source_declaration(
                r#"
                [sources.analytics]
                workspace█ = true
                "#,
                SourcePath(fixture_path().join("members/worker/.nagi.toml")),
            ) -> Ok([
                fixture_path().join("nagi.toml"),
            ]);
        );
    }

    mod nagi_workspace_propagation {
        use super::*;

        fn fixture_path() -> std::path::PathBuf {
            project_root_path().join("crates/tombi-lsp/tests/fixtures/nagi-workspace-propagation")
        }

        test_goto_declaration!(
            #[tokio::test]
            async fn inherited_source_opens_nearest_propagating_workspace(
                r#"
                [sources.warehouse]
                workspace█ = true
                migration.include = ["db/migrations/*.sql"]
                "#,
                SourcePath(fixture_path().join("finance/billing/nagi.toml")),
            ) -> Ok([
                fixture_path().join("finance/nagi.toml"),
            ]);
        );

        test_goto_declaration!(
            #[tokio::test]
            async fn inherited_source_with_unresolved_propagation_opens_nearest_workspace(
                r#"
                [sources.ledger]
                workspace█ = true
                "#,
                SourcePath(fixture_path().join("finance/billing/nagi.toml")),
            ) -> Ok([
                fixture_path().join("finance/nagi.toml"),
            ]);
        );

        test_goto_declaration!(
            #[tokio::test]
            async fn propagated_workspace_source_opens_parent_workspace(
                r#"
                [workspace]
                members = ["billing", "payroll"]

                [workspace.sources.warehouse]
                workspace█ = true
                "#,
                SourcePath(fixture_path().join("finance/nagi.toml")),
            ) -> Ok([
                fixture_path().join("nagi.toml"),
            ]);
        );
    }

    mod cargo_schema {
        use super::*;

        test_goto_declaration!(
            #[tokio::test]
            async fn dependencies_serde_workspace(
                r#"
                [dependencies]
                serde = { workspace█ = true }
                "#,
                SourcePath(project_root_path().join("crates/test-crate/Cargo.toml")),
            ) -> Ok([project_root_path().join("Cargo.toml")]);
        );

        test_goto_declaration!(
            #[tokio::test]
            async fn dependencies_serde(
                r#"
                [dependencies]
                serde█ = { workspace = true }
                "#,
                SourcePath(project_root_path().join("crates/test-crate/Cargo.toml")),
            ) -> Ok([project_root_path().join("Cargo.toml")]);
        );

        test_goto_declaration!(
            #[tokio::test]
            async fn feature_key_collects_same_file_and_workspace_usages(
                r#"
                [package]
                name = "provider"
                version = "0.1.0"
                edition = "2024"

                [features]
                jsonschema█ = []
                "#,
                SourcePath(
                    cargo_feature_navigation_fixture_path().join("workspace/provider/Cargo.toml")
                ),
            ) -> Ok([]);
        );

        test_goto_declaration!(
            #[tokio::test]
            async fn feature_key_collects_workspace_usages_when_source_is_unsaved(
                r#"
                [package]
                name = "provider"
                version = "0.1.0"
                edition = "2024"

                # unsaved local edit shifts the feature range
                [features]
                jsonschema█ = []
                "#,
                SourcePath(
                    cargo_feature_navigation_fixture_path().join("workspace/provider/Cargo.toml")
                ),
            ) -> Ok([]);
        );

        test_goto_declaration!(
            #[tokio::test]
            async fn optional_dependency_collects_explicit_dep_usages_only_when_dep_syntax_present(
                r#"
                [package]
                name = "explicit-feature"
                version = "0.1.0"
                edition = "2024"

                [dependencies]
                schemars = { version = "1.0", optional█ = true }

                [features]
                local = []
                bundle = ["local", "schemars", "dep:schemars"]
                "#,
                SourcePath(cargo_feature_navigation_fixture_path().join("explicit/Cargo.toml")),
            ) -> Ok([]);
        );

        test_goto_declaration!(
            #[tokio::test]
            async fn optional_dependency_collects_dep_syntax_usages_for_workspace_dependency(
                r#"
                [package]
                name = "nagi-config"
                version = "0.1.0"
                edition = "2024"

                [dependencies]
                nagi_uri = { workspace = true, optional█ = true }

                [features]
                default = ["postgres", "serde"]
                postgres = []
                serde = ["dep:nagi_uri"]
                "#,
                SourcePath(cargo_feature_navigation_fixture_path().join("explicit/Cargo.toml")),
            ) -> Ok([]);
        );

        test_goto_declaration!(
            #[tokio::test]
            async fn optional_dependency_collects_implicit_usages_when_dep_syntax_absent(
                r#"
                [package]
                name = "implicit-feature"
                version = "0.1.0"
                edition = "2024"

                [dependencies]
                schemars = { version = "1.0", optional█ = true }

                [features]
                bundle = ["schemars"]
                "#,
                SourcePath(cargo_feature_navigation_fixture_path().join("implicit/Cargo.toml")),
            ) -> Ok([]);
        );
    }

    mod pyproject_schema {
        use super::*;

        fn pyproject_workspace_fixtures_path() -> std::path::PathBuf {
            project_root_path().join("crates/tombi-lsp/tests/fixtures/pyproject_workspace")
        }

        test_goto_declaration!(
            #[tokio::test]
            async fn dependency_groups_group_name_lists_include_group_usages(
                r#"
                [dependency-groups]
                dev = [{ include-group = "ci" }]
                qa = [{ include-group = "ci" }]
                ci█ = ["ruff"]
                "#,
                SourcePath(project_root_path().join("pyproject.toml")),
            ) -> Ok([]);
        );

        test_goto_declaration!(
            #[tokio::test]
            async fn tool_pyproject_sources_tombi_lib_workspace(
                r#"
                [tool.uv.sources]
                tombi-lib = { workspace█ = true }
                "#,
                SourcePath(project_root_path().join("python/tombi-lib/pyproject.toml")),
            ) -> Ok([project_root_path().join("pyproject.toml")]);
        );

        test_goto_declaration!(
            #[tokio::test]
            async fn project_dependencies_workspace_jump(
                r#"
                [project]
                name = "app1"
                version = "0.1.0"
                dependencies = [
                    "pydantic█"
                ]
                "#,
                SourcePath(pyproject_workspace_fixtures_path().join("members/app1/pyproject.toml")),
            ) -> Ok([pyproject_workspace_fixtures_path().join("pyproject.toml")]);
        );

        test_goto_declaration!(
            #[tokio::test]
            async fn dependency_groups_member_candidates(
                r#"
                [project]
                name = "workspace"
                version = "0.1.0"
                dependencies = ["anyio>=4.0"]

                [tool.uv.workspace]
                members = [
                    "members/app1",
                    "members/app2",
                    "members/app3",
                ]

                [dependency-groups]
                extras = ["pydantic█"]
                "#,
                SourcePath(pyproject_workspace_fixtures_path().join("pyproject.toml")),
            ) -> Ok([]);
        );

        test_goto_declaration!(
            #[tokio::test]
            async fn tool_pyproject_workspace_members_jump_to_member_project(
                r#"
                [tool.uv.workspace]
                members = ["members/app1█"]
                "#,
                SourcePath(pyproject_workspace_fixtures_path().join("pyproject.toml")),
            ) -> Ok([
                pyproject_workspace_fixtures_path().join("members/app1/pyproject.toml"),
            ]);
        );

        test_goto_declaration!(
            #[tokio::test]
            async fn tool_pyproject_workspace_members_glob_multiple_candidates(
                r#"
                [tool.uv.workspace]
                members = ["members/app█*"]
                "#,
                SourcePath(pyproject_workspace_fixtures_path().join("pyproject.toml")),
            ) -> Ok([
                pyproject_workspace_fixtures_path().join("members/app1/pyproject.toml"),
                pyproject_workspace_fixtures_path().join("members/app2/pyproject.toml"),
                pyproject_workspace_fixtures_path().join("members/app3/pyproject.toml"),
            ]);
        );
    }

    #[macro_export]
    macro_rules! test_goto_declaration {
        (#[tokio::test] async fn $name:ident(
            $source:expr $(, $arg:expr )* $(,)?
        ) -> Ok([$($expected_file_path:expr),*$(,)?]);) => {
            #[tokio::test]
            async fn $name() -> Result<(), Box<dyn std::error::Error>> {
                use itertools::Itertools;
                use tombi_lsp::handler::{handle_did_open, handle_goto_declaration};
                use tombi_lsp::Backend;
                use tower_lsp_server::{
                    gen_lsp_types::{
                        DidOpenTextDocumentParams, DeclarationParams,
                        PartialResultParams, TextDocumentIdentifier, TextDocumentItem,
                        TextDocumentPositionParams, Uri, WorkDoneProgressParams,
                    },
                    LspService,
                };
                use tombi_text::IntoLsp;

                tombi_test_lib::init_log();

                #[allow(unused)]
                #[derive(Default)]
                struct TestArgs {
                    source_file_path: Option<std::path::PathBuf>,
                    schema_file_path: Option<std::path::PathBuf>,
                    subschemas: Vec<SubSchemaPath>,
                    backend_options: tombi_lsp::backend::Options,
                }

                #[allow(unused)]
                trait ApplyTestArg {
                    fn apply(self, args: &mut TestArgs);
                }

                #[allow(unused)]
                struct SourcePath(std::path::PathBuf);

                impl ApplyTestArg for SourcePath {
                    fn apply(self, args: &mut TestArgs) {
                        args.source_file_path = Some(self.0);
                    }
                }

                #[allow(unused)]
                struct SchemaPath(std::path::PathBuf);

                impl ApplyTestArg for SchemaPath {
                    fn apply(self, args: &mut TestArgs) {
                        args.schema_file_path = Some(self.0);
                    }
                }

                #[allow(unused)]
                struct SubSchemaPath {
                    pub root: String,
                    pub path: std::path::PathBuf,
                }

                impl ApplyTestArg for SubSchemaPath {
                    fn apply(self, args: &mut TestArgs) {
                        args.subschemas.push(self);
                    }
                }

                impl ApplyTestArg for tombi_lsp::backend::Options {
                    fn apply(self, args: &mut TestArgs) {
                        args.backend_options = self;
                    }
                }

                #[allow(unused_mut)]
                let mut args = TestArgs::default();
                $(ApplyTestArg::apply($arg, &mut args);)*

                let (service, _) = LspService::new(|client| {
                    Backend::new(client, &args.backend_options)
                });

                let backend = service.inner();
                let mut schema_items = Vec::new();

                if let Some(schema_file_path) = args.schema_file_path.as_ref() {
                    let schema_uri = tombi_schema_store::SchemaUri::from_file_path(schema_file_path)
                        .expect(
                            format!(
                                "failed to convert schema path to URL: {}",
                                schema_file_path.display()
                            )
                            .as_str(),
                        );

                    schema_items.push(tombi_config::SchemaItem::Root(tombi_config::RootSchema {
                        toml_version: None,
                        path: schema_uri.to_string(),
                        include: vec!["*.toml".into()],
                        exclude: None,
                        strict: None,
                        lint: None,
                        format: None,
                        overrides: None,
                    }));
                }

                for subschema in &args.subschemas {
                    let subschema_uri = tombi_schema_store::SchemaUri::from_file_path(&subschema.path)
                        .expect(
                            format!(
                                "failed to convert subschema path to URL: {}",
                                subschema.path.display()
                            )
                            .as_str(),
                        );

                    schema_items.push(tombi_config::SchemaItem::Sub(tombi_config::SubSchema {
                        path: subschema_uri.to_string(),
                        include: vec!["*.toml".into()],
                        exclude: None,
                        strict: None,
                        root: subschema.root.clone(),
                        lint: None,
                        format: None,
                        overrides: None,
                    }));
                }

                let source_path = args
                    .source_file_path
                    .as_ref()
                    .ok_or("SourcePath must be provided for goto_declaration tests")?;

                if !schema_items.is_empty() {
                    let config_schema_store = backend
                        .config_manager
                        .config_schema_store_for_file(source_path)
                        .await;

                    let mut test_config = config_schema_store.config;
                    let mut existing_schemas = test_config.schemas.take().unwrap_or_default();
                    existing_schemas.extend(schema_items);
                    test_config.schemas = Some(existing_schemas);

                    if let Some(config_path) = config_schema_store.config_path {
                        backend
                            .config_manager
                            .update_config_with_path(test_config, &config_path)
                            .await
                            .map_err(|e| {
                                format!(
                                    "failed to update config {}: {}",
                                    config_path.display(),
                                    e
                                )
                            })?;
                    } else {
                        backend.config_manager.update_editor_config(test_config).await;
                    }
                }

                let toml_file_url = Uri::from_file_path(source_path)
                    .expect("failed to convert source file path to URL");

                let mut toml_text = textwrap::dedent($source).trim().to_string();
                let Some(index) = toml_text.as_str().find("█") else {
                    return Err("failed to find position marker (█) in the test data".into());
                };
                toml_text.remove(index);
                let line_index =
                tombi_text::LineIndex::new(toml_text.as_str());

                handle_did_open(
                    backend,
                    DidOpenTextDocumentParams {
                        text_document: TextDocumentItem {
                            uri: toml_file_url.clone(),
                            language_id: "toml".to_string().into(),
                            version: 0,
                            text: toml_text.clone(),
                        },
                    },
                )
                .await;

                let params = DeclarationParams {
                    text_document_position_params: TextDocumentPositionParams {
                        text_document: TextDocumentIdentifier { uri: toml_file_url },
                        position: tombi_text::Offset::of(&toml_text[..index]).into_lsp(&line_index, tombi_text::EncodingKind::Utf16),
                    },
                    work_done_progress_params: WorkDoneProgressParams::default(),
                    partial_result_params: PartialResultParams::default(),
                };

                let Ok(result) = handle_goto_declaration(&backend, params).await else {
                    return Err("failed to handle goto_declaration".into());
                };

                log::debug!("goto_declaration result: {:#?}", result);

                let expected_paths: Vec<std::path::PathBuf> = vec![$($expected_file_path.to_owned()),*];

                match result {
                    Some(definition_links) => {
                        pretty_assertions::assert_eq!(
                            definition_links.into_iter().map(|link| link.uri.to_file_path().unwrap()).collect_vec(),
                            expected_paths,
                        );
                    },
                    None => {
                        if !expected_paths.is_empty() {
                            panic!("No definition link was returned, but expected paths: {:?}", expected_paths);
                        }
                    }
                }

                Ok(())
            }
        };
    }
}
