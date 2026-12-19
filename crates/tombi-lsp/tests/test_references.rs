use tombi_test_lib::{cargo_feature_navigation_fixture_path, project_root_path};

#[derive(Default)]
struct TestArgs {
    source_file_path: Option<std::path::PathBuf>,
    config_file_path: Option<std::path::PathBuf>,
    include_declaration: bool,
    backend_options: tombi_lsp::backend::Options,
}

trait ApplyTestArg {
    fn apply(self, args: &mut TestArgs);
}

struct SourcePath(std::path::PathBuf);

impl ApplyTestArg for SourcePath {
    fn apply(self, args: &mut TestArgs) {
        args.source_file_path = Some(self.0);
    }
}

#[allow(unused)]
struct ConfigPath(std::path::PathBuf);

impl ApplyTestArg for ConfigPath {
    fn apply(self, args: &mut TestArgs) {
        args.config_file_path = Some(self.0);
    }
}

#[allow(unused)]
struct IncludeDeclaration(bool);

impl ApplyTestArg for IncludeDeclaration {
    fn apply(self, args: &mut TestArgs) {
        args.include_declaration = self.0;
    }
}

impl ApplyTestArg for tombi_lsp::backend::Options {
    fn apply(self, args: &mut TestArgs) {
        args.backend_options = self;
    }
}

enum ExpectedReferences {
    Paths(Vec<std::path::PathBuf>),
    Locations(Vec<(std::path::PathBuf, tombi_text::Range)>),
}

async fn run_references_test(
    source: &str,
    args: TestArgs,
    expected: ExpectedReferences,
) -> Result<(), Box<dyn std::error::Error>> {
    use itertools::Itertools;
    use tombi_lsp::Backend;
    use tombi_lsp::handler::{handle_did_open, handle_references};
    use tombi_text::IntoLsp;
    use tower_lsp_server::{
        LspService,
        gen_lsp_types::{
            DidOpenTextDocumentParams, PartialResultParams, ReferenceContext, ReferenceParams,
            TextDocumentIdentifier, TextDocumentItem, TextDocumentPositionParams, Uri,
            WorkDoneProgressParams,
        },
    };

    tombi_test_lib::init_log();

    let (service, _) = LspService::new(|client| Backend::new(client, &args.backend_options));
    let backend = service.inner();
    let source_path = args
        .source_file_path
        .as_ref()
        .ok_or("SourcePath must be provided for references tests")?;

    if let Some(config_file_path) = args.config_file_path.as_ref() {
        let config_content = std::fs::read_to_string(config_file_path).map_err(|e| {
            format!(
                "failed to read config file {}: {}",
                config_file_path.display(),
                e
            )
        })?;
        let config: tombi_config::Config = serde_tombi::from_str_async(&config_content)
            .await
            .map_err(|e| {
                format!(
                    "failed to parse config file {}: {}",
                    config_file_path.display(),
                    e
                )
            })?;

        let config_schema_store = backend
            .config_manager
            .config_schema_store_for_file(source_path)
            .await;

        if let Some(config_path) = config_schema_store.config_path {
            backend
                .config_manager
                .update_config_with_path(config, &config_path)
                .await
                .map_err(|e| format!("failed to update config {}: {}", config_path.display(), e))?;
        } else {
            backend.config_manager.update_editor_config(config).await;
        }
    }

    let toml_file_url =
        Uri::from_file_path(source_path).expect("failed to convert source file path to URL");

    let mut toml_text = textwrap::dedent(source).trim().to_string();
    let Some(index) = toml_text.as_str().find("█") else {
        return Err("failed to find position marker (█) in the test data".into());
    };
    toml_text.remove(index);
    let line_index = tombi_text::LineIndex::new(toml_text.as_str());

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

    let params = ReferenceParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: toml_file_url },
            position: tombi_text::Offset::of(&toml_text[..index])
                .into_lsp(&line_index, tombi_text::EncodingKind::Utf16),
        },
        context: ReferenceContext {
            include_declaration: args.include_declaration,
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
        partial_result_params: PartialResultParams::default(),
    };

    let Ok(result) = handle_references(backend, params).await else {
        return Err("failed to handle references".into());
    };

    match expected {
        ExpectedReferences::Paths(expected_paths) => match result {
            Some(definition_links) => {
                pretty_assertions::assert_eq!(
                    definition_links
                        .into_iter()
                        .map(|link| link.uri.to_file_path().unwrap())
                        .collect_vec(),
                    expected_paths,
                );
            }
            None => {
                if !expected_paths.is_empty() {
                    panic!(
                        "No references were returned, but expected paths: {:?}",
                        expected_paths
                    );
                }
            }
        },
        ExpectedReferences::Locations(expected_locations) => match result {
            Some(definition_links) => {
                pretty_assertions::assert_eq!(
                    definition_links
                        .into_iter()
                        .map(|link| {
                            let range = link.range.unwrap_or_default();
                            (link.uri.to_file_path().unwrap(), range)
                        })
                        .collect_vec(),
                    expected_locations,
                );
            }
            None => {
                if !expected_locations.is_empty() {
                    panic!(
                        "No references were returned, but expected locations: {:?}",
                        expected_locations
                    );
                }
            }
        },
    }

    Ok(())
}

macro_rules! test_references {
    (#[tokio::test] async fn $name:ident(
        $source:expr $(, $arg:expr )* $(,)?
    ) -> Ok([$(($expected_file_path:expr, (($start_line:literal, $start_char:literal), ($end_line:literal, $end_char:literal)))),*$(,)?]);) => {
        #[tokio::test]
        async fn $name() -> Result<(), Box<dyn std::error::Error>> {
            let mut args = TestArgs::default();
            $(ApplyTestArg::apply($arg, &mut args);)*
            run_references_test(
                $source,
                args,
                ExpectedReferences::Locations(vec![
                    $(
                        (
                            $expected_file_path.to_owned(),
                            tombi_text::Range::from((($start_line, $start_char), ($end_line, $end_char))),
                        )
                    ),*
                ]),
            )
            .await
        }
    };
    (#[tokio::test] async fn $name:ident(
        $source:expr $(, $arg:expr )* $(,)?
    ) -> Ok([$($expected_file_path:expr),*$(,)?]);) => {
        #[tokio::test]
        async fn $name() -> Result<(), Box<dyn std::error::Error>> {
            let mut args = TestArgs::default();
            $(ApplyTestArg::apply($arg, &mut args);)*
            run_references_test(
                $source,
                args,
                ExpectedReferences::Paths(vec![$($expected_file_path.to_owned()),*]),
            )
            .await
        }
    };
}

mod references_tests {
    use super::*;

    mod nagi_sql_extension {
        use super::*;

        fn fixture_path() -> std::path::PathBuf {
            project_root_path().join("crates/tombi-lsp/tests/fixtures/nagi-workspace")
        }

        fn references_disabled_config_path() -> std::path::PathBuf {
            project_root_path()
                .join("crates/tombi-lsp/tests/fixtures/extensions/nagi-sql-references-disabled/tombi.toml")
        }

        fn goto_definition_disabled_config_path() -> std::path::PathBuf {
            project_root_path()
                .join("crates/tombi-lsp/tests/fixtures/extensions/nagi-sql-goto-definition-disabled/tombi.toml")
        }

        test_references!(
            #[tokio::test]
            async fn workspace_source_lists_inheriting_member_source_keys(
                r#"
                [workspace]
                members = ["members/*"]
                exclude = ["members/excluded"]

                [workspace.sources.postgres█]
                dialect = "PostgreSQL"

                [sources.postgres]
                workspace = true
                "#,
                SourcePath(fixture_path().join("nagi.toml")),
            ) -> Ok([
                (
                    fixture_path().join("nagi.toml"),
                    ((7, 9), (7, 17))
                ),
                (
                    fixture_path().join("members/app/nagi.toml"),
                    ((0, 8), (0, 16))
                ),
                (
                    fixture_path().join("members/worker/.nagi.toml"),
                    ((3, 9), (3, 17))
                ),
                (
                    fixture_path().join("outside/nagi.toml"),
                    ((3, 9), (3, 17))
                ),
            ]);
        );

        test_references!(
            #[tokio::test]
            async fn hidden_references_setting_disables_nagi_sql_references(
                r#"
                [workspace]
                members = ["members/*"]
                exclude = ["members/excluded"]

                [workspace.sources.postgres█]
                dialect = "PostgreSQL"
                "#,
                SourcePath(fixture_path().join("nagi.toml")),
                ConfigPath(references_disabled_config_path()),
                IncludeDeclaration(true),
            ) -> Ok([]);
        );

        test_references!(
            #[tokio::test]
            async fn include_declaration_is_independent_of_goto_definition_setting(
                r#"
                [workspace]
                members = ["members/*"]
                exclude = ["members/excluded"]

                [workspace.sources.postgres█]
                dialect = "PostgreSQL"

                [sources.postgres]
                workspace = true
                "#,
                SourcePath(fixture_path().join("nagi.toml")),
                ConfigPath(goto_definition_disabled_config_path()),
                IncludeDeclaration(true),
            ) -> Ok([
                (
                    fixture_path().join("nagi.toml"),
                    ((7, 9), (7, 17))
                ),
                (
                    fixture_path().join("members/app/nagi.toml"),
                    ((0, 8), (0, 16))
                ),
                (
                    fixture_path().join("members/worker/.nagi.toml"),
                    ((3, 9), (3, 17))
                ),
                (
                    fixture_path().join("outside/nagi.toml"),
                    ((3, 9), (3, 17))
                ),
                (
                    fixture_path().join("nagi.toml"),
                    ((4, 19), (4, 27))
                ),
            ]);
        );
    }

    mod nagi_sql_workspace_propagation {
        use super::*;

        fn fixture_path() -> std::path::PathBuf {
            project_root_path().join("crates/tombi-lsp/tests/fixtures/nagi-workspace-propagation")
        }

        test_references!(
            #[tokio::test]
            async fn workspace_source_lists_propagated_member_sources(
                r#"
                [workspace]
                members = ["finance", "sales"]

                [workspace.sources.warehouse█]
                dialect = "PostgreSQL"
                include = ["db/**/*.sql"]
                "#,
                SourcePath(fixture_path().join("nagi.toml")),
            ) -> Ok([
                (
                    fixture_path().join("finance/nagi.toml"),
                    ((3, 19), (3, 28))
                ),
                (
                    fixture_path().join("finance/billing/nagi.toml"),
                    ((0, 9), (0, 18))
                ),
            ]);
        );

        test_references!(
            #[tokio::test]
            async fn propagated_workspace_source_lists_its_member_sources(
                r#"
                [workspace]
                members = ["billing", "payroll"]

                [workspace.sources.warehouse█]
                workspace = true
                "#,
                SourcePath(fixture_path().join("finance/nagi.toml")),
            ) -> Ok([
                (
                    fixture_path().join("finance/billing/nagi.toml"),
                    ((0, 9), (0, 18))
                ),
            ]);
        );
    }

    mod cargo_schema {
        use super::*;

        fn fixture_config_path(name: &str) -> std::path::PathBuf {
            project_root_path()
                .join("crates/tombi-lsp/tests/fixtures/extensions")
                .join(name)
                .join("tombi.toml")
        }

        test_references!(
            #[tokio::test]
            async fn feature_key_lists_same_file_and_workspace_usages(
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
            ) -> Ok([
                cargo_feature_navigation_fixture_path().join("workspace/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/renamed-consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/renamed-consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/weak-consumer/Cargo.toml"),
            ]);
        );

        test_references!(
            #[tokio::test]
            async fn cargo_references_use_references_setting_not_goto_definition(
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
                ConfigPath(fixture_config_path("cargo-references-only-enabled")),
            ) -> Ok([
                cargo_feature_navigation_fixture_path().join("workspace/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/renamed-consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/renamed-consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/weak-consumer/Cargo.toml"),
            ]);
        );

        test_references!(
            #[tokio::test]
            async fn include_declaration_appends_definition_location(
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
                IncludeDeclaration(true),
            ) -> Ok([
                cargo_feature_navigation_fixture_path().join("workspace/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/renamed-consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/renamed-consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/weak-consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/provider/Cargo.toml"),
            ]);
        );

        test_references!(
            #[tokio::test]
            async fn server_references_setting_disables_references(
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
                ConfigPath(fixture_config_path("references-disabled")),
            ) -> Ok([]);
        );

        test_references!(
            #[tokio::test]
            async fn optional_dependency_lists_same_manifest_usages(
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
            ) -> Ok([
                cargo_feature_navigation_fixture_path().join("explicit/Cargo.toml"),
            ]);
        );

        test_references!(
            #[tokio::test]
            async fn target_optional_dependency_include_declaration_adds_optional_key_value(
                r#"
                [package]
                name = "example"
                version = "0.1.0"

                [target.'cfg(unix)'.dependencies]
                schemars = { version = "1.0", optional█ = true }

                [features]
                bundle = ["dep:schemars"]
                "#,
                SourcePath(project_root_path().join("crates/example/Cargo.toml")),
                IncludeDeclaration(true),
            ) -> Ok([
                (
                    project_root_path().join("crates/example/Cargo.toml"),
                    ((8, 11), (8, 23))
                ),
                (
                    project_root_path().join("crates/example/Cargo.toml"),
                    ((5, 30), (5, 45))
                ),
            ]);
        );

        test_references!(
            #[tokio::test]
            async fn workspace_dependency_key_lists_member_usages(
                r#"
                [workspace]
                resolver = "2"
                members = ["crates/*"]

                [workspace.dependencies]
                tombi-formatter█ = { path = "crates/tombi-formatter" }
                "#,
                SourcePath(project_root_path().join("Cargo.toml")),
            ) -> Ok([
                project_root_path().join("crates/tombi-lsp/Cargo.toml"),
            ]);
        );

        test_references!(
                #[tokio::test]
            async fn workspace_registry_dependency_key_lists_member_usages(
                    r#"
                [workspace]
                resolver = "2"
                members = ["crates/*"]

                [workspace.dependencies]
                reqwest█ = { version = "0.12.15", default-features = false, features = ["json", "rustls-tls-native-roots"] }
                "#,
                SourcePath(project_root_path().join("Cargo.toml")),
            ) -> Ok([
                project_root_path().join("crates/tombi-schema-store/Cargo.toml"),
                project_root_path().join("crates/tombi-schema-store/Cargo.toml"),
            ]);
        );

        test_references!(
            #[tokio::test]
            async fn package_name_lists_workspace_and_member_dependency_usages(
                r#"
                [package]
                name = "provider█"
                version = "0.1.0"
                edition = "2024"

                [features]
                jsonschema = []
                "#,
                SourcePath(
                    cargo_feature_navigation_fixture_path().join("workspace/provider/Cargo.toml")
                ),
            ) -> Ok([
                cargo_feature_navigation_fixture_path().join("workspace/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/renamed-consumer/Cargo.toml"),
                cargo_feature_navigation_fixture_path().join("workspace/weak-consumer/Cargo.toml"),
            ]);
        );
    }

    mod pyproject_schema {
        use super::*;

        fn pyproject_workspace_fixtures_path() -> std::path::PathBuf {
            project_root_path().join("crates/tombi-lsp/tests/fixtures/pyproject_workspace")
        }

        fn fixture_config_path(name: &str) -> std::path::PathBuf {
            project_root_path()
                .join("crates/tombi-lsp/tests/fixtures/extensions")
                .join(name)
                .join("tombi.toml")
        }

        test_references!(
            #[tokio::test]
            async fn dependency_groups_group_name_lists_include_group_usages(
                r#"
                [dependency-groups]
                dev = [{ include-group = "ci" }]
                qa = [{ include-group = "ci" }]
                ci█ = ["ruff"]
                "#,
                SourcePath(project_root_path().join("pyproject.toml")),
            ) -> Ok([
                project_root_path().join("pyproject.toml"),
                project_root_path().join("pyproject.toml"),
            ]);
        );

        test_references!(
            #[tokio::test]
            async fn dependency_groups_group_references_use_normalized_names(
                r#"
                [dependency-groups]
                dev = [{ include-group = "Lint_Tools" }]
                "lint-tools█" = ["ruff"]
                "#,
                SourcePath(project_root_path().join("pyproject.toml")),
            ) -> Ok([project_root_path().join("pyproject.toml")]);
        );

        test_references!(
            #[tokio::test]
            async fn project_dependencies_without_workspace_root_usage_return_no_references(
                r#"
                [project]
                name = "app1"
                version = "0.1.0"
                dependencies = [
                    "pydantic█"
                ]
                "#,
                SourcePath(pyproject_workspace_fixtures_path().join("members/app1/pyproject.toml")),
            ) -> Ok([]);
        );

        test_references!(
            #[tokio::test]
            async fn project_name_lists_workspace_and_member_dependency_usages(
                r#"
                [project]
                name = "app2█"
                version = "0.1.0"
                dependencies = [
                  "pydantic",
                ]
                "#,
                SourcePath(pyproject_workspace_fixtures_path().join("members/app2/pyproject.toml")),
            ) -> Ok([
                pyproject_workspace_fixtures_path().join("members/app3/pyproject.toml"),
                pyproject_workspace_fixtures_path().join("members/app3/pyproject.toml"),
            ]);
        );

        test_references!(
            #[tokio::test]
            async fn workspace_dependency_string_lists_member_usages(
                r#"
                [project]
                name = "workspace"
                version = "0.1.0"
                dependencies = ["pydantic>=2.10█"]

                [tool.uv.workspace]
                members = [
                    "members/app1",
                    "members/app2",
                    "members/app3",
                ]
                "#,
                SourcePath(pyproject_workspace_fixtures_path().join("pyproject.toml")),
            ) -> Ok([
                pyproject_workspace_fixtures_path().join("members/app1/pyproject.toml"),
                pyproject_workspace_fixtures_path().join("members/app2/pyproject.toml"),
            ]);
        );

        test_references!(
            #[tokio::test]
            async fn workspace_dependency_string_lists_member_build_system_requires(
                r#"
                [project]
                name = "workspace"
                version = "0.1.0"

                [dependency-groups]
                dev = ["hatchling>=1.0█"]

                [tool.uv.workspace]
                members = [
                    "members/app1",
                    "members/app2",
                    "members/app3",
                ]
                "#,
                SourcePath(pyproject_workspace_fixtures_path().join("pyproject.toml")),
            ) -> Ok([
                pyproject_workspace_fixtures_path().join("members/app3/pyproject.toml"),
            ]);
        );

        test_references!(
            #[tokio::test]
            async fn include_declaration_adds_workspace_dependency_declaration_for_member_dependency(
                r#"
                [project]
                name = "app1"
                version = "0.1.0"
                dependencies = [
                    "pydantic█"
                ]
                "#,
                SourcePath(pyproject_workspace_fixtures_path().join("members/app1/pyproject.toml")),
                IncludeDeclaration(true),
            ) -> Ok([
                pyproject_workspace_fixtures_path().join("pyproject.toml"),
            ]);
        );

        test_references!(
            #[tokio::test]
            async fn pyproject_references_use_references_setting_not_goto_definition(
                r#"
                [project]
                name = "workspace"
                version = "0.1.0"
                dependencies = ["pydantic>=2.10█"]

                [tool.uv.workspace]
                members = [
                    "members/app1",
                    "members/app2",
                    "members/app3",
                ]
                "#,
                SourcePath(pyproject_workspace_fixtures_path().join("pyproject.toml")),
                ConfigPath(fixture_config_path("pyproject-references-only-enabled")),
            ) -> Ok([
                pyproject_workspace_fixtures_path().join("members/app1/pyproject.toml"),
                pyproject_workspace_fixtures_path().join("members/app2/pyproject.toml"),
            ]);
        );

        test_references!(
            #[tokio::test]
            async fn pyproject_include_declaration_adds_current_dependency_group(
                r#"
                [dependency-groups]
                dev = [{ include-group = "ci" }]
                qa = [{ include-group = "ci" }]
                ci█ = ["ruff"]
                "#,
                SourcePath(project_root_path().join("pyproject.toml")),
                IncludeDeclaration(true),
            ) -> Ok([
                project_root_path().join("pyproject.toml"),
                project_root_path().join("pyproject.toml"),
                project_root_path().join("pyproject.toml"),
            ]);
        );
    }
}
