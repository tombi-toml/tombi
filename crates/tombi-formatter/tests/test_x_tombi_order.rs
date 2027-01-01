mod table_keys_order {
    use tombi_formatter::{Formatter, test_format};

    mod pyproject {
        use super::*;
        use tombi_config::FormatRules;
        use tombi_test_lib::{project_root_path, pyproject_schema_path};

        test_format! {
            #[tokio::test]
            async fn test_project(
                r#"
                [project]
                version = "0.1.0"
                readme = "README.md"
                description = "A test project"
                name = "test-project"
                requires-python = ">=3.8"
                authors = [
                    {name = "Test Author", email = "test@example.com"}
                ]
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [project]
                name = "test-project"
                version = "0.1.0"
                description = "A test project"
                readme = "README.md"
                requires-python = ">=3.8"
                authors = [{ name = "Test Author", email = "test@example.com" }]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_root_tables_order_with_schema_directive(
                r#"#:schema https://www.schemastore.org/pyproject.json
[build-system]
requires = ["hatchling"]
build-backend = "hatchling.build"

[project]
name = "demo"
"#,
                SchemaPath(pyproject_schema_path()),
                SourcePath(project_root_path().join("pyproject.toml")),
            ) -> Ok(
                r#"#:schema https://www.schemastore.org/pyproject.json

[project]
name = "demo"

[build-system]
requires = ["hatchling"]
build-backend = "hatchling.build"
"#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_schema_directive_with_table_and_array_order_and_trailing_comment(
                r#"#:schema https://www.schemastore.org/pyproject.json
[build-system]
requires = [
  "b" # bc
  , "a"
]

[project]
name = "demo"
dependencies = [
  "z", # zc
  "y" # yc
]
"#,
                SchemaPath(pyproject_schema_path()),
                SourcePath(project_root_path().join("pyproject.toml")),
            ) -> Ok(
                r#"#:schema https://www.schemastore.org/pyproject.json

[project]
name = "demo"
dependencies = [
  "y",  # yc
  "z",  # zc
]

[build-system]
requires = [
  "a",
  "b",  # bc
]
"#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_project_dependencies_single_line(
                r#"
                [project]
                name = "tombi"
                version = "1.0.0"
                description = "Reserved package for tombi"
                requires-python = ">=3.10"
                dependencies = ["tombi-cli>=0.0.0", "maturin>=1.5,<2.0"]
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [project]
                name = "tombi"
                version = "1.0.0"
                description = "Reserved package for tombi"
                requires-python = ">=3.10"
                dependencies = ["maturin>=1.5,<2.0", "tombi-cli>=0.0.0"]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_project_dependencies_single_line_with_comma(
                r#"
                [project]
                name = "tombi"
                version = "1.0.0"
                description = "Reserved package for tombi"
                requires-python = ">=3.10"
                dependencies = ["tombi-cli>=0.0.0", "maturin>=1.5,<2.0",]
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [project]
                name = "tombi"
                version = "1.0.0"
                description = "Reserved package for tombi"
                requires-python = ">=3.10"
                dependencies = [
                  "maturin>=1.5,<2.0",
                  "tombi-cli>=0.0.0",
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_project_dependencies_multiple_lines(
                r#"
                [project]
                name = "tombi"
                version = "1.0.0"
                description = "Reserved package for tombi"
                requires-python = ">=3.10"
                dependencies = [
                  "tombi-linter>=0.0.0",
                  "tombi-formatter>=0.0.0",
                  "maturin>=1.5,<2.0",
                  "tombi-cli>=0.0.0"
                ]
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [project]
                name = "tombi"
                version = "1.0.0"
                description = "Reserved package for tombi"
                requires-python = ">=3.10"
                dependencies = ["maturin>=1.5,<2.0", "tombi-cli>=0.0.0", "tombi-formatter>=0.0.0", "tombi-linter>=0.0.0"]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_project_dependencies_multiple_lines_with_comment(
                r#"
                [project]
                name = "tombi"
                version = "1.0.0"
                description = "Reserved package for tombi"
                requires-python = ">=3.10"
                dependencies = [
                  "tombi-linter>=0.0.0",
                  "tombi-formatter>=0.0.0",
                  # maturin leading comment1
                  # maturin leading comment2
                  "maturin>=1.5,<2.0", # maturin trailing comment
                  # tombi-cli leading comment1
                  # tombi-cli leading comment2
                  "tombi-cli>=0.0.0" # tombi-cli trailing comment
                  ,
                ]
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [project]
                name = "tombi"
                version = "1.0.0"
                description = "Reserved package for tombi"
                requires-python = ">=3.10"
                dependencies = [
                  # maturin leading comment1
                  # maturin leading comment2
                  "maturin>=1.5,<2.0",  # maturin trailing comment
                  # tombi-cli leading comment1
                  # tombi-cli leading comment2
                  "tombi-cli>=0.0.0",  # tombi-cli trailing comment
                  "tombi-formatter>=0.0.0",
                  "tombi-linter>=0.0.0",
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_project_dependencies_first_value_with_leading_comment(
                r#"
                [project]
                dependencies = [
                  # ruff leading comment
                  "ruff>=0.7.4",
                  "maturin>=1.5,<2.0",
                ]
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [project]
                dependencies = [
                  "maturin>=1.5,<2.0",
                  # ruff leading comment
                  "ruff>=0.7.4",
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_dependency_groups_multiple_lines_with_comment(
                r#"
                [project]
                name = "tombi"
                version = "1.0.0"
                requires-python = ">=3.10"
                dependencies = []

                [dependency-groups]
                dev = [
                  "pytest>=8.3.3", # pytest trailing comment
                  "ruff>=0.7.4"
                ]
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [project]
                name = "tombi"
                version = "1.0.0"
                requires-python = ">=3.10"
                dependencies = []

                [dependency-groups]
                dev = [
                  "pytest>=8.3.3",  # pytest trailing comment
                  "ruff>=0.7.4"
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_dependency_groups_multiple_lines_include_group(
                r#"
                [project]
                name = "tombi"
                version = "1.0.0"
                requires-python = ">=3.10"
                dependencies = []

                [dependency-groups]
                dev = [
                  { include-group = "stub" },
                  "pytest>=8.3.3",
                  { include-group = "ci" },
                  "ruff>=0.7.4",
                ]
                ci = [
                  "ruff>=0.7.4",
                  "pytest-ci>=0.0.0",
                ]
                stub = [
                  "pytest-stub>=1.1.0",
                ]
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [project]
                name = "tombi"
                version = "1.0.0"
                requires-python = ">=3.10"
                dependencies = []

                [dependency-groups]
                dev = [
                  "pytest>=8.3.3",
                  "ruff>=0.7.4",
                  { include-group = "ci" },
                  { include-group = "stub" },
                ]
                ci = [
                  "pytest-ci>=0.0.0",
                  "ruff>=0.7.4",
                ]
                stub = [
                  "pytest-stub>=1.1.0",
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_dependency_groups_singleline_include_group_v1_1_0(
                r#"
                #:tombi toml-version = "v1.1.0"
                [dependency-groups]
                dev = [
                  "maturin>=1.5,<2.0",
                  "pytest>=9.0.3",
                  "ruff>=0.7.4",
                  { include-group = "stub" },
                ]
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                #:tombi toml-version = "v1.1.0"

                [dependency-groups]
                dev = [
                  "maturin>=1.5,<2.0",
                  "pytest>=9.0.3",
                  "ruff>=0.7.4",
                  { include-group = "stub" },
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_dependency_groups_multiline_include_group_v1_1_0(
                r#"
                #:tombi toml-version = "v1.1.0"
                [dependency-groups]
                dev = [
                  "maturin>=1.5,<2.0",
                  "pytest>=9.0.3",
                  "ruff>=0.7.4",
                  { include-group = "stub", },
                ]
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                #:tombi toml-version = "v1.1.0"

                [dependency-groups]
                dev = [
                  "maturin>=1.5,<2.0",
                  "pytest>=9.0.3",
                  "ruff>=0.7.4",
                  {
                    include-group = "stub",
                  },
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_dependency_groups_multiple_lines_include_group_with_comment_directive_array_values_order_ascending(
                r#"
                [dependency-groups]
                # tombi: format.rules.array-values-order = "ascending"
                dev = [
                  { include-group = "stub" },
                  "pytest>=8.3.3",
                  { include-group = "ci" },
                  "ruff>=0.7.4",
                ]
                ci = [
                  "ruff>=0.7.4",
                  "pytest-ci>=0.0.0",
                ]
                stub = [
                  "pytest-stub>=1.1.0",
                ]
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [dependency-groups]
                # tombi: format.rules.array-values-order = "ascending"
                dev = [
                  { include-group = "ci" },
                  "pytest>=8.3.3",
                  "ruff>=0.7.4",
                  { include-group = "stub" },
                ]
                ci = [
                  "pytest-ci>=0.0.0",
                  "ruff>=0.7.4",
                ]
                stub = [
                  "pytest-stub>=1.1.0",
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_dependency_groups_multiple_lines_include_group_with_separator_line(
                r#"
                [dependency-groups]
                dev = [
                  { include-group = "stub" },
                  "pytest>=8.3.3",

                  { include-group = "ci" },
                  "ruff>=0.7.4",
                ]
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [dependency-groups]
                dev = [
                  "pytest>=8.3.3",
                  { include-group = "stub" },

                  "ruff>=0.7.4",
                  { include-group = "ci" },
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_tool_poetry_dependencies(
                r#"
                [project]
                name = "test-project"
                version = "0.1.0"
                description = "A test project"
                authors = [{ name = "test-user" }]
                readme = "README.md"

                [tool.poetry.dependencies]
                python = ">=3.11 <3.13"
                pydantic = "^2.5"
                pandas = "^2.2.0"
                "#,
                SchemaPath(pyproject_schema_path()),
                SourcePath(project_root_path().join("pyproject.toml")),
            ) -> Ok(
                r#"
                [project]
                name = "test-project"
                version = "0.1.0"
                description = "A test project"
                readme = "README.md"
                authors = [{ name = "test-user" }]

                [tool.poetry.dependencies]
                pandas = "^2.2.0"
                pydantic = "^2.5"
                python = ">=3.11 <3.13"
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_tool_mypy_overrides(
                r#"
                [[tool.mypy.overrides]]
                module = [
                    "pendulum.mixins.default",
                    "tests.test_parsing",
                    "tests.date.test_add",
                    "tests.date.test_behavior",
                    "tests.date.test_construct",
                    "tests.date.test_comparison",
                    "tests.date.test_day_of_week_modifiers",
                    "tests.date.test_diff",
                ]
                ignore_errors = true
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [[tool.mypy.overrides]]
                module = [
                  "pendulum.mixins.default",
                  "tests.test_parsing",
                  "tests.date.test_add",
                  "tests.date.test_behavior",
                  "tests.date.test_construct",
                  "tests.date.test_comparison",
                  "tests.date.test_day_of_week_modifiers",
                  "tests.date.test_diff",
                ]
                ignore_errors = true
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_tool_unknown_array_of_tables(
                r#"
                [[tool.foo]]
                bar = 1
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [[tool.foo]]
                bar = 1
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_tool_table_keys_order_disabled_is_true(
                r#"
                [project]
                name = "test-project"

                [tool]  # tombi: format.rules.table-keys-order.disabled = true
                [tool.uv]
                [tool.pyright]
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [project]
                name = "test-project"

                [tool]  # tombi: format.rules.table-keys-order.disabled = true
                [tool.uv]

                [tool.pyright]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_tool_table_keys_order_disabled_is_true_inline(
                r#"
                project.name = "test-project"

                tool = { uv = {}, pyright = { } }  # tombi: format.rules.table-keys-order.disabled = true
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                project.name = "test-project"

                tool = { uv = {}, pyright = {} }  # tombi: format.rules.table-keys-order.disabled = true
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_tool_table_keys_order_disabled_is_true_inline_with_inline_table_brace_space_width_zero(
                r#"
                project.name = "test-project"

                tool = { uv = {}, pyright = { } }  # tombi: format.rules.table-keys-order.disabled = true
                "#,
                SchemaPath(pyproject_schema_path()),
                FormatOptions {
                    rules: Some(FormatRules {
                        inline_table_brace_space_width: Some(0.into()),
                        ..Default::default()
                    }),
                }
            ) -> Ok(
                r#"
                project.name = "test-project"

                tool = {uv = {}, pyright = {}}  # tombi: format.rules.table-keys-order.disabled = true
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_dependency_groups_empty_key_value_group(
                r#"
                [dependency-groups]
                "" = []
                dev = [
                  "pytest>=8.3.3",
                  "ruff>=0.7.4",
                  { include-group = "stub" },
                ]
                stub = [
                  "pytest-stub>=1.1.0",
                ]
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [dependency-groups]
                "" = []
                dev = [
                  "pytest>=8.3.3",
                  "ruff>=0.7.4",
                  { include-group = "stub" },
                ]
                stub = [
                  "pytest-stub>=1.1.0",
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_project_with_deprecated_license_table(
                r#"
                [project]
                version = "0.1.0"
                license = { text = "MIT" }
                name = "test-project"
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [project]
                name = "test-project"
                version = "0.1.0"
                license = { text = "MIT" }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_project_with_deprecated_license_file_table(
                r#"
                [project]
                dependencies = ["requests", "attrs"]
                license = { file = "LICENSE" }
                name = "test-project"
                "#,
                SchemaPath(pyproject_schema_path()),
            ) -> Ok(
                r#"
                [project]
                name = "test-project"
                license = { file = "LICENSE" }
                dependencies = ["attrs", "requests"]
                "#
            )
        }
    }

    mod cargo {
        use tombi_test_lib::cargo_schema_path;

        use super::*;

        test_format! {
            #[tokio::test]
            async fn test_cargo_package_include_keeps_pattern_order(
                r#"
                [package]
                include = ["src/**", "!src/generated/**"]
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                [package]
                include = ["src/**", "!src/generated/**"]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_package_exclude_keeps_pattern_order(
                r#"
                [package]
                exclude = ["src/**", "!src/generated/**"]
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                [package]
                exclude = ["src/**", "!src/generated/**"]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_package(
                r#"
                [package]
                name = "toml-version"
                authors.workspace = true
                edition.workspace = true
                license.workspace = true
                repository.workspace = true
                version.workspace = true
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                [package]
                name = "toml-version"
                version.workspace = true
                authors.workspace = true
                edition.workspace = true
                repository.workspace = true
                license.workspace = true
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_package2(
                r#"
                [package]
                name = "toml-version"
                authors = { workspace = true }
                edition = { workspace = true }
                license = { workspace = true }
                repository = { workspace = true }
                version = { workspace = true }
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                [package]
                name = "toml-version"
                version = { workspace = true }
                authors = { workspace = true }
                edition = { workspace = true }
                repository = { workspace = true }
                license = { workspace = true }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_package_with_disabled_comment_directive(
                r#"
                # tombi: format.rules.table-keys-order.disabled = true
                [package]
                name = "toml-version"
                authors = { workspace = true }
                edition = { workspace = true }
                license = { workspace = true }
                repository = { workspace = true }
                version = { workspace = true }
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                # tombi: format.rules.table-keys-order.disabled = true
                [package]
                name = "toml-version"
                authors = { workspace = true }
                edition = { workspace = true }
                license = { workspace = true }
                repository = { workspace = true }
                version = { workspace = true }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_package_with_ascending_comment_directive(
                r#"
                # tombi: format.rules.table-keys-order = "ascending"
                [package]
                name = "toml-version"
                authors = { workspace = true }
                edition = { workspace = true }
                license = { workspace = true }
                repository = { workspace = true }
                version = { workspace = true }
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                # tombi: format.rules.table-keys-order = "ascending"
                [package]
                authors = { workspace = true }
                edition = { workspace = true }
                license = { workspace = true }
                name = "toml-version"
                repository = { workspace = true }
                version = { workspace = true }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_dependencies_and_features(
                r#"
                [features]
                default = ["clap"]
                clap = ["clap/derive"]

                [dependencies]
                serde = { features = ["derive"], version = "^1.0.0" }
                clap = { version = "4.5.0" }
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                [features]
                default = ["clap"]
                clap = ["clap/derive"]

                [dependencies]
                clap = { version = "4.5.0" }
                serde = { version = "^1.0.0", features = ["derive"] }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_default_feature(
                r#"
                [features]
                wasm = ["tombi-schema-store/wasm"]
                clap = ["dep:clap"]
                default = ["clap", "native"]
                native = ["tombi-schema-store/native"]
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                [features]
                default = ["clap", "native"]
                clap = ["dep:clap"]
                native = ["tombi-schema-store/native"]
                wasm = ["tombi-schema-store/wasm"]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_feature_values_grouped_by_default_dependency_and_name(
                r#"
                [features]
                default = ["zeta10", "dep:zeta10", "alpha", "dep:alpha", "zeta2", "dep:zeta2"]
                bundle = ["zeta", "dep:zeta", "default", "alpha", "dep:alpha"]
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                [features]
                default = ["dep:alpha", "dep:zeta2", "dep:zeta10", "alpha", "zeta2", "zeta10"]
                bundle = ["default", "dep:alpha", "dep:zeta", "alpha", "zeta"]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_dependencies(
                r#"
                [dependencies]
                serde = { features = ["derive"], version = "^1.0.0" }
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                [dependencies]
                serde = { version = "^1.0.0", features = ["derive"] }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_dependencies_trailing_comma(
                r#"
                [dependencies]
                serde = { features = ["std", "derive",], version = "^1.0.0" }
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                [dependencies]
                serde = {
                  version = "^1.0.0",
                  features = [
                    "derive",
                    "std",
                  ]
                }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_dependencies_trailing_comma_with_comment_directive(
                r#"
                [dependencies]
                serde = { features = [
                  # tombi: format.rules.array-values-order.disabled = true

                  "std", "derive",
                ], version = "^1.0.0" }
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                [dependencies]
                serde = {
                  version = "^1.0.0",
                  features = [
                    # tombi: format.rules.array-values-order.disabled = true

                    "std",
                    "derive",
                  ]
                }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_workspace_dependencies(
                r#"
                [workspace.dependencies]
                serde.version = "^1.0.0"
                serde.features = ["derive"]
                serde.workspace = true
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                [workspace.dependencies]
                serde.workspace = true
                serde.version = "^1.0.0"
                serde.features = ["derive"]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_workspace_dependencies_complex(
                r#"
                [workspace.dependencies]
                serde.version = "^1.0.0"
                serde.workspace = true
                serde.features = ["derive"]
                anyhow = "1.0.89"
                chrono = { version = "0.4.38", features = ["serde"] }
                reqwest.default-features = false
                reqwest.version = "0.12.9"
                reqwest.features = ["json", "rustls-tls"]
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                [workspace.dependencies]
                anyhow = "1.0.89"
                chrono = { version = "0.4.38", features = ["serde"] }
                reqwest.version = "0.12.9"
                reqwest.default-features = false
                reqwest.features = ["json", "rustls-tls"]
                serde.workspace = true
                serde.version = "^1.0.0"
                serde.features = ["derive"]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_workspace_dependencies_complex_with_separator_line(
                r#"
                [workspace.dependencies]

                # Serde dependency

                serde.version = "^1.0.0"
                serde.workspace = true
                serde.features = ["derive"]

                # Other dependencies

                anyhow = "1.0.89"
                chrono = { version = "0.4.38", features = ["serde"] }

                # Reqwest dependency
                reqwest.default-features = false
                reqwest.version = "0.12.9"
                reqwest.features = ["json", "rustls-tls"]
                "#,
                SchemaPath(cargo_schema_path()),
            ) -> Ok(
                r#"
                [workspace.dependencies]
                # Serde dependency

                serde.workspace = true
                serde.version = "^1.0.0"
                serde.features = ["derive"]

                # Other dependencies

                anyhow = "1.0.89"
                chrono = { version = "0.4.38", features = ["serde"] }

                reqwest.version = "0.12.9"
                # Reqwest dependency
                reqwest.default-features = false
                reqwest.features = ["json", "rustls-tls"]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_lints_rust_not_sorted_when_schema_format_rules_disabled(
                r#"
                [lints.rust]
                deprecated = "warn"
                aarch64_softfloat_neon = "warn"
                "#,
                ConfigText(
                    r#"
                    [[schemas]]
                    path = "tombi://www.schemastore.org/cargo.json"
                    include = ["Cargo.toml"]
                    [schemas.format.rules.array-values-order]
                    enabled = false
                    [schemas.format.rules.table-keys-order]
                    enabled = false
                    "#
                ),
                SourcePath(tombi_test_lib::project_root_path().join("Cargo.toml")),
            ) -> Ok(
                r#"
                [lints.rust]
                deprecated = "warn"
                aarch64_softfloat_neon = "warn"
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_root_tables_sorted_when_schema_disabled(
                r#"
                [workspace]

                [workspace.package]

                [profile.release]

                [workspace.lints.rust]

                [workspace.dependencies]
                "#,
                SourcePath(tombi_test_lib::project_root_path().join("Cargo.toml")),
                ConfigText(
                    r#"
                    [schema]
                    enabled = false
                    "#
                ),
            ) -> Ok(
                r#"
                [workspace]
                [workspace.package]

                [workspace.lints.rust]

                [workspace.dependencies]

                [profile.release]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_root_tables_not_sorted_when_schema_table_keys_order_disabled(
                r#"
                [workspace]

                [workspace.package]

                [profile.release]

                [workspace.lints.rust]

                [workspace.dependencies]
                "#,
                SourcePath(tombi_test_lib::project_root_path().join("Cargo.toml")),
                ConfigText(
                    r#"
                    [[schemas]]
                    path = "tombi://www.schemastore.org/cargo.json"
                    include = ["Cargo.toml"]
                    [schemas.format.rules.table-keys-order]
                    enabled = false
                    "#
                ),
            ) -> Ok(
                r#"
                [workspace]
                [workspace.package]

                [profile.release]

                [workspace.lints.rust]

                [workspace.dependencies]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_root_tables_sorted_by_comment_directive_when_schema_table_keys_order_disabled(
                r#"
                # tombi: format.rules.table-keys-order = "ascending"

                [workspace]

                [workspace.package]

                [profile.release]

                [workspace.lints.rust]

                [workspace.dependencies]
                "#,
                SourcePath(tombi_test_lib::project_root_path().join("Cargo.toml")),
                ConfigText(
                    r#"
                    [[schemas]]
                    path = "tombi://www.schemastore.org/cargo.json"
                    include = ["Cargo.toml"]
                    [schemas.format.rules.table-keys-order]
                    enabled = false
                    "#
                ),
            ) -> Ok(
                r#"
                # tombi: format.rules.table-keys-order = "ascending"

                [profile.release]

                [workspace]
                [workspace.dependencies]

                [workspace.lints.rust]

                [workspace.package]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_root_comment_directive_precedes_schema_override_order(
                r#"
                # tombi: format.rules.table-keys-order = "ascending"

                [workspace]

                [workspace.package]

                [profile.release]

                [workspace.lints.rust]

                [workspace.dependencies]
                "#,
                SourcePath(tombi_test_lib::project_root_path().join("Cargo.toml")),
                ConfigText(
                    r#"
                    [[schemas]]
                    path = "tombi://www.schemastore.org/cargo.json"
                    include = ["Cargo.toml"]

                    [[schemas.overrides]]
                    targets = [""]
                    format.rules.table-keys-order = "descending"
                    "#
                ),
            ) -> Ok(
                r#"
                # tombi: format.rules.table-keys-order = "ascending"

                [profile.release]

                [workspace]
                [workspace.dependencies]

                [workspace.lints.rust]

                [workspace.package]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_cargo_root_tables_not_sorted_when_schema_overrides_table_keys_order_disabled(
                r#"
                [workspace]

                [workspace.package]

                [profile.release]

                [workspace.lints.rust]

                [workspace.dependencies]
                "#,
                SourcePath(tombi_test_lib::project_root_path().join("Cargo.toml")),
                ConfigText(
                    r#"
                    [[schemas]]
                    path = "tombi://www.schemastore.org/cargo.json"
                    include = ["Cargo.toml"]

                    [[schemas.overrides]]
                    targets = [""]
                    format.rules.table-keys-order.enabled = false
                    "#
                ),
            ) -> Ok(
                r#"
                [workspace]
                [workspace.package]

                [workspace.dependencies]

                [workspace.lints.rust]

                [profile.release]
                "#
            )
        }
    }

    mod tombi {
        use super::*;
        use tombi_test_lib::tombi_schema_path;

        test_format! {
            #[tokio::test]
            async fn test_tombi_schemas(
                r#"
                [[schemas]]
                include = ["type-test.toml"]
                path = "schemas/type-test.schema.json"
                "#,
                SchemaPath(tombi_schema_path()),
            ) -> Ok(
                r#"
                [[schemas]]
                path = "schemas/type-test.schema.json"
                include = ["type-test.toml"]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_schema_options_follow_schema_order(
                r#"
                [schema]
                lint = { rules = {} }
                format = { rules = {} }
                catalog = { paths = [] }
                "#,
                SchemaPath(tombi_schema_path()),
            ) -> Ok(
                r#"
                [schema]
                catalog = { paths = [] }
                format = { rules = {} }
                lint = { rules = {} }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_tombi_schemas_multiple(
                r#"
                [[schemas]]
                include = ["type-test.toml"]
                path = "schemas/type-test.schema.json"

                [[schemas]]
                include = ["type-test.toml"]
                path = "schemas/type-test.schema.json"
                "#,
                SchemaPath(tombi_schema_path()),
            ) -> Ok(
                r#"
                [[schemas]]
                path = "schemas/type-test.schema.json"
                include = ["type-test.toml"]

                [[schemas]]
                path = "schemas/type-test.schema.json"
                include = ["type-test.toml"]
                "#
            )
        }
    }

    mod type_test {
        use tombi_test_lib::type_test_schema_path;

        use super::*;

        test_format! {
            #[tokio::test]
            async fn test_array_sort(
                r#"
                [[array]]
                integer = 1

                [[array]]
                integer = 2

                [array.table]
                key = "value"

                [[array]]
                integer = 3
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok(source)
        }

        test_format! {
            #[tokio::test]
            async fn test_nested_array_sort(
                r#"
                [[array1]]
                integer = 1

                [[array1]]
                integer = 2

                [array1.table1]
                key1 = "2"

                [[array1.table1.array2]]
                key2 = "1"

                [[array1.table1.array2]]
                key2 = "2"

                [array1.table1.array2.table2]
                key3 = "1"

                [[array1]]
                integer = 3
                "#,
                SchemaPath(type_test_schema_path()),
            ) -> Ok(source)
        }
    }

    mod non_schema {
        use super::*;

        test_format! {
            #[tokio::test]
            async fn test_header_order(
                r#"
                key2.key3 = "value1"
                key1 = "value2"
                key2.key4 = "value3"
                key4 = "value4"
                key5 = "value5"

                [aaa]
                key1 = "value1"
                key2 = "value2"

                [bbb]
                key3 = "value3"
                key4 = "value4"

                [aaa.ccc]
                key5 = "value5"
                "#,
            ) -> Ok(r#"
                key2.key3 = "value1"
                key2.key4 = "value3"
                key1 = "value2"
                key4 = "value4"
                key5 = "value5"

                [aaa]
                key1 = "value1"
                key2 = "value2"

                [aaa.ccc]
                key5 = "value5"

                [bbb]
                key3 = "value3"
                key4 = "value4"
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_comment_directive_sort(
                r#"
                # tombi: format.rules.table-keys-order = "descending"

                key2.key3 = "value1"
                key1 = "value2"
                key2.key4 = "value3"
                key4 = "value4"
                key5 = "value5"

                [aaa]
                key1 = "value1"

                [bbb]
                key2 = "value2"

                [ccc]
                key3 = "value3"

                [ccc.ddd]
                key4 = "value4"

                [ccc.eee]
                key5 = "value5"
                "#,
            ) -> Ok(r#"
                # tombi: format.rules.table-keys-order = "descending"

                key5 = "value5"
                key4 = "value4"
                key2.key4 = "value3"
                key2.key3 = "value1"
                key1 = "value2"

                [ccc]
                key3 = "value3"

                [ccc.eee]
                key5 = "value5"

                [ccc.ddd]
                key4 = "value4"

                [bbb]
                key2 = "value2"

                [aaa]
                key1 = "value1"
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_array_of_tables(
                r#"
                [[aaa]]
                key1 = "value1"
                key2 = "value2"

                [[aaa]]
                key1 = "value3"
                key2 = "value4"

                [aaa.key3]
                key4 = "value5"

                [[aaa]]
                key1 = "value6"
                key2 = "value7"

                [[aaa]]
                key1 = "value8"
                key2 = "value9"
                "#,
            ) -> Ok(source)
        }

        test_format! {
            #[tokio::test]
            async fn test_array_values_order_ascending_offset_date_time_across_offsets(
                r#"
                # tombi: format.rules.array-values-order = "ascending"
                key = [2024-02-29T23:30:00Z, 2024-03-01T01:00:00+02:00]
                "#,
            ) -> Ok(
                r#"
                # tombi: format.rules.array-values-order = "ascending"
                key = [2024-03-01T01:00:00+02:00, 2024-02-29T23:30:00Z]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_array_values_order_ascending_offset_date_time_with_fraction(
                r#"
                # tombi: format.rules.array-values-order = "ascending"
                key = [2024-01-01T00:00:00.5Z, 2024-01-01T00:00:00Z]
                "#,
            ) -> Ok(
                r#"
                # tombi: format.rules.array-values-order = "ascending"
                key = [2024-01-01T00:00:00Z, 2024-01-01T00:00:00.5Z]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_array_values_order_descending_offset_date_time_same_instant(
                r#"
                # tombi: format.rules.array-values-order = "descending"
                key = [2024-01-01T09:00:00+09:00, 2024-01-01T00:00:00Z]
                "#,
            ) -> Ok(source)
        }

        test_format! {
            #[tokio::test]
            async fn test_array_with_leading_comment_directive(
                r#"
                # tombi: format.rules.array-values-order = "ascending"
                key = [

                  5, 4, 3
                ]
                "#,
            ) -> Ok(
                r#"
                # tombi: format.rules.array-values-order = "ascending"
                key = [3, 4, 5]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_multiple_arrays_with_same_comment_directive_schema(
                r#"
                # tombi: format.rules.array-values-order = "ascending"
                first = [3, 1, 2]

                # tombi: format.rules.array-values-order = "descending"
                second = [3, 1, 2]
                "#,
            ) -> Ok(
                r#"
                # tombi: format.rules.array-values-order = "ascending"
                first = [1, 2, 3]

                # tombi: format.rules.array-values-order = "descending"
                second = [3, 2, 1]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_array_with_inner_comment_directive(
                r#"
                key = [
                  # tombi: format.rules.array-values-order = "ascending"

                  5, 4, 3
                ]
                "#,
            ) -> Ok(
                r#"
                key = [
                  # tombi: format.rules.array-values-order = "ascending"

                  3,
                  4,
                  5
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_array_with_inner_comment_directive_with_separator_line_without_trailing_comma(
                r#"
                key = [
                  # tombi: format.rules.array-values-order = "ascending"

                  2, 1,

                  4, 3
                ]
                "#,
            ) -> Ok(
                r#"
                key = [
                  # tombi: format.rules.array-values-order = "ascending"

                  1,
                  2,

                  3,
                  4
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_array_with_trailing_comment_directive(
                r#"
                key = [

                  5, 4, 3,
                ]  # tombi: format.rules.array-values-order = "ascending"
                "#,
            ) -> Ok(
                r#"
                key = [
                  3,
                  4,
                  5,
                ]  # tombi: format.rules.array-values-order = "ascending"
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_array_with_inner_comment_directive_with_trailing_comment(
                r#"
                key = [
                  # tombi: format.rules.array-values-order = "ascending"

                  # leading comment1
                  5 # trailing comment1

                  # leading comment2
                  , # trailing comment2
                  4, # trailing comment3
                  3 # trailing comment4
                ]
                "#,
            ) -> Ok(
                r#"
                key = [
                  # tombi: format.rules.array-values-order = "ascending"

                  3,  # trailing comment4
                  4,  # trailing comment3
                  # leading comment1
                  5  # trailing comment1
                  # leading comment2
                  ,  # trailing comment2
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_inline_table_with_leading_comment_directive(
                r#"
                # tombi: format.rules.table-keys-order = "ascending"
                key = { key5 = 5, key4 = 4, key3 = 3 }
                "#,
            ) -> Ok(
                r#"
                # tombi: format.rules.table-keys-order = "ascending"
                key = { key3 = 3, key4 = 4, key5 = 5 }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_inline_table_with_inner_comment_directive(
                r#"
                key = {
                  # tombi: format.rules.table-keys-order = "ascending"

                  key5 = 5, key4 = 4, key3 = 3
                }
                "#,
                TomlVersion::V1_1_0,
            ) -> Ok(
                r#"
                key = {
                  # tombi: format.rules.table-keys-order = "ascending"

                  key3 = 3,
                  key4 = 4,
                  key5 = 5
                }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_inline_table_with_inner_comment_directive_with_separator_line_without_trailing_comma(
                r#"
                key = {
                  # tombi: format.rules.table-keys-order = "ascending"

                  b = 2, a = 1,

                  d = 4, c = 3
                }
                "#,
                TomlVersion::V1_1_0,
            ) -> Ok(
                r#"
                key = {
                  # tombi: format.rules.table-keys-order = "ascending"

                  a = 1,
                  b = 2,

                  c = 3,
                  d = 4
                }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_array_order_keeps_leading_comments_of_first_value(
                r#"
                key = [
                  # tombi: format.rules.array-values-order = "ascending"

                  # leading comment1
                  # leading comment2
                  2,
                  1,

                  # leading comment3
                  4, # trailing comment4
                  3 # trailing comment3
                ]
                "#,
            ) -> Ok(
                r#"
                key = [
                  # tombi: format.rules.array-values-order = "ascending"

                  1,
                  # leading comment1
                  # leading comment2
                  2,

                  3,  # trailing comment3
                  # leading comment3
                  4,  # trailing comment4
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_table_order_keeps_first_key_after_comment_ending_with_space(
                "[t]\n# tombi: format.rules.table-keys-order = \"ascending\"\n\nb = 2\na = 1 # one \n",
            ) -> Ok(
                "[t]\n# tombi: format.rules.table-keys-order = \"ascending\"\n\na = 1  # one\nb = 2\n"
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_array_order_keeps_first_value_after_comment_ending_with_comma(
                "key = [\n  # tombi: format.rules.array-values-order = \"ascending\"\n\n  3,\n  2, # two,\n  1\n]",
            ) -> Ok(
                "key = [\n  # tombi: format.rules.array-values-order = \"ascending\"\n\n  1,\n  2,  # two,\n  3\n]\n"
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_array_order_value_after_trailing_comment_becomes_last(
                "key = [\n  # tombi: format.rules.array-values-order = \"ascending\"\n\n  3, # three\n  2, 1]",
            ) -> Ok(
                "key = [\n  # tombi: format.rules.array-values-order = \"ascending\"\n\n  1,\n  2,\n  3,  # three\n]\n"
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_inline_table_order_keeps_leading_comments_of_first_key(
                r#"
                key = {
                  # tombi: format.rules.table-keys-order = "ascending"

                  # leading comment1
                  # leading comment2
                  b = 2,
                  a = 1,
                }
                "#,
                TomlVersion::V1_1_0,
            ) -> Ok(
                r#"
                key = {
                  # tombi: format.rules.table-keys-order = "ascending"

                  a = 1,
                  # leading comment1
                  # leading comment2
                  b = 2,
                }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_array_comma_on_next_line_after_trailing_comment(
                r#"
                key = [
                  1 # comment
                  , 2
                ]
                "#,
            ) -> Ok(
                r#"
                key = [
                  1,  # comment
                  2
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_inline_table_comma_on_next_line_after_trailing_comment(
                r#"
                key = { a = 1 # comment
                  , b = 2 }
                "#,
            ) -> Ok(
                r#"
                key = {
                  a = 1,  # comment
                  b = 2
                }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_array_order_moves_trailing_comment_before_closing_bracket(
                r#"
                # tombi: format.rules.array-values-order = "ascending"
                key = [2 # comment
                , 1]
                "#,
            ) -> Ok(
                r#"
                # tombi: format.rules.array-values-order = "ascending"
                key = [
                  1,
                  2,  # comment
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_inline_table_order_moves_trailing_comment_before_closing_brace(
                r#"
                # tombi: format.rules.table-keys-order = "ascending"
                key = { b = 2 # comment
                , a = 1 }
                "#,
            ) -> Ok(
                r#"
                # tombi: format.rules.table-keys-order = "ascending"
                key = {
                  a = 1,
                  b = 2,  # comment
                }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_inline_table_with_trailing_comment_directive(
                r#"
                key = {
                  key5 = 5, key4 = 4, key3 = 3,
                }  # tombi: format.rules.table-keys-order = "ascending"
                "#,
                TomlVersion::V1_1_0,
            ) -> Ok(
                r#"
                key = {
                  key3 = 3,
                  key4 = 4,
                  key5 = 5,
                }  # tombi: format.rules.table-keys-order = "ascending"
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_inline_table_with_inner_comment_directive_with_trailing_comment(
                r#"
                key = {
                  # tombi: format.rules.table-keys-order = "ascending"

                  # leading comment1
                  key5 = 5 # trailing comment1

                  # leading comment2
                  , # trailing comment2
                  key4 = 4, # trailing comment3
                  key3 = 3 # trailing comment4
                }
                "#,
                TomlVersion::V1_1_0,
            ) -> Ok(
                r#"
                key = {
                  # tombi: format.rules.table-keys-order = "ascending"

                  key3 = 3,  # trailing comment4
                  key4 = 4,  # trailing comment3
                  # leading comment1
                  key5 = 5  # trailing comment1
                  # leading comment2
                  ,  # trailing comment2
                }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_empty_key_value_group_version_sort(
                r#"
                # tombi: format.rules.table-keys-order = "version-sort"

                dev-1 = []
                "" = []
                dev = []
                "#,
                TomlVersion::V1_1_0,
            ) -> Ok(
                r#"
                # tombi: format.rules.table-keys-order = "version-sort"

                "" = []
                dev = []
                dev-1 = []
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_empty_key_value_group_ascending(
                r#"
                # tombi: format.rules.table-keys-order = "ascending"

                stub = []
                "" = []
                dev = []
                "#,
                TomlVersion::V1_1_0,
            ) -> Ok(
                r#"
                # tombi: format.rules.table-keys-order = "ascending"

                "" = []
                dev = []
                stub = []
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_empty_key_value_group_descending(
                r#"
                # tombi: format.rules.table-keys-order = "descending"

                stub = []
                "" = []
                dev = []
                "#,
                TomlVersion::V1_1_0,
            ) -> Ok(
                r#"
                # tombi: format.rules.table-keys-order = "descending"

                stub = []
                dev = []
                "" = []
                "#
            )
        }
    }

    mod file_schema {
        use super::*;

        test_format! {
            #[tokio::test]
            async fn test_comment_sort1(
                r#"
                #:schema ./schemas/x-tombi-table-keys-order.schema.json

                # root key values begin dangling comment1
                # root key values begin dangling comment2

                # root key values begin dangling comment3
                # root key values begin dangling comment4

                # table b header leading comment
                [b] # table b header trailing comment
                # table b key values begin dangling comment1
                # table b key values begin dangling comment2

                # table b key values begin dangling comment3
                # table b key values begin dangling comment4

                # key_b leading comment1
                key_b = "b" # key_b trailing comment1

                # table b key values end dangling comment1
                # table b key values end dangling comment2

                # table b key values end dangling comment3
                # table b key values end dangling comment4

                # table a header leading comment
                [a] # table a header trailing comment
                # table a key values begin dangling comment1
                # table a key values begin dangling comment2

                # table a key values begin dangling comment3
                # table a key values begin dangling comment4

                # key_a leading comment1
                key_a = "a" # key_a trailing comment1

                # table a key values end dangling comment1
                # table a key values end dangling comment2

                # table a key values end dangling comment3
                # table a key values end dangling comment4
                "#,
            ) -> Ok(
                r#"
                #:schema ./schemas/x-tombi-table-keys-order.schema.json

                # root key values begin dangling comment1
                # root key values begin dangling comment2

                # root key values begin dangling comment3
                # root key values begin dangling comment4

                # table a header leading comment
                [a]  # table a header trailing comment
                # table a key values begin dangling comment1
                # table a key values begin dangling comment2

                # table a key values begin dangling comment3
                # table a key values begin dangling comment4

                # key_a leading comment1
                key_a = "a"  # key_a trailing comment1

                # table a key values end dangling comment1
                # table a key values end dangling comment2

                # table a key values end dangling comment3
                # table a key values end dangling comment4

                # table b header leading comment
                [b]  # table b header trailing comment
                # table b key values begin dangling comment1
                # table b key values begin dangling comment2

                # table b key values begin dangling comment3
                # table b key values begin dangling comment4

                # key_b leading comment1
                key_b = "b"  # key_b trailing comment1

                # table b key values end dangling comment1
                # table b key values end dangling comment2

                # table b key values end dangling comment3
                # table b key values end dangling comment4
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_comment_sort2(
                r#"
                #:schema ./schemas/x-tombi-table-keys-order.schema.json

                # root key values begin dangling comment1
                # root key values begin dangling comment2

                # root key values begin dangling comment3
                # root key values begin dangling comment4

                key1 = "value1"
                key2 = "value2"

                # table b header leading comment
                [b] # table b header trailing comment
                # table b key values begin dangling comment1
                # table b key values begin dangling comment2

                # table b key values begin dangling comment3
                # table b key values begin dangling comment4

                # key_b leading comment1
                key_b = "b" # key_b trailing comment1

                # table b key values end dangling comment1
                # table b key values end dangling comment2

                # table b key values end dangling comment3
                # table b key values end dangling comment4

                # table a header leading comment
                [a] # table a header trailing comment
                # table a key values begin dangling comment1
                # table a key values begin dangling comment2

                # table a key values begin dangling comment3
                # table a key values begin dangling comment4

                # key_a leading comment1
                key_a = "a" # key_a trailing comment1

                # table a key values end dangling comment1
                # table a key values end dangling comment2

                # table a key values end dangling comment3
                # table a key values end dangling comment4
                "#,
            ) -> Ok(
                r#"
                #:schema ./schemas/x-tombi-table-keys-order.schema.json

                # root key values begin dangling comment1
                # root key values begin dangling comment2

                # root key values begin dangling comment3
                # root key values begin dangling comment4

                key1 = "value1"
                key2 = "value2"

                # table a header leading comment
                [a]  # table a header trailing comment
                # table a key values begin dangling comment1
                # table a key values begin dangling comment2

                # table a key values begin dangling comment3
                # table a key values begin dangling comment4

                # key_a leading comment1
                key_a = "a"  # key_a trailing comment1

                # table a key values end dangling comment1
                # table a key values end dangling comment2

                # table a key values end dangling comment3
                # table a key values end dangling comment4

                # table b header leading comment
                [b]  # table b header trailing comment
                # table b key values begin dangling comment1
                # table b key values begin dangling comment2

                # table b key values begin dangling comment3
                # table b key values begin dangling comment4

                # key_b leading comment1
                key_b = "b"  # key_b trailing comment1

                # table b key values end dangling comment1
                # table b key values end dangling comment2

                # table b key values end dangling comment3
                # table b key values end dangling comment4
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_comment_sort3(
                r#"
                #:schema ./schemas/x-tombi-table-keys-order.schema.json

                # root key values begin dangling comment1
                # root key values begin dangling comment2

                # root key values begin dangling comment3
                # root key values begin dangling comment4

                key1 = "value1"
                key2 = "value2"

                # root key values end dangling comment1
                # root key values end dangling comment2

                # root key values end dangling comment3
                # root key values end dangling comment4

                # table b header leading comment
                [b] # table b header trailing comment
                # table b key values begin dangling comment1
                # table b key values begin dangling comment2

                # table b key values begin dangling comment3
                # table b key values begin dangling comment4

                # key_b leading comment1
                key_b = "b" # key_b trailing comment1

                # table b key values end dangling comment1
                # table b key values end dangling comment2

                # table b key values end dangling comment3
                # table b key values end dangling comment4

                # table a header leading comment
                [a] # table a header trailing comment
                # table a key values begin dangling comment1
                # table a key values begin dangling comment2

                # table a key values begin dangling comment3
                # table a key values begin dangling comment4

                # key_a leading comment1
                key_a = "a" # key_a trailing comment1

                # table a key values end dangling comment1
                # table a key values end dangling comment2

                # table a key values end dangling comment3
                # table a key values end dangling comment4
                "#,
            ) -> Ok(
                r#"
                #:schema ./schemas/x-tombi-table-keys-order.schema.json

                # root key values begin dangling comment1
                # root key values begin dangling comment2

                # root key values begin dangling comment3
                # root key values begin dangling comment4

                key1 = "value1"
                key2 = "value2"

                # root key values end dangling comment1
                # root key values end dangling comment2

                # root key values end dangling comment3
                # root key values end dangling comment4

                # table a header leading comment
                [a]  # table a header trailing comment
                # table a key values begin dangling comment1
                # table a key values begin dangling comment2

                # table a key values begin dangling comment3
                # table a key values begin dangling comment4

                # key_a leading comment1
                key_a = "a"  # key_a trailing comment1

                # table a key values end dangling comment1
                # table a key values end dangling comment2

                # table a key values end dangling comment3
                # table a key values end dangling comment4

                # table b header leading comment
                [b]  # table b header trailing comment
                # table b key values begin dangling comment1
                # table b key values begin dangling comment2

                # table b key values begin dangling comment3
                # table b key values begin dangling comment4

                # key_b leading comment1
                key_b = "b"  # key_b trailing comment1

                # table b key values end dangling comment1
                # table b key values end dangling comment2

                # table b key values end dangling comment3
                # table b key values end dangling comment4
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_comment_sort4(
                r#"
                #:schema ./schemas/x-tombi-table-keys-order.schema.json
                # root key values begin dangling comment1
                # root key values begin dangling comment2
                [b] # table b header trailing comment
                # table b key values begin dangling comment1
                # table b key values begin dangling comment2

                # table b key values begin dangling comment3
                # table b key values begin dangling comment4

                # key_b leading comment1
                key_b = "b" # key_b trailing comment1

                # table b key values end dangling comment1
                # table b key values end dangling comment2

                # table b key values end dangling comment3
                # table b key values end dangling comment4

                # table a header leading comment
                [a] # table a header trailing comment
                # table a key values begin dangling comment1
                # table a key values begin dangling comment2

                # table a key values begin dangling comment3
                # table a key values begin dangling comment4

                # key_a leading comment1
                key_a = "a" # key_a trailing comment1

                # table a key values end dangling comment1
                # table a key values end dangling comment2

                # table a key values end dangling comment3
                # table a key values end dangling comment4
                "#,
            ) -> Ok(
                r#"
                #:schema ./schemas/x-tombi-table-keys-order.schema.json
                # root key values begin dangling comment1
                # root key values begin dangling comment2

                # table a header leading comment
                [a]  # table a header trailing comment
                # table a key values begin dangling comment1
                # table a key values begin dangling comment2

                # table a key values begin dangling comment3
                # table a key values begin dangling comment4

                # key_a leading comment1
                key_a = "a"  # key_a trailing comment1

                # table a key values end dangling comment1
                # table a key values end dangling comment2

                # table a key values end dangling comment3
                # table a key values end dangling comment4

                [b]  # table b header trailing comment
                # table b key values begin dangling comment1
                # table b key values begin dangling comment2

                # table b key values begin dangling comment3
                # table b key values begin dangling comment4

                # key_b leading comment1
                key_b = "b"  # key_b trailing comment1

                # table b key values end dangling comment1
                # table b key values end dangling comment2

                # table b key values end dangling comment3
                # table b key values end dangling comment4
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_array_values_order_nested_groups_with_file_schema_keeps_order_for_schema_mismatch(
                r#"
                #:schema ./schemas/x-tombi-table-keys-order.schema.json

                [a.key]
                nested = [
                  "b",
                  "a",

                  "d",
                  "c",
                ]
                "#,
            ) -> Ok(
                r#"
                #:schema ./schemas/x-tombi-table-keys-order.schema.json

                [a.key]
                nested = [
                  "b",
                  "a",

                  "d",
                  "c",
                ]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_deprecated_key_in_any_of_inline_table(
                r#"
                #:schema ./schemas/deprecated-order-test.schema.json

                dependency = { default_features = false, features = ["b", "a"], version = "1" }
                "#,
            ) -> Ok(
                r#"
                #:schema ./schemas/deprecated-order-test.schema.json

                dependency = { version = "1", features = ["a", "b"], default_features = false }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_deprecated_one_of_value_keeps_table_keys_order(
                r#"
                #:schema ./schemas/deprecated-order-test.schema.json

                [package]
                license = { text = "MIT" }
                version = "1"
                name = "x"
                "#,
            ) -> Ok(
                r#"
                #:schema ./schemas/deprecated-order-test.schema.json

                [package]
                name = "x"
                version = "1"
                license = { text = "MIT" }
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_deprecated_values_in_one_of_array_groups(
                r#"
                #:schema ./schemas/deprecated-order-test.schema.json

                mixed = [2, "b", 1, "a"]
                "#,
            ) -> Ok(
                r#"
                #:schema ./schemas/deprecated-order-test.schema.json

                mixed = ["a", "b", 1, 2]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_deprecated_key_in_one_of_array_values_order_by(
                r#"
                #:schema ./schemas/deprecated-order-test.schema.json

                people = [{ name = "b", nick = "x" }, { name = "a" }]
                "#,
            ) -> Ok(
                r#"
                #:schema ./schemas/deprecated-order-test.schema.json

                people = [{ name = "a" }, { name = "b", nick = "x" }]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_deprecated_any_of_array(
                r#"
                #:schema ./schemas/deprecated-order-test.schema.json

                authors = ["b", "a"]
                "#,
            ) -> Ok(
                r#"
                #:schema ./schemas/deprecated-order-test.schema.json

                authors = ["a", "b"]
                "#
            )
        }

        test_format! {
            #[tokio::test]
            async fn test_deprecated_key_in_any_of_nested_array(
                r#"
                #:schema ./schemas/deprecated-order-test.schema.json

                rows = [[{ b = 1, old = 3, a = 2 }], "x"]
                "#,
            ) -> Ok(
                r#"
                #:schema ./schemas/deprecated-order-test.schema.json

                rows = [[{ a = 2, b = 1, old = 3 }], "x"]
                "#
            )
        }
    }
}

mod schema_format_rules {
    use tombi_formatter::{Formatter, test_format};

    test_format! {
        #[tokio::test]
        async fn test_schema_format_rules_disabled_keeps_schema_order_targets_unsorted(
            r#"
            [project]
            version = "0.1.0"
            name = "test-project"
            dependencies = ["tombi-cli>=0.0.0", "maturin>=1.5,<2.0"]
            description = "A test project"
            requires-python = ">=3.10"
            "#,
            ConfigText(
                r#"
                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false
                "#,
            ),
        ) -> Ok(
            r#"
            [project]
            version = "0.1.0"
            name = "test-project"
            dependencies = ["tombi-cli>=0.0.0", "maturin>=1.5,<2.0"]
            description = "A test project"
            requires-python = ">=3.10"
            "#
        )
    }
}

mod global_schema_format_rules {
    use tombi_formatter::{Formatter, test_format};

    test_format! {
        #[tokio::test]
        async fn test_global_schema_format_rules_disabled_keeps_schema_order_targets_unsorted(
            r#"
            [project]
            version = "0.1.0"
            name = "test-project"
            dependencies = ["tombi-cli>=0.0.0", "maturin>=1.5,<2.0"]
            description = "A test project"
            requires-python = ">=3.10"
            "#,
            ConfigText(
                r#"
                [schema.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]
                "#,
            ),
        ) -> Ok(
            r#"
            [project]
            version = "0.1.0"
            name = "test-project"
            dependencies = ["tombi-cli>=0.0.0", "maturin>=1.5,<2.0"]
            description = "A test project"
            requires-python = ">=3.10"
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn test_schemas_format_rules_take_precedence_over_global_format_rules(
            r#"
            [project]
            version = "0.1.0"
            name = "test-project"
            description = "A test project"
            requires-python = ">=3.10"
            "#,
            ConfigText(
                r#"
                [schema.format.rules]
                table-keys-order.enabled = false

                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]

                [schemas.format.rules]
                table-keys-order.enabled = true
                "#,
            ),
        ) -> Ok(
            r#"
            [project]
            name = "test-project"
            version = "0.1.0"
            description = "A test project"
            requires-python = ">=3.10"
            "#
        )
    }
}

mod schema_overrides {
    use tombi_formatter::{Formatter, test_format};

    test_format! {
        #[tokio::test]
        async fn test_schema_overrides_reenable_table_keys_order_for_matched_target(
            r#"
            [project]
            version = "0.1.0"
            name = "test-project"
            description = "A test project"
            requires-python = ">=3.10"
            "#,
            ConfigText(
                r#"
                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]
                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas.overrides]]
                targets = ["project"]
                format.rules.table-keys-order = "schema"

                [[schemas.overrides]]
                targets = ["dependency-groups.dev"]
                format.rules.array-values-order = "ascending"
                "#,
            ),
        ) -> Ok(
            r#"
            [project]
            name = "test-project"
            version = "0.1.0"
            description = "A test project"
            requires-python = ">=3.10"
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn test_schema_format_rules_disabled_can_be_overridden_by_matching_table_override(
            r#"
            [project]
            version = "0.1.0"
            name = "test-project"
            description = "A test project"
            requires-python = ">=3.10"
            "#,
            ConfigText(
                r#"
                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas.overrides]]
                targets = ["project"]
                format.rules.table-keys-order = "schema"

                [[schemas.overrides]]
                targets = ["dependency-groups.dev"]
                format.rules.array-values-order = "ascending"
                "#,
            ),
        ) -> Ok(
            r#"
            [project]
            name = "test-project"
            version = "0.1.0"
            description = "A test project"
            requires-python = ">=3.10"
            "#
        )
    }

    test_format! {
    #[tokio::test]
    async fn test_schema_overrides_reenable_array_values_order_for_matched_target(
        r#"
            [project]
            name = "tombi"
            version = "1.0.0"
            requires-python = ">=3.10"
            dependencies = []

            [dependency-groups]
            dev = [
              "ruff>=0.7.4",
              "pytest>=8.3.3",
            ]
            "#,
            ConfigText(
                r#"
                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]
                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas.overrides]]
                targets = ["project"]
                format.rules.table-keys-order = "schema"

                [[schemas.overrides]]
                targets = ["dependency-groups.dev"]
                format.rules.array-values-order = "ascending"
                "#
            ),
        ) -> Ok(
            r#"
            [project]
            name = "tombi"
            version = "1.0.0"
            requires-python = ">=3.10"
            dependencies = []

            [dependency-groups]
            dev = [
              "pytest>=8.3.3",
              "ruff>=0.7.4",
            ]
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn test_schema_format_rules_disabled_can_be_overridden_by_matching_array_override(
            r#"
            [project]
            name = "tombi"
            version = "1.0.0"
            requires-python = ">=3.10"
            dependencies = []

            [dependency-groups]
            dev = [
              "ruff>=0.7.4",
              "pytest>=8.3.3",
            ]
            "#,
            ConfigText(
                r#"
                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas.overrides]]
                targets = ["project"]
                format.rules.table-keys-order = "schema"

                [[schemas.overrides]]
                targets = ["dependency-groups.dev"]
                format.rules.array-values-order = "ascending"
                "#
            )
        ) -> Ok(
            r#"
            [project]
            name = "tombi"
            version = "1.0.0"
            requires-python = ">=3.10"
            dependencies = []

            [dependency-groups]
            dev = [
              "pytest>=8.3.3",
              "ruff>=0.7.4",
            ]
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn test_schema_overrides_disable_table_keys_order_for_matched_target(
            r#"
            [project]
            version = "0.1.0"
            name = "test-project"
            description = "A test project"
            requires-python = ">=3.10"
            "#,
            ConfigText(
                r#"
                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]

                [[schemas.overrides]]
                targets = ["project"]
                format.rules.table-keys-order.enabled = false
                "#,
            ),
        ) -> Ok(
            r#"
            [project]
            version = "0.1.0"
            name = "test-project"
            description = "A test project"
            requires-python = ">=3.10"
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn test_schema_overrides_reenable_without_explicit_order_uses_schema_default(
            r#"
            [project]
            version = "0.1.0"
            name = "test-project"
            description = "A test project"
            requires-python = ">=3.10"
            "#,
            ConfigText(
                r#"
                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas.overrides]]
                targets = ["project"]
                format.rules.table-keys-order.enabled = true
                "#,
            ),
        ) -> Ok(
            r#"
            [project]
            name = "test-project"
            version = "0.1.0"
            description = "A test project"
            requires-python = ">=3.10"
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn test_root_schema_override_applies_inside_subschema(
            r#"
            [tool.tombi.format.rules]
            trailing-comment-alignment = true
            key-value-equals-sign-alignment = true
            inline-table-brace-space-width = 0
            indent-table-key-value-pairs = true
            "#,
            ConfigText(
                r#"
                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas.overrides]]
                targets = ["tool.tombi.format.rules"]
                format.rules.table-keys-order = "ascending"

                [[schemas]]
                root = "tool.tombi"
                path = "tombi://www.schemastore.org/tombi.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false
                "#
            )
        ) -> Ok(
            r#"
            [tool.tombi.format.rules]
            indent-table-key-value-pairs = true
            inline-table-brace-space-width = 0
            key-value-equals-sign-alignment = true
            trailing-comment-alignment = true
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn test_subschema_override_applies_without_root_override(
            r#"
            [tool.tombi.format.rules]
            indent-table-key-value-pairs = true
            inline-table-brace-space-width = 0
            key-value-equals-sign-alignment = true
            trailing-comment-alignment = true
            "#,
            ConfigText(
                r#"
                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas]]
                root = "tool.tombi"
                path = "tombi://www.schemastore.org/tombi.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas.overrides]]
                targets = ["tool.tombi.format.rules"]
                format.rules.table-keys-order = "descending"
                "#
            )
        ) -> Ok(
            r#"
            [tool.tombi.format.rules]
            trailing-comment-alignment = true
            key-value-equals-sign-alignment = true
            inline-table-brace-space-width = 0
            indent-table-key-value-pairs = true
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn test_subschema_override_precedes_root_schema_override(
            r#"
            [tool.tombi.format.rules]
            trailing-comment-alignment = true
            key-value-equals-sign-alignment = true
            inline-table-brace-space-width = 0
            indent-table-key-value-pairs = true
            "#,
            ConfigText(
                r#"
                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas.overrides]]
                targets = ["tool.tombi.format.rules"]
                format.rules.table-keys-order = "ascending"

                [[schemas]]
                root = "tool.tombi"
                path = "tombi://www.schemastore.org/tombi.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas.overrides]]
                targets = ["tool.tombi.format.rules"]

                [schemas.overrides.format.rules]
                table-keys-order = "descending"
                "#,
            )
        ) -> Ok(
            r#"
            [tool.tombi.format.rules]
            trailing-comment-alignment = true
            key-value-equals-sign-alignment = true
            inline-table-brace-space-width = 0
            indent-table-key-value-pairs = true
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn test_root_array_override_applies_inside_subschema(
            r#"
            [[tool.tombi.schemas]]
            include = ["z.toml", "a.toml"]
            path = "tombi://www.schemastore.org/tombi.json"
            "#,
            ConfigText(
                r#"
                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas.overrides]]
                targets = ["tool.tombi.schemas[*].include"]
                format.rules.array-values-order = "ascending"

                [[schemas]]
                root = "tool.tombi"
                path = "tombi://www.schemastore.org/tombi.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false
                "#,
            ),
        ) -> Ok(
            r#"
            [[tool.tombi.schemas]]
            include = ["a.toml", "z.toml"]
            path = "tombi://www.schemastore.org/tombi.json"
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn test_subschema_array_override_applies_without_root_override(
            r#"
            [[tool.tombi.schemas]]
            include = ["a.toml", "z.toml"]
            path = "tombi://www.schemastore.org/tombi.json"
            "#,
            ConfigText(
                r#"
                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas]]
                root = "tool.tombi"
                path = "tombi://www.schemastore.org/tombi.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas.overrides]]
                targets = ["tool.tombi.schemas[*].include"]
                format.rules.array-values-order = "descending"
                "#,
            ),
        ) -> Ok(
            r#"
            [[tool.tombi.schemas]]
            include = ["z.toml", "a.toml"]
            path = "tombi://www.schemastore.org/tombi.json"
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn test_subschema_array_override_precedes_root_array_override(
            r#"
            [[tool.tombi.schemas]]
            include = ["z.toml", "a.toml"]
            path = "tombi://www.schemastore.org/tombi.json"
            "#,
            ConfigText(
                r#"
                [[schemas]]
                path = "tombi://www.schemastore.org/pyproject.json"
                include = ["*.toml"]

                [schemas.format.rules]
                array-values-order.enabled = false
                table-keys-order.enabled = false

                [[schemas.overrides]]
                targets = ["tool.tombi.schemas[*].include"]
                format.rules.array-values-order = "ascending"

                [[schemas]]
                root = "tool.tombi"
                path = "tombi://www.schemastore.org/tombi.json"
                include = ["*.toml"]
                format.rules.array-values-order.enabled = false
                format.rules.table-keys-order.enabled = false

                [[schemas.overrides]]
                targets = ["tool.tombi.schemas[*].include"]
                format.rules.array-values-order = "descending"
                "#,
            ),
        ) -> Ok(
            r#"
            [[tool.tombi.schemas]]
            include = ["z.toml", "a.toml"]
            path = "tombi://www.schemastore.org/tombi.json"
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn test_subschema_strict_is_used_for_array_order_branch_validation(
            r#"
            [section]
            items = [
              { name = "b", extra = true },
              { name = "a", extra = true },
            ]
            "#,
            ConfigText({
                let schema_path = tombi_test_lib::project_root_path()
                    .join("schemas")
                    .join("subschema-strict-order-test.schema.json");
                format!(
                    r#"
                [[schemas]]
                path = "{}"
                include = ["*.toml"]
                strict = true

                [[schemas]]
                root = "section"
                path = "{}"
                include = ["*.toml"]
                strict = false
                "#,
                    schema_path.display(),
                    schema_path.display(),
                )
            }),
        ) -> Ok(
            r#"
            [section]
            items = [
              { name = "a", extra = true },
              { name = "b", extra = true },
            ]
            "#
        )
    }
}
