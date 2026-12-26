mod goto_type_definition_tests {
    use super::*;
    use tombi_test_lib::{
        adjacent_applicators_test_schema_path, adjacent_one_of_hover_test_schema_path,
        exact_index_string_test_schema_path, issue_1895_rustfmt_like_schema_path,
        lsp_consistency_test_schema_path,
    };

    struct ExpectedRange(tombi_text::Range);
    struct ExpectedRanges(Vec<tombi_text::Range>);

    mod strict_priority {
        use super::*;

        test_goto_type_definition!(
            #[tokio::test]
            async fn document_directive_strict_false_overrides_default(
                r#"
                #:tombi schema.strict = false
                items = [{ name = "█value", extra = true }]
                "#,
                SchemaPath(tombi_test_lib::project_root_path().join(
                    "schemas/subschema-strict-order-test.schema.json"
                )),
            ) -> Ok(tombi_test_lib::project_root_path().join(
                "schemas/subschema-strict-order-test.schema.json"
            ));
        );
    }

    mod tombi_schema {
        use super::*;
        use tombi_test_lib::tombi_schema_path;

        test_goto_type_definition!(
            #[tokio::test]
            async fn tombi_toml_version(
                r#"
                toml-version = "█v1.0.0"
                "#,
                SourcePath("tombi.toml".into()),
                SchemaPath(tombi_schema_path()),
            ) -> Ok(tombi_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn tombi_schema_catalog_path(
                r#"
                [schema.catalog]
                path = "█https://www.schemastore.org/api/json/catalog.json"
                "#,
                SourcePath("tombi.toml".into()),
                SchemaPath(tombi_schema_path()),
            ) -> Ok(tombi_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn tombi_schemas(
                r#"
                [[schemas█]]
                "#,
                SourcePath("tombi.toml".into()),
                SchemaPath(tombi_schema_path()),
            ) -> Ok(tombi_schema_path());
        );
    }

    mod cargo_schema {
        use super::*;
        use tombi_test_lib::cargo_schema_path;

        test_goto_type_definition!(
            #[tokio::test]
            async fn cargo_package_name(
                r#"
                [package]
                name█ = "tombi"
                "#,
                SourcePath("Cargo.toml".into()),
                SchemaPath(cargo_schema_path()),
            ) -> Ok(cargo_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn cargo_package_readme(
                r#"
                [package]
                readme = "█README.md"
                "#,
                SourcePath("Cargo.toml".into()),
                SchemaPath(cargo_schema_path()),
            ) -> Ok(cargo_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn cargo_dependencies_key(
                r#"
                [dependencies]
                serde█ = { workspace = true }
                "#,
                SourcePath("Cargo.toml".into()),
                SchemaPath(cargo_schema_path()),
            ) -> Ok(cargo_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn cargo_profile_release_strip_debuginfo(
                r#"
                [profile.release]
                strip = "debuginfo█"
                "#,
                SourcePath("Cargo.toml".into()),
                SchemaPath(cargo_schema_path()),
            ) -> Ok(cargo_schema_path());
        );
    }

    mod pyproject_schema {
        use super::*;

        use tombi_test_lib::pyproject_schema_path;

        test_goto_type_definition!(
            #[tokio::test]
            async fn pyproject_project_readme(
                r#"
                [project]
                readme = "█1.0.0"
                "#,
                SourcePath("pyproject.toml".into()),
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(pyproject_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn pyproject_dependency_groups(
                r#"
                [dependency-groups]
                dev = [
                    "█pytest>=8.3.3",
                ]
                "#,
                SourcePath("pyproject.toml".into()),
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(pyproject_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn pyproject_tool_taskipy_tasks_format(
                r#"
                [tool.taskipy.tasks]
                format█ = "ruff"
                "#,
                SourcePath(tombi_test_lib::project_root_path().join("pyproject.toml")),
                SchemaPath(pyproject_schema_path()),
            ) -> Ok("https://www.schemastore.org/partial-taskipy.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn pyproject_tombi_document_directive_toml_version(
                r#"
                #:tombi toml-version█ = "v1.0.0"
                [project]
                name = "tombi"
                "#,
                SourcePath("pyproject.toml".into()),
                SchemaPath(pyproject_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-document-directive.json");
        );
    }

    mod remote_schema_with_another_id {
        use super::*;

        test_goto_type_definition!(
            #[tokio::test]
            async fn returns_the_fetched_url_instead_of_the_id(
                r#"
                name█ = "tombi"
                "#,
                CachedSchema(
                    "https://example.org/fetched.schema.json",
                    r#"{
                        "$id": "https://example.com/id.schema.json",
                        "type": "object",
                        "properties": { "name": { "type": "string" } }
                    }"#,
                ),
                tombi_lsp::backend::Options {
                    offline: Some(true),
                    ..Default::default()
                },
            ) -> Ok("https://example.org/fetched.schema.json");
        );
    }

    mod create_remote_file_disabled {
        use super::*;
        use tombi_test_lib::tombi_schema_path;

        test_goto_type_definition!(
            #[tokio::test]
            async fn keeps_local_schema(
                r#"
                toml-version = "█v1.0.0"
                "#,
                SourcePath("tombi.toml".into()),
                SchemaPath(tombi_schema_path()),
                CreateRemoteFileDisabled,
            ) -> Ok(tombi_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn opens_cached_schema_with_another_id(
                r#"
                name█ = "tombi"
                "#,
                CreateRemoteFileDisabled,
                CachedSchema(
                    "https://example.org/fetched.schema.json",
                    r#"{
                        "$id": "https://example.com/id.schema.json",
                        "type": "object",
                        "properties": { "name": { "type": "string" } }
                    }"#,
                ),
                tombi_lsp::backend::Options {
                    offline: Some(true),
                    ..Default::default()
                },
            ) -> Ok(
                tombi_schema_store::get_http_cache_file_path(
                    &"https://example.org/fetched.schema.json".parse().unwrap()
                )
                .await
                .unwrap()
            );
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn drops_embedded_schema(
                r#"
                #:tombi toml-version█ = "v1.0.0"
                "#,
                SourcePath("tombi.toml".into()),
                CreateRemoteFileDisabled,
            ) -> Ok(None);
        );
    }

    mod adjacent_one_of_schema {
        use super::*;

        test_goto_type_definition!(
            #[tokio::test]
            async fn adjacent_one_of_builtin_hooks_key(
                r#"
                [[repos]]
                repo = "builtin"
                ho█oks = []
                "#,
                SchemaPath(adjacent_one_of_hover_test_schema_path()),
            ) -> Ok(adjacent_one_of_hover_test_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn adjacent_one_of_builtin_hook_id_value(
                r#"
                [[repos]]
                repo = "builtin"
                hooks = [
                  { id = "█hook" }
                ]
                "#,
                SchemaPath(adjacent_one_of_hover_test_schema_path()),
                ExpectedRange(((73, 8), (73, 12)).into()),
            ) -> Ok(adjacent_one_of_hover_test_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn adjacent_one_of_reversed_builtin_hook_id_value(
                r#"
                [[repos_reversed]]
                repo = "builtin"
                hooks = [
                  { id = "█hook" }
                ]
                "#,
                SchemaPath(adjacent_one_of_hover_test_schema_path()),
                ExpectedRange(((73, 8), (73, 12)).into()),
            ) -> Ok(adjacent_one_of_hover_test_schema_path());
        );
    }

    mod adjacent_applicators_schema {
        use super::*;

        test_goto_type_definition!(
            #[tokio::test]
            async fn minimum_without_type_string_value(
                r#"
                type_agnostic_minimum = "te█xt"
                "#,
                SchemaPath(adjacent_applicators_test_schema_path()),
            ) -> Ok(adjacent_applicators_test_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn issue_2042_string_branch_value(
                r#"
                issue_2042_address = "https://exa█mple.com"
                "#,
                SchemaPath(adjacent_applicators_test_schema_path()),
            ) -> Ok(adjacent_applicators_test_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn same_type_enum_one_of_value(
                r#"
                same_type_enum_one_of = "r█ed"
                "#,
                SchemaPath(adjacent_applicators_test_schema_path()),
            ) -> Ok(adjacent_applicators_test_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn adjacent_all_of_offset_date_time_value(
                r#"
                offset_date_time_all = 2024-01-15T█10:30:00Z
                "#,
                SchemaPath(adjacent_applicators_test_schema_path()),
            ) -> Ok(adjacent_applicators_test_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn adjacent_all_of_boolean_value(
                r#"
                boolean_all = tr█ue
                "#,
                SchemaPath(adjacent_applicators_test_schema_path()),
            ) -> Ok(adjacent_applicators_test_schema_path());
        );
    }

    mod lakefile_all_of_schema {
        use super::*;

        fn schema_path() -> std::path::PathBuf {
            tombi_test_lib::project_root_path().join("schemas/lakefile-all-of-test.schema.json")
        }

        test_goto_type_definition!(
            #[tokio::test]
            async fn array_of_table_key(
                r#"
                name = "lean4-sample"

                [[lean_█lib]]
                name = "Lean4Sample"
                "#,
                SchemaPath(schema_path()),
                ExpectedRange(((35, 8), (35, 18)).into()),
            ) -> Ok(schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn array_of_table_property_key(
                r#"
                name = "lean4-sample"

                [[lean_lib]]
                na█me = "Lean4Sample"
                "#,
                SchemaPath(schema_path()),
                ExpectedRange(((18, 12), (18, 18)).into()),
            ) -> Ok(schema_path());
        );
    }

    mod composite_array_items_schema {
        use super::*;

        fn schema_path() -> std::path::PathBuf {
            tombi_test_lib::project_root_path()
                .join("crates/tombi-lsp/tests/fixtures/composite-array-items.schema.json")
        }

        test_goto_type_definition!(
            #[tokio::test]
            async fn all_of_item_property(
                r#"
                [[all_items]]
                na█me = "value"
                "#,
                SchemaPath(schema_path()),
                ExpectedRange(((173, 8), (173, 14)).into()),
            ) -> Ok(schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn one_of_item_property(
                r#"
                [[one_items]]
                na█me = "value"
                "#,
                SchemaPath(schema_path()),
                ExpectedRange(((173, 8), (173, 14)).into()),
            ) -> Ok(schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn any_of_item_property(
                r#"
                [[any_items]]
                na█me = "value"
                "#,
                SchemaPath(schema_path()),
                ExpectedRange(((173, 8), (173, 14)).into()),
            ) -> Ok(schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn any_of_returns_all_applicable_property_definitions(
                r#"
                [any_shared]
                val█ue = "value"
                "#,
                SchemaPath(schema_path()),
                ExpectedRanges(vec![
                    ((33, 12), (33, 19)).into(),
                    ((38, 12), (38, 19)).into(),
                ]),
            ) -> Ok(schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn any_of_returns_all_property_definitions_when_no_branch_matches(
                r#"
                [any_shared]
                val█ue = 42
                "#,
                SchemaPath(schema_path()),
                ExpectedRanges(vec![
                    ((33, 12), (33, 19)).into(),
                    ((38, 12), (38, 19)).into(),
                ]),
            ) -> Ok(schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn one_of_returns_all_property_definitions_when_no_branch_matches(
                r#"
                [one_shared]
                val█ue = 42
                "#,
                SchemaPath(schema_path()),
                ExpectedRanges(vec![
                    ((158, 12), (158, 19)).into(),
                    ((163, 12), (163, 19)).into(),
                ]),
            ) -> Ok(schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn all_of_returns_all_property_definitions(
                r#"
                [all_shared]
                val█ue = "value"
                "#,
                SchemaPath(schema_path()),
                ExpectedRanges(vec![
                    ((118, 12), (118, 19)).into(),
                    ((123, 12), (123, 19)).into(),
                ]),
            ) -> Ok(schema_path());
        );
    }

    mod consistency_schema {
        use super::*;

        test_goto_type_definition!(
            #[tokio::test]
            async fn typed_extra_table_known_scalar_value(
                r#"
                [typed_extra_table]
                known = "█value"
                "#,
                SchemaPath(lsp_consistency_test_schema_path()),
            ) -> Ok(lsp_consistency_test_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn typed_extra_table_unevaluated_properties_id_value(
                r#"
                [typed_extra_table]
                extra = { id = "█value" }
                "#,
                SchemaPath(lsp_consistency_test_schema_path()),
            ) -> Ok(lsp_consistency_test_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn typed_unevaluated_tuple_id_value(
                r#"
                typed_unevaluated_tuple = [1, { id = "█value" }]
                "#,
                SchemaPath(lsp_consistency_test_schema_path()),
            ) -> Ok(lsp_consistency_test_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn typed_overflow_tuple_id_value(
                r#"
                typed_overflow_tuple = [1, { id = "█value" }]
                "#,
                SchemaPath(lsp_consistency_test_schema_path()),
            ) -> Ok(lsp_consistency_test_schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn exact_index_string_subschema_value(
                r#"
                items = ["zero", "█scoped"]
                "#,
                SubSchemaPath {
                    root: "items[1]".to_string(),
                    path: exact_index_string_test_schema_path(),
                },
            ) -> Ok(exact_index_string_test_schema_path());
        );
    }

    mod ref_sibling_schema {
        use super::*;

        fn schema_path() -> std::path::PathBuf {
            tombi_test_lib::ref_sibling_annotations_test_schema_path()
        }

        test_goto_type_definition!(
            #[tokio::test]
            async fn sibling_property_definition(
                r#"
                [settings]
                loc█al = "value"
                "#,
                SchemaPath(schema_path()),
            ) -> Ok(schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn referenced_property_definition(
                r#"
                [settings]
                bas█e = "value"
                "#,
                SchemaPath(schema_path()),
            ) -> Ok(schema_path());
        );
    }

    mod recursive_schema {
        use super::*;

        test_goto_type_definition!(
            #[tokio::test]
            async fn recursive_ref_nested_property(
                r#"
                [metadata.nested]
                ta█gs = []
                "#,
                SchemaPath(tombi_test_lib::recursive_schema_path()),
            ) -> Ok(tombi_test_lib::recursive_schema_path());
        );
    }

    mod issue_1895_schema {
        use super::*;

        test_goto_type_definition!(
            #[tokio::test]
            async fn annotation_only_property_key_goto_type_definition(
                r#"
                max_width = 120
                igno█re = ["*_capnp.rs"]
                "#,
                SchemaPath(issue_1895_rustfmt_like_schema_path()),
            ) -> Ok(issue_1895_rustfmt_like_schema_path());
        );
    }

    mod type_test_schema {
        use super::*;

        use tombi_test_lib::type_test_schema_path;

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_document_directive(
                r#"
                #:tombi schema.strict█ = true

                [table]
                integer = 42
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-document-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_document_directive_in_integer_scope(
                r#"
                #:tombi schema.strict█ = true
                integer = 42
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-document-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_document_directive_in_table_scope(
                r#"
                #:tombi schema.strict█ = true

                [table]
                integer = 42
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-document-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_root_table_directive(
                r#"
                # tombi: lint.rules.const-value.disabled█ = true

                key = "value"
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-root-table-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_root_table_directive_at_end(
                r#"
                key = "value"

                # tombi: lint.rules.const-value.disabled█ = true
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-group-boundary-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_key_string_directive(
                r#"
                # tombi: lint.rules.key-empty█ = "off"
                string = "string"
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-key-string-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_comment_directive_array_newline_string(
                r#"
                # tombi: lint.rules.array-min-items█ = "off"
                array = [

                  "string"
                ]
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-key-array-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_key_array_comment_directive_newline_string(
                r#"
                array = [
                  # tombi: lint.rules.array-min-items█ = "off"

                  "string"
                ]
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-array-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_key_array_comment_directive_string(
                r#"
                array = [
                  # tombi: lint.rules.string-min-length█ = "off"
                  "string"
                ]
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-string-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_key_array_string_directive(
                r#"
                array = [
                  "string" # tombi: lint.rules.string-min-length█ = "off"
                ]
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-string-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_key_array_string_comma_directive(
                r#"
                array = [
                  "string", # tombi: lint.rules.string-min-length█ = "off"
                ]
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-string-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_key_array_string_newline_comma_directive(
                r#"
                array = [
                  "string"
                  , # tombi: lint.rules.string-min-length█ = "off"
                ]
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-string-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_key_array_string_comma_newline_bracket_directive(
                r#"
                array = [
                  "string",
                  # tombi: lint.rules.array-min-items█ = "off"
                ]
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-group-boundary-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_key_array_string_newline_comma_bracket_directive(
                r#"
                array = [
                  "string"
                  ,
                ] # tombi: lint.rules.array-min-items█ = "off"
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-key-array-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_nested_array_leading_comment_directive(
                r#"
                array = [
                  # tombi: lint.rules.array-min-items█ = "off"
                  []
                ]
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-array-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_key_inline_table_directive_leading(
                r#"
                # tombi: lint.rules.table-min-properties█ = "off"
                inline-table = { key = "value", }
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-key-inline-table-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_nested_inline_table_leading_comment_directive(
                r#"
                array = [
                  # tombi: lint.rules.table-min-properties█ = "off"
                  { key = "value", }
                ]
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-inline-table-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_key_inline_table_directive_inner_dangling(
                r#"
                inline-table = { # tombi: lint.rules.table-min-properties█ = "off"
                  key = "value",
                }
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-key-inline-table-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_key_inline_table_directive(
                r#"
                inline-table = { key = "value", } # tombi: lint.rules.table-min-properties█ = "off"
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-key-inline-table-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_key_table_directive(
                r#"
                # tombi: lint.rules.const-value.disabled█ = true
                [table]
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-key-table-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_table_directive(
                r#"
                [table]
                # tombi: lint.rules.const-value.disabled█ = true
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-table-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_key_array_of_table_directive(
                r#"
                # tombi: lint.rules.const-value.disabled█ = true
                [[array]]
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-key-array-of-table-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_table_key_array_of_table_directive(
                r#"
                [[array]] # tombi: lint.rules.const-value.disabled█ = true
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-key-array-of-table-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn type_test_tombi_array_of_table_directive(
                r#"
                [[array]]
                # tombi: lint.rules.const-value.disabled█ = true
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-table-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn key_eq_value_with_comment_directive(
                r#"
                key = "value"  # tombi: lint.rules.string-pattern.disabled█ = true
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-key-string-directive.json");
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn key1_key2_eq_value_with_comment_directive(
                r#"
                key1.key2 = "value"  # tombi: lint.rules.string-pattern.disabled█ = true
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok("tombi://www.schemastore.tombi/tombi-key-string-directive.json");
        );
    }

    mod issue_2164_compound_schema {
        use super::*;

        fn fixture_path() -> std::path::PathBuf {
            tombi_test_lib::project_root_path()
                .join("crates/tombi-lsp/tests/fixtures/issue-2164-compound-schema")
        }

        test_goto_type_definition!(
            #[tokio::test]
            async fn navigates_to_embedded_resource_in_bundle(
                r#"
                [tool.tombi]
                strict█ = true
                "#,
                SourcePath(fixture_path().join("input.toml")),
                SchemaPath(fixture_path().join("schema.json")),
                tombi_lsp::backend::Options {
                    offline: Some(true),
                    cache: tombi_cache::Options {
                        no_cache: Some(true),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            ) -> Ok(fixture_path().join("schema.json"));
        );
    }

    mod one_of_const_description_schema {
        use super::*;

        fn schema_path() -> std::path::PathBuf {
            tombi_test_lib::project_root_path()
                .join("crates/tombi-lsp/tests/fixtures/one-of-const-description.schema.json")
        }

        test_goto_type_definition!(
            #[tokio::test]
            async fn inline_one_of_value(
                r#"
                inline = "r█ed"
                "#,
                SchemaPath(schema_path()),
                ExpectedRange(((4, 4), (4, 12)).into()),
            ) -> Ok(schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn all_of_ref_one_of_value(
                r#"
                wrapped = "r█ed"
                "#,
                SchemaPath(schema_path()),
                ExpectedRange(((11, 4), (11, 13)).into()),
            ) -> Ok(schema_path());
        );
    }

    mod ref_sibling_projection_schema {
        use super::*;

        fn schema_path() -> std::path::PathBuf {
            tombi_test_lib::project_root_path()
                .join("crates/tombi-lsp/tests/fixtures/ref-sibling-projection.schema.json")
        }

        test_goto_type_definition!(
            #[tokio::test]
            async fn plain_ref_value(
                r#"
                plain_ref = "a█bc"
                "#,
                SchemaPath(schema_path()),
                ExpectedRange(((4, 4), (4, 15)).into()),
            ) -> Ok(schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn constrained_ref_value(
                r#"
                constrained_ref = "a█bc"
                "#,
                SchemaPath(schema_path()),
                ExpectedRange(((7, 4), (7, 21)).into()),
            ) -> Ok(schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn typed_ref_value(
                r#"
                typed_ref = "a█bc"
                "#,
                SchemaPath(schema_path()),
                ExpectedRange(((11, 4), (11, 15)).into()),
            ) -> Ok(schema_path());
        );

        test_goto_type_definition!(
            #[tokio::test]
            async fn typed_one_of_ref_value(
                r#"
                typed_one_of_ref = "r█ed"
                "#,
                SchemaPath(schema_path()),
                ExpectedRange(((15, 4), (15, 22)).into()),
            ) -> Ok(schema_path());
        );
    }

    #[macro_export]
    macro_rules! test_goto_type_definition {
        (#[tokio::test] async fn $name:ident(
            $source:expr $(, $arg:expr )* $(,)?
        ) -> Ok(None)$(;)?) => {
            test_goto_type_definition!(
                #[tokio::test]
                async fn $name(
                    $source $(, $arg)*, ExpectedRanges(vec![]),
                ) -> Ok(String::new());
            );
        };
        (#[tokio::test] async fn $name:ident(
            $source:expr $(, $arg:expr )* $(,)?
        ) -> Ok($expected_schema_path:expr)$(;)?) => {
            #[tokio::test]
            async fn $name() -> Result<(), Box<dyn std::error::Error>> {
                use std::io::Write;
                use itertools::Itertools;
                use tombi_lsp::handler::{handle_did_open, handle_goto_type_definition};
                use tombi_lsp::Backend;
                use tower_lsp_server::{
                    gen_lsp_types::{
                        DidOpenTextDocumentParams, PartialResultParams, TextDocumentIdentifier,
                        TextDocumentItem, TextDocumentPositionParams, Uri, WorkDoneProgressParams,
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
                    expected_ranges: Option<Vec<tombi_text::Range>>,
                    create_remote_file_disabled: bool,
                    cache_home: Option<tombi_test_lib::TestCacheHome>,
                    cached_schema: Option<CachedSchema>,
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
                struct CreateRemoteFileDisabled;

                impl ApplyTestArg for CreateRemoteFileDisabled {
                    fn apply(self, args: &mut TestArgs) {
                        args.create_remote_file_disabled = true;
                    }
                }

                /// The URL and the content of a remote schema in the cache.
                #[allow(unused)]
                struct CachedSchema(&'static str, &'static str);

                impl ApplyTestArg for CachedSchema {
                    fn apply(self, args: &mut TestArgs) {
                        args.cache_home = Some(tombi_test_lib::TestCacheHome::new());
                        args.cached_schema = Some(self);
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

                impl ApplyTestArg for ExpectedRange {
                    fn apply(self, args: &mut TestArgs) {
                        args.expected_ranges = Some(vec![self.0]);
                    }
                }

                impl ApplyTestArg for ExpectedRanges {
                    fn apply(self, args: &mut TestArgs) {
                        args.expected_ranges = Some(self.0);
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

                if let Some(CachedSchema(url, content)) = &args.cached_schema {
                    let cache_path =
                        tombi_schema_store::get_http_cache_file_path(&url.parse()?).await;
                    tombi_cache::save_to_cache(cache_path.as_deref(), content.as_bytes()).await?;

                    schema_items.push(tombi_config::SchemaItem::Root(tombi_config::RootSchema {
                        toml_version: None,
                        path: url.to_string(),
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
                    .unwrap_or("test.toml".into());

                let temp_dir = source_path.parent().ok_or("failed to get parent directory")?;
                let Ok(temp_file) = tempfile::NamedTempFile::with_suffix_in(
                    ".toml",
                    temp_dir,
                ) else {
                    return Err("failed to create a temporary file for the test data".into());
                };

                let mut toml_text = textwrap::dedent($source).trim().to_string();

                let Some(index) = toml_text.as_str().find("█") else {
                    return Err("failed to find position marker (█) in the test data".into());
                };

                toml_text.remove(index);
                if temp_file.as_file().write_all(toml_text.as_bytes()).is_err() {
                    return Err("failed to write to temporary file".into());
                };
                let line_index =
                tombi_text::LineIndex::new(toml_text.as_str());

                let Ok(toml_file_url) = Uri::from_file_path(temp_file.path()) else {
                    return Err("failed to convert temporary file path to URL".into());
                };

                if !schema_items.is_empty() || args.create_remote_file_disabled {
                    let config_schema_store = backend
                        .config_manager
                        .config_schema_store_for_file(temp_file.path())
                        .await;

                    let mut test_config = config_schema_store.config;
                    let mut existing_schemas = test_config.schemas.take().unwrap_or_default();
                    existing_schemas.extend(schema_items);
                    test_config.schemas = Some(existing_schemas);
                    if args.create_remote_file_disabled {
                        test_config.lsp = Some(tombi_config::LspOptions {
                            goto_type_definition: Some(tombi_config::LspGotoDefinition {
                                create_remote_file: Some(tombi_config::LspCreateRemoteFile {
                                    enabled: Some(false.into()),
                                }),
                                ..Default::default()
                            }),
                            ..Default::default()
                        });
                    }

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

                let params = tower_lsp_server::gen_lsp_types::TypeDefinitionParams {
                    text_document_position_params: TextDocumentPositionParams {
                        text_document: TextDocumentIdentifier { uri: toml_file_url },
                        position: tombi_text::Offset::of(&toml_text[..index]).into_lsp(&line_index, tombi_text::EncodingKind::Utf16),
                    },
                    work_done_progress_params: WorkDoneProgressParams::default(),
                    partial_result_params: PartialResultParams::default(),
                };

                let Ok(result) = handle_goto_type_definition(&backend, params).await else {
                    return Err("failed to handle goto_type_definition".into());
                };

                log::debug!("goto_type_definition result: {:#?}", result);

                let expected_path = $expected_schema_path.to_owned();

                trait IntoPathString {
                    fn into_path_string(self) -> String;
                }

                impl IntoPathString for String {
                    fn into_path_string(self) -> String {
                        self
                    }
                }

                impl IntoPathString for std::path::PathBuf {
                    fn into_path_string(self) -> String {
                        self.to_string_lossy().to_string()
                    }
                }

                match result {
                    Some(definition_links) => {
                        if let Some(expected_ranges) = args.expected_ranges {
                            pretty_assertions::assert_eq!(
                                definition_links.iter().map(|link| link.range).collect_vec(),
                                expected_ranges,
                            );
                        } else {
                            pretty_assertions::assert_eq!(
                                definition_links.len(),
                                1,
                                "Existing cases must continue to return exactly one definition",
                            );
                        }
                        let expected_count = definition_links.len();
                        let definition_urls = definition_links.into_iter().map(|mut link| {
                                match link.uri.scheme() {
                                    "file" => link.uri.to_file_path().unwrap().into_path_string(),
                                    "tombi" | "http" | "https" => {
                                        link.uri.set_fragment(None);
                                        link.uri.to_string()
                                    },
                                    _ => panic!("unexpected schema: {}", link.uri.scheme()),
                                }
                            }).collect_vec();

                        log::debug!("definition_urls: {:#?}", definition_urls);

                        pretty_assertions::assert_eq!(
                            definition_urls,
                            vec![expected_path.into_path_string(); expected_count],
                        );},
                    None if args.expected_ranges.as_ref().is_some_and(Vec::is_empty) => {}
                    None => {
                        panic!("No type definition link was returned, but expected path: {:?}", expected_path);
                    }
                }

                Ok(())
            }
        };
    }
}
