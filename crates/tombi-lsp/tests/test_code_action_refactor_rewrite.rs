use std::{
    ffi::OsString,
    fs,
    path::PathBuf,
    str::FromStr,
    sync::{Mutex, MutexGuard, OnceLock},
};

use tempfile::TempDir;

fn test_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

struct TestCacheHome {
    _guard: MutexGuard<'static, ()>,
    previous_tombi: Option<OsString>,
    previous_xdg: Option<OsString>,
    _temp_dir: TempDir,
}

impl TestCacheHome {
    fn new() -> Self {
        let guard = test_lock()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let temp_dir = tempfile::tempdir().unwrap();
        let previous_tombi = std::env::var_os("TOMBI_CACHE_HOME");
        let previous_xdg = std::env::var_os("XDG_CACHE_HOME");
        unsafe {
            std::env::remove_var("TOMBI_CACHE_HOME");
            std::env::set_var("XDG_CACHE_HOME", temp_dir.path());
        }
        Self {
            _guard: guard,
            previous_tombi,
            previous_xdg,
            _temp_dir: temp_dir,
        }
    }
}

impl Drop for TestCacheHome {
    fn drop(&mut self) {
        unsafe {
            if let Some(previous) = &self.previous_tombi {
                std::env::set_var("TOMBI_CACHE_HOME", previous);
            } else {
                std::env::remove_var("TOMBI_CACHE_HOME");
            }

            if let Some(previous) = &self.previous_xdg {
                std::env::set_var("XDG_CACHE_HOME", previous);
            } else {
                std::env::remove_var("XDG_CACHE_HOME");
            }
        }
    }
}

async fn cached_remote_json_file_path(url: &str) -> PathBuf {
    let uri = tombi_uri::Uri::from_str(url).unwrap();
    tombi_cache::get_cache_file_path(&uri).await.unwrap()
}

async fn write_cached_response(url: &str, body: &str) {
    let cache_path = cached_remote_json_file_path(url).await;
    if let Some(parent) = cache_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&cache_path, body).unwrap();
}

#[derive(Clone)]
pub struct CachedResponseSpec {
    url: &'static str,
    body: &'static str,
}

impl CachedResponseSpec {
    pub const fn new(url: &'static str, body: &'static str) -> Self {
        Self { url, body }
    }
}

pub struct UseCacheResponses(pub Vec<CachedResponseSpec>);

/// Applies LSP edits, whose ranges all refer to the original text and count columns in UTF-16.
fn apply_edits(
    line_index: &tombi_text::LineIndex,
    edits: Vec<tower_lsp_server::gen_lsp_types::Edit>,
) -> String {
    use tombi_text::IntoLsp;

    let mut edits = edits
        .into_iter()
        .map(|edit| {
            let tower_lsp_server::gen_lsp_types::Edit::TextEdit(edit) = edit else {
                panic!("unsupported edit: {edit:?}");
            };
            let start: tombi_text::Offset = edit
                .range
                .start
                .into_lsp(line_index, tombi_text::EncodingKind::Utf16);
            let end: tombi_text::Offset = edit
                .range
                .end
                .into_lsp(line_index, tombi_text::EncodingKind::Utf16);
            (tombi_text::Span::new(start, end), edit.new_text)
        })
        .collect::<Vec<_>>();
    // The sort is stable, so insertions at the same position keep their order.
    edits.sort_by_key(|(span, _)| span.start);

    let text = line_index.text();
    let mut new_text = String::with_capacity(text.len());
    let mut last_end = tombi_text::Offset::new(0);
    for (span, replacement) in edits {
        assert!(last_end <= span.start, "edits must not overlap");
        new_text.push_str(&text[tombi_text::Span::new(last_end, span.start)]);
        new_text.push_str(&replacement);
        last_end = span.end;
    }
    new_text.push_str(&text[tombi_text::Span::new(last_end, tombi_text::Offset::of(text))]);
    new_text
}

mod refactor_rewrite {
    mod common {
        use tombi_lsp::code_action::CodeActionRefactorRewriteName;

        use crate::test_code_action_refactor_rewrite;

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_inline_table(
                r#"
                foo.bar█ = 1
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToInlineTable),
            ) -> Ok(Some(
                r#"
                foo = { bar = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_inline_table_with_comment(
                r#"
                foo.bar█ = 1 # comment
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToInlineTable),
            ) -> Ok(Some(
                r#"
                foo = { bar = 1 } # comment
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn nested_dotted_keys_to_inline_table_with_comment(
                r#"
                foo.bar█.baz = 1 # comment
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToInlineTable),
            ) -> Ok(Some(
                r#"
                foo = { bar.baz = 1 } # comment
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn quoted_dotted_key_to_inline_table(
                r#"
                "ruamel.yaml".version█ = "0.18"
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToInlineTable),
            ) -> Ok(Some(
                r#"
                "ruamel.yaml" = { version = "0.18" }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_quoted_child_key_to_inline_table(
                r#"
                project."my key"█ = 1
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToInlineTable),
            ) -> Ok(Some(
                r#"
                project = { "my key" = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn non_ascii_dotted_keys_to_inline_table(
                r#"
                "日本 語"."キー 😀"█ = "値"
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToInlineTable),
            ) -> Ok(Some(
                r#"
                "日本 語" = { "キー 😀" = "値" }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn non_ascii_inline_table_to_dotted_keys(
                r#"
                "日本 語" = { "キー 😀" = █"値" } # コメント
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToDottedKeys),
            ) -> Ok(Some(
                r#"
                "日本 語"."キー 😀" = "値" # コメント
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_of_several_key_values_to_inline_table(
                r#"
                a.b█.c = 1
                a.b.d = 2
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToInlineTable),
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_of_several_dotted_keys_to_dotted_keys(
                r#"
                foo = { bar█.baz = 1, bar.qux = 2 }
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_dotted_keys(
                r#"
                foo = { bar = █1 }
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToDottedKeys),
            ) -> Ok(Some(
                r#"
                foo.bar = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_dotted_keys_with_comment(
                r#"
                foo = { bar = █1 } # comment
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToDottedKeys),
            ) -> Ok(Some(
                r#"
                foo.bar = 1 # comment
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn nested_inline_table_to_dotted_keys_with_comment(
                r#"
                foo = { bar█.baz = 1 } # comment
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToDottedKeys),
            ) -> Ok(Some(
                r#"
                foo.bar.baz = 1 # comment
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_array_to_dotted_keys_with_comment(
                r#"
                foo = { bar = █[1, 2, 3] } # comment
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToDottedKeys),
            ) -> Ok(Some(
                r#"
                foo.bar = [1, 2, 3] # comment
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_multiline_array_to_dotted_keys_with_comment(
                r#"
                foo = { bar = █[
                1,
                2,
                3,
                ] } # comment
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToDottedKeys),
            ) -> Ok(Some(
                r#"
                foo.bar = [
                1,
                2,
                3,
                ] # comment
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_has_other_keys(
                r#"
                foo = { bar = █1, baz = 2 }
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_has_other_keys_with_comment(
                r#"
                foo = { bar = █1, baz = 2 } # comment
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table(
                r#"
                [dependencies]
                serde█ = { version = "1.0", features = ["derive"] }
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                [dependencies]
                [dependencies.serde]
                version = "1.0"
                features = ["derive"]
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_moves_after_other_key_values(
                r#"
                [dependencies]
                anyhow = "1.0"
                # serde
                serde█ = { version = "1.0" } # comment
                tokio = "1"

                [dev-dependencies]
                rstest = "0.1"
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                [dependencies]
                anyhow = "1.0"
                tokio = "1"

                # serde
                [dependencies.serde] # comment
                version = "1.0"

                [dev-dependencies]
                rstest = "0.1"
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_removes_key_value_group(
                r#"
                [dependencies]
                anyhow = "1.0"

                serde█ = { version = "1.0" }

                tokio = "1"
                [dev-dependencies]
                rstest = "0.1"
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                [dependencies]
                anyhow = "1.0"

                tokio = "1"

                [dependencies.serde]
                version = "1.0"

                [dev-dependencies]
                rstest = "0.1"
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_before_header_without_blank_line(
                r#"
                [dependencies]
                serde█ = { version = "1.0" }
                [dev-dependencies]
                rstest = "0.1"
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                [dependencies]
                [dependencies.serde]
                version = "1.0"

                [dev-dependencies]
                rstest = "0.1"
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_in_root(
                r#"
                name = "tombi"
                foo█ = { bar = 1 }

                [baz]
                qux = 2
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                name = "tombi"

                [foo]
                bar = 1

                [baz]
                qux = 2
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_in_array_of_tables(
                r#"
                [[bin]]
                name = "tombi"
                foo█ = { bar = 1 }
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                [[bin]]
                name = "tombi"

                [bin.foo]
                bar = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_table_on_last_key(
                r#"
                a.b█ = { c = 1 }
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToTable),
            ) -> Ok(Some(
                r#"
                [a.b]
                c = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_table(
                r#"
                a█.b = { c = 1 }
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToTable),
            ) -> Ok(Some(
                r#"
                [a]
                b = { c = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_table_of_value(
                r#"
                a█.b = 1
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToTable),
            ) -> Ok(Some(
                r#"
                [a]
                b = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_on_last_key_of_value(
                r#"
                a.b█ = 1
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_table_nested_of_value(
                r#"
                [extensions]
                "tombi-toml/pyproject" = {
                  lsp = {
                    hover = {
                      dependency-detail█.enabled = true,
                    },
                  }
                }
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToTable),
            ) -> Ok(Some(
                r#"
                [extensions]
                [extensions."tombi-toml/pyproject".lsp.hover.dependency-detail]
                enabled = true
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_table_with_sibling(
                r#"
                a█.b = { c = 1 }
                a.d = 2
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToTable),
            ) -> Ok(Some(
                r#"
                [a]
                b = { c = 1 }
                d = 2
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_table_with_comments(
                r#"
                # comment 1
                a█.b = { c = 1 } # trailing 1
                # comment 2
                a.d = 2
                x = 3
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToTable),
            ) -> Ok(Some(
                r#"
                x = 3

                [a]
                # comment 1
                b = { c = 1 } # trailing 1
                # comment 2
                d = 2
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_on_dotted_key_prefix_with_dangling_comment(
                r#"
                a█.b = 1

                # dangling

                a.d = 2
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_on_dotted_key_prefix_in_another_group(
                r#"
                a█.b = 1

                a.d = 2
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_table_in_table(
                r#"
                [tool]
                name = "x"
                ruff█.line-length = 88
                other = 1
                ruff.select = ["E"]

                [build]
                k = 1
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToTable),
            ) -> Ok(Some(
                r#"
                [tool]
                name = "x"
                other = 1

                [tool.ruff]
                line-length = 88
                select = ["E"]

                [build]
                k = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_table_in_array_of_tables(
                r#"
                [[bin]]
                a█.b = 1
                name = "x"
                a.c = 2
                [[bin]]
                name = "y"
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToTable),
            ) -> Ok(Some(
                r#"
                [[bin]]
                name = "x"

                [bin.a]
                b = 1
                c = 2

                [[bin]]
                name = "y"
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_table_with_other_prefix(
                r#"
                a█.b.c = 1
                a.b.d = 2
                a.e = 3
                ab.f = 4
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToTable),
            ) -> Ok(Some(
                r#"
                ab.f = 4

                [a]
                b.c = 1
                b.d = 2
                e = 3
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_on_inner_key_value(
                r#"
                [dependencies]
                serde = { version = "1.0", features█ = ["derive"] }
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_on_value(
                r#"
                [dependencies]
                serde = █{ version = "1.0" }
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_on_outer_key(
                r#"
                [extensions]
                "tombi-toml/cargo"█ = { lsp = { inlay-hint = { enabled = true } } }
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                [extensions]
                [extensions."tombi-toml/cargo"]
                lsp = { inlay-hint = { enabled = true } }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_on_nested_key(
                r#"
                [extensions]
                "tombi-toml/cargo" = { lsp = { inlay-hint█ = { enabled = true } } }
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                [extensions]
                [extensions."tombi-toml/cargo".lsp.inlay-hint]
                enabled = true
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_on_nested_key_with_comments(
                r#"
                [extensions]
                # comment
                "tombi-toml/cargo" = { lsp = { inlay-hint█ = { enabled = true } } } # trailing
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                [extensions]
                # comment
                [extensions."tombi-toml/cargo".lsp.inlay-hint] # trailing
                enabled = true
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_on_nested_key_with_sibling(
                r#"
                [extensions]
                "tombi-toml/cargo" = { lsp = { inlay-hint█ = { enabled = true }, hover = { enabled = false } } }
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_table_nested(
                r#"
                a = { b = { c█.d = 1 } }
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToTable),
            ) -> Ok(Some(
                r#"
                [a.b.c]
                d = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_in_array(
                r#"
                a = [{ b█ = { c = 1 } }]
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_at_start_of_document(
                r#"
                [a.b█]
                x = 1

                [a]
                y = 2
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [a]
                y = 2

                b = { x = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_dotted_keys_on_first_header_key(
                r#"
                [a█.b]
                x = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToDottedKeys),
            ) -> Ok(Some(
                r#"
                a.b = { x = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_dotted_keys_on_middle_header_key(
                r#"
                [a]
                k = 1

                [a.b█.c]
                x = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToDottedKeys),
            ) -> Ok(Some(
                r#"
                [a]
                k = 1

                b.c = { x = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_without_parent_header(
                r#"
                [tool.ruff█]
                line-length = 88
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [tool]
                ruff = { line-length = 88 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_without_parent_header_with_comments(
                r#"
                [project]
                name = "x"

                # ruff
                [tool.ruff█] # trailing
                line-length = 88

                [tool.black]
                line-length = 88
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [project]
                name = "x"

                # ruff
                [tool]
                ruff = { line-length = 88 } # trailing

                [tool.black]
                line-length = 88
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_dotted_keys_without_parent_header_defined_by_dotted_keys(
                r#"
                tool.x = 1

                [tool.ruff█]
                line-length = 88
                "#,
                Select(CodeActionRefactorRewriteName::TableToDottedKeys),
            ) -> Ok(Some(
                r#"
                tool.x = 1

                tool.ruff = { line-length = 88 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_dotted_keys_without_parent_header_defined_by_dotted_keys_in_table(
                r#"
                [a]
                b.x = 1

                [a.b.c█]
                y = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToDottedKeys),
            ) -> Ok(Some(
                r#"
                [a]
                b.x = 1

                b.c = { y = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_without_parent_header_in_array_of_tables(
                r#"
                [[a]]
                [a.b.c█]
                y = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [[a]]
                [a.b]
                c = { y = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_on_header_prefix(
                r#"
                [dependencies]
                anyhow = "1.0"

                [dependencies█.serde]
                version = "1.0"
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_on_body(
                r#"
                [dependencies]
                anyhow = "1.0"

                [dependencies.serde]
                version█ = "1.0"
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table(
                r#"
                [dependencies]
                anyhow = "1.0"

                [dependencies.serde█]
                version = "1.0"
                features = ["derive"]

                [dev-dependencies]
                rstest = "0.1"
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [dependencies]
                anyhow = "1.0"

                serde = { version = "1.0", features = ["derive"] }

                [dev-dependencies]
                rstest = "0.1"
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_at_end_of_document(
                r#"
                [dependencies]
                anyhow = "1.0"

                # serde
                [dependencies.█serde] # comment
                version = "1.0"
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [dependencies]
                anyhow = "1.0"

                # serde
                serde = { version = "1.0" } # comment
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_into_parent_before_other_header(
                r#"
                [dependencies]
                anyhow = "1.0"
                [dev-dependencies]
                rstest = "0.1"

                [dependencies.serde█]
                version = "1.0"
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [dependencies]
                anyhow = "1.0"

                serde = { version = "1.0" }

                [dev-dependencies]
                rstest = "0.1"
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_round_trip(
                r#"
                [dependencies]
                [dependencies.serde█]
                version = "1.0"
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [dependencies]
                serde = { version = "1.0" }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_into_root(
                r#"
                name = "tombi"

                [foo█]
                bar = 1

                [baz]
                qux = 2
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                name = "tombi"

                foo = { bar = 1 }

                [baz]
                qux = 2
            "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_into_empty_root(
                r#"
                [baz]
                qux = 2

                [foo█]
                bar = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                foo = { bar = 1 }

                [baz]
                qux = 2
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_dotted_keys_with_implicit_parent(
                r#"
                [tool█.ruff]
                line-length = 88
                "#,
                Select(CodeActionRefactorRewriteName::TableToDottedKeys),
            ) -> Ok(Some(
                r#"
                tool.ruff = { line-length = 88 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_in_array_of_tables(
                r#"
                [[bin]]
                name = "a"

                [[bin]]
                name = "b"

                [bin.foo█]
                bar = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [[bin]]
                name = "a"

                [[bin]]
                name = "b"

                foo = { bar = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_with_sub_table(
                r#"
                [foo█]
                bar = 1

                [foo.baz]
                qux = 2
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_with_preceding_sub_table(
                r#"
                [a.b.c]
                x = 1

                [a.b█]
                y = 2
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_with_preceding_sub_array_of_tables(
                r#"
                [[a.b.c]]
                x = 1

                [a.b█]
                y = 2
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_with_distant_sub_table(
                r#"
                [a█]
                k = 1

                [c]
                z = 1

                [a.b]
                x = 1
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_dotted_keys_in_last_array_of_tables_element(
                r#"
                [[a]]
                [a.b]
                k = 1

                [[a]]
                [a.b█.c]
                y = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToDottedKeys),
            ) -> Ok(Some(
                r#"
                [[a]]
                [a.b]
                k = 1

                [[a]]
                b.c = { y = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_ignores_sub_table_of_other_element(
                r#"
                [[a]]
                [a.b█]
                k = 1

                [[a]]
                [a.b.c]
                y = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [[a]]
                b = { k = 1 }

                [[a]]
                [a.b.c]
                y = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_after_schema_comment(
                r#"
                #:schema ./schema.json

                [foo█]
                bar = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                #:schema ./schema.json

                foo = { bar = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_with_document_directive(
                r#"
                #:schema ./schema.json
                foo█ = { bar = 1 }
                name = "tombi"
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_with_document_directive(
                r#"
                #:schema ./schema.json
                [a.b█]
                x = 1

                [a]
                y = 2
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_before_document_directive(
                r#"
                #:schema ./schema.json
                [x]
                k = 1

                [foo█]
                bar = 1
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_dotted_keys_ignores_array_of_tables_of_other_element(
                r#"
                [[a]]
                [a.b█.c]
                y = 1

                [[a]]
                [[a.b]]
                x = 2
                "#,
                Select(CodeActionRefactorRewriteName::TableToDottedKeys),
            ) -> Ok(Some(
                r#"
                [[a]]
                b.c = { y = 1 }

                [[a]]
                [[a.b]]
                x = 2
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_with_parse_error(
                r#"
                [foo█]
                bar = 1

                [baz
                "#,
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_with_inner_comment(
                r#"
                [foo█]
                # comment
                bar = 1
                "#,
            ) -> Ok(None);
        }
    }

    mod table_inline_table_edge_cases {
        use tombi_lsp::code_action::CodeActionRefactorRewriteName;

        use crate::test_code_action_refactor_rewrite;

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_second_array_element_parent(
                r#"
                [[a]]
                [a.b]
                q = 1
                [[a]]
                [a.c█]
                z = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [[a]]
                [a.b]
                q = 1
                [[a]]
                c = { z = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_last_array_element_for_later_sub_table(
                r#"
                [[a]]
                x = 1

                [[a]]
                y = 1

                [a.b█]
                z = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [[a]]
                x = 1

                [[a]]
                y = 1

                b = { z = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_dotted_keys_dotted_parent_in_array_element(
                r#"
                [[arr]]
                tool.x = 1

                [arr.tool.ruff█]
                y = 2
                "#,
                Select(CodeActionRefactorRewriteName::TableToDottedKeys),
            ) -> Ok(Some(
                r#"
                [[arr]]
                tool.x = 1

                tool.ruff = { y = 2 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_dotted_parent_in_other_element_only(
                r#"
                [[arr]]
                tool.x = 1

                [[arr]]
                [arr.tool.ruff█]
                y = 2
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [[arr]]
                tool.x = 1

                [[arr]]
                [arr.tool]
                ruff = { y = 2 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_dotted_keys_dotted_parent_in_first_element(
                r#"
                [[arr]]
                tool.x = 1
                [arr.tool.ruff█]
                y = 1

                [[arr]]
                tool.y = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToDottedKeys),
            ) -> Ok(Some(
                r#"
                [[arr]]
                tool.x = 1

                tool.ruff = { y = 1 }

                [[arr]]
                tool.y = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_parent_declared_later(
                r#"
                [tool.ruff█]
                y = 2

                [tool]
                x = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [tool]
                x = 1

                ruff = { y = 2 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_in_place_with_earlier_sibling(
                r#"
                [tool.x]
                a = 1

                [tool.ruff█]
                y = 2
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [tool.x]
                a = 1

                [tool]
                ruff = { y = 2 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_dotted_keys_in_place_with_later_sibling_sub_table(
                r#"
                [a.b█.c]
                x = 1

                [a.b.d]
                y = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToDottedKeys),
            ) -> Ok(Some(
                r#"
                [a]
                b.c = { x = 1 }

                [a.b.d]
                y = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_dotted_keys_first_key_with_dotted_sibling_table(
                r#"
                [a█.b.c]
                x = 1

                [a.b.d]
                y = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToDottedKeys),
            ) -> Ok(Some(
                r#"
                a.b.c = { x = 1 }

                [a.b.d]
                y = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_dotted_keys_parent_defined_by_dotted_keys(
                r#"
                [a]
                b.c = 1

                [a.b.d█]
                x = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToDottedKeys),
            ) -> Ok(Some(
                r#"
                [a]
                b.c = 1

                b.d = { x = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_multiline_values(
                r#"
                [t█]
                a = [
                  1,
                  2,
                ]
                b = """
                x # y
                """
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                t = { a = [
                  1,
                  2,
                ], b = """
                x # y
                """ }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_keeps_next_header_leading_comment(
                r#"
                [a█]
                x = 1

                # about b
                [b]
                y = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                a = { x = 1 }

                # about b
                [b]
                y = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_after_dangling_comment(
                r#"
                [p]
                q = 1
                # dangling

                [p.a█]
                x = 1
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [p]
                q = 1
                # dangling

                a = { x = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn table_to_inline_table_after_dangling_comment_group(
                r#"
                [p]
                q = 1

                # dangling

                [p.a█]
                x = 1

                [r]
                "#,
                Select(CodeActionRefactorRewriteName::TableToInlineTable),
            ) -> Ok(Some(
                r#"
                [p]
                q = 1

                # dangling

                a = { x = 1 }

                [r]
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_after_dangling_comment(
                r#"
                [t]
                b = 2
                a█ = { x = 1 }

                # dangling

                [u]
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                [t]
                b = 2

                # dangling

                [t.a]
                x = 1

                [u]
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_table_gathers_keys_equal_by_content(
                r#"
                'a█'.b = 1
                "a".c = 2
                a.d = 3
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToTable),
            ) -> Ok(Some(
                r#"
                ['a']
                b = 1
                c = 2
                d = 3
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_table_gather_in_middle_of_group(
                r#"
                x = 0
                a█.b = 1
                a.c = 2
                y = 3
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToTable),
            ) -> Ok(Some(
                r#"
                x = 0
                y = 3

                [a]
                b = 1
                c = 2
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_table_gather_with_comments_and_following_header(
                r#"
                [t]
                a█.b = 1 # one
                # lead
                a.c = { d = 1 } # two
                x = 1
                [u]
                z = 1
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToTable),
            ) -> Ok(Some(
                r#"
                [t]
                x = 1

                [t.a]
                b = 1 # one
                # lead
                c = { d = 1 } # two

                [u]
                z = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_array_element_with_later_sub_table(
                r#"
                [[a]]
                x█ = { y = 1 }

                [a.z]
                w = 1
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                [[a]]
                [a.x]
                y = 1

                [a.z]
                w = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_nested_single_with_dotted_sibling(
                r#"
                [t]
                a.b = { c█ = { d = 1 } }
                a.z = 1
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                [t]
                a.z = 1

                [t.a.b.c]
                d = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn dotted_keys_to_table_nested_non_last_key(
                r#"
                a = { b█.c = { d = 1 } }
                "#,
                Select(CodeActionRefactorRewriteName::DottedKeysToTable),
            ) -> Ok(Some(
                r#"
                [a.b]
                c = { d = 1 }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_outer_comments_to_header(
                r#"
                # lead
                a = { b█ = { c = 1 } } # trail
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                # lead
                [a.b] # trail
                c = 1
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_empty(
                r#"
                [t]
                a█ = {}
                b = 1
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                [t]
                b = 1

                [t.a]
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn inline_table_to_table_string_with_hash(
                r#"
                a█ = { x = "a # not comment", y = 'a#b' } # real
                "#,
                Select(CodeActionRefactorRewriteName::InlineTableToTable),
            ) -> Ok(Some(
                r#"
                [a] # real
                x = "a # not comment"
                y = 'a#b'
                "#
            ));
        }
    }

    mod cargo_toml {
        use tombi_extension_cargo::CodeActionRefactorRewriteName;
        use tombi_test_lib::project_root_path;

        use crate::{CachedResponseSpec, UseCacheResponses, test_code_action_refactor_rewrite};

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_package_version(
                r#"
                [package]
                version█ = "1.0"
                "#,
                Select(CodeActionRefactorRewriteName::InheritFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [package]
                version.workspace = true
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_package_version_workspace(
                r#"
                [package]
                version.workspace█ = true
                "#,
                Select(CodeActionRefactorRewriteName::InheritFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_dependencies_serde_dotted_version(
                r#"
                [dependencies]
                serde.version█ = "1.0"
                "#,
                Select(CodeActionRefactorRewriteName::InheritDependencyFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [dependencies]
                serde.workspace = true
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_dependencies_serde_dotted_version_with_comment(
                r#"
                [dependencies]
                serde.version█ = "1.0" # comment
                "#,
                Select(CodeActionRefactorRewriteName::InheritDependencyFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [dependencies]
                serde.workspace = true # comment
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_dependencies_serde_inline_table_version(
                r#"
                [dependencies]
                serde = { version█ = "1.0" }
                "#,
                Select(CodeActionRefactorRewriteName::InheritDependencyFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [dependencies]
                serde = { workspace = true }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_dependencies_serde_inline_table_version_with_comment(
                r#"
                [dependencies]
                serde = { version█ = "1.0" } # comment
                "#,
                Select(CodeActionRefactorRewriteName::InheritDependencyFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [dependencies]
                serde = { workspace = true } # comment
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_dependencies_serde_inline_table_version_with_other_keys(
                r#"
                [dependencies]
                serde = { version█ = "1.0", features = ["derive"] }
                "#,
                Select(CodeActionRefactorRewriteName::InheritDependencyFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [dependencies]
                serde = { workspace = true, features = ["derive"] }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_dependencies_serde_inline_table_version_with_other_keys_and_comment(
                r#"
                [dependencies]
                serde = { version█ = "1.0", features = ["derive"] } # comment
                "#,
                Select(CodeActionRefactorRewriteName::InheritDependencyFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [dependencies]
                serde = { workspace = true, features = ["derive"] } # comment
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_dependencies_serde_dotted_keys_workspace(
                r#"
                [dependencies]
                serde.workspace█ = true
                "#,
                Select(CodeActionRefactorRewriteName::InheritDependencyFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_dependencies_serde_inline_table_workspace(
                r#"
                [dependencies]
                serde = { workspace█ = true }
                "#,
                Select(CodeActionRefactorRewriteName::InheritDependencyFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_dependencies_serde_table_version(
                r#"
                [dependencies.serde]
                version█ = "1.0"
                "#,
                Select(CodeActionRefactorRewriteName::InheritDependencyFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [dependencies.serde]
                workspace = true
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_dependencies_serde_table_version_with_other_keys(
                r#"
                [dependencies.serde]
                version█ = "1.0"
                default-features = false
                "#,
                Select(CodeActionRefactorRewriteName::InheritDependencyFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [dependencies.serde]
                workspace = true
                default-features = false
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_dependencies_serde_table_version_into_table(
                r#"
                [dependencies]
                serde█ = "1.0"
                "#,
                Select(CodeActionRefactorRewriteName::ConvertDependencyToTableFormat),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [dependencies]
                serde = { version = "1.0" }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_dependencies_serde_table_version_into_table_with_comment(
                r#"
                [dependencies]
                serde█ = "1.0" # comment
                "#,
                Select(CodeActionRefactorRewriteName::ConvertDependencyToTableFormat),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [dependencies]
                serde = { version = "1.0" } # comment
                "#
            ));
        }

        // Tests for platform specific dependencies (Issue #1192)
        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_target_dependencies_convert_to_table_format(
                r#"
                [target.'cfg(not(target_arch = "wasm32"))'.dependencies]
                egui-winit█ = "0.33.0"
                "#,
                Select(CodeActionRefactorRewriteName::ConvertDependencyToTableFormat),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [target.'cfg(not(target_arch = "wasm32"))'.dependencies]
                egui-winit = { version = "0.33.0" }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_target_dependencies_inherit_from_workspace(
                r#"
                [target.'cfg(unix)'.dependencies]
                serde█ = "1.0"
                "#,
                Select(CodeActionRefactorRewriteName::InheritDependencyFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [target.'cfg(unix)'.dependencies]
                serde.workspace = true
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_target_dependencies_inline_table_inherit_from_workspace(
                r#"
                [target.'cfg(unix)'.dependencies]
                serde = { version█ = "1.0" }
                "#,
                Select(CodeActionRefactorRewriteName::InheritDependencyFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [target.'cfg(unix)'.dependencies]
                serde = { workspace = true }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_target_dependencies_inline_table_with_features(
                r#"
                [target.'cfg(unix)'.dependencies]
                serde = { version█ = "1.0", features = ["derive"] }
                "#,
                Select(CodeActionRefactorRewriteName::InheritDependencyFromWorkspace),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [target.'cfg(unix)'.dependencies]
                serde = { workspace = true, features = ["derive"] }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_target_dev_dependencies_convert_to_table_format(
                r#"
                [target.'cfg(target_os = "linux")'.dev-dependencies]
                tokio█ = "1.0"
                "#,
                Select(CodeActionRefactorRewriteName::ConvertDependencyToTableFormat),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [target.'cfg(target_os = "linux")'.dev-dependencies]
                tokio = { version = "1.0" }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_target_build_dependencies_convert_to_table_format(
                r#"
                [target.'cfg(windows)'.build-dependencies]
                cc█ = "1.0"
                "#,
                Select(CodeActionRefactorRewriteName::ConvertDependencyToTableFormat),
                project_root_path().join("crates/subcrate/Cargo.toml"),
            ) -> Ok(Some(
                r#"
                [target.'cfg(windows)'.build-dependencies]
                cc = { version = "1.0" }
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_dependencies_update_to_latest_version(
                r#"
                [dependencies]
                serde = "1.0█"
                "#,
                project_root_path().join("crates/subcrate/Cargo.toml"),
                Select(CodeActionRefactorRewriteName::UpdateDependencyToLatestVersion),
                tombi_lsp::backend::Options {
                    offline: Some(true),
                    cache: tombi_cache::Options {
                        no_cache: Some(false),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                UseCacheResponses(vec![CachedResponseSpec::new(
                    "https://crates.io/api/v1/crates/serde",
                    r#"{
                        "crate": {
                            "max_version": "1.0.228"
                        }
                    }"#,
                )]),
            ) -> Ok(Some(
                r#"
                [dependencies]
                serde = "1.0.228"
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn cargo_toml_dependencies_inline_table_update_to_latest_version(
                r#"
                [dependencies]
                serde = { version = "1.0█", features = ["derive"] }
                "#,
                Select(CodeActionRefactorRewriteName::UpdateDependencyToLatestVersion),
                project_root_path().join("crates/subcrate/Cargo.toml"),
                tombi_lsp::backend::Options {
                    offline: Some(true),
                    cache: tombi_cache::Options {
                        no_cache: Some(false),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                UseCacheResponses(vec![CachedResponseSpec::new(
                    "https://crates.io/api/v1/crates/serde",
                    r#"{
                        "crate": {
                            "max_version": "1.0.228"
                        }
                    }"#,
                )]),
            ) -> Ok(Some(
                r#"
                [dependencies]
                serde = { version = "1.0.228", features = ["derive"] }
                "#
            ));
        }
    }

    mod pyproject_toml {
        use tombi_extension_pyproject::CodeActionRefactorRewriteName;
        use tombi_test_lib::project_root_path;

        use crate::{CachedResponseSpec, UseCacheResponses, test_code_action_refactor_rewrite};

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn pyproject_build_system_does_not_use_workspace_dependency(
                r#"
                [project]
                name = "app3"
                version = "0.1.0"

                [build-system]
                requires = ["pydantic█>=2,<3"]
                build-backend = "pydantic"
                "#,
                Select(CodeActionRefactorRewriteName::UseWorkspaceDependency),
                project_root_path().join("crates/tombi-lsp/tests/fixtures/pyproject_workspace/members/app3/pyproject.toml"),
                tombi_lsp::backend::Options {
                    offline: Some(true),
                    cache: tombi_cache::Options {
                        no_cache: Some(false),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                UseCacheResponses(vec![CachedResponseSpec::new(
                    "https://pypi.org/pypi/pydantic/json",
                    r#"{ "info": { "version": "2.12.0" } }"#,
                )]),
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn pyproject_build_system_does_not_add_workspace_dependency(
                r#"
                [project]
                name = "app3"
                version = "0.1.0"

                [build-system]
                requires = ["hatchling█>=1,<2"]
                build-backend = "hatchling.build"
                "#,
                project_root_path().join("crates/tombi-lsp/tests/fixtures/pyproject_workspace/members/app3/pyproject.toml"),
                tombi_lsp::backend::Options {
                    offline: Some(true),
                    ..Default::default()
                },
            ) -> Ok(None);
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn pyproject_dependencies_update_to_latest_version(
                r#"
                [project]
                dependencies = ["requests█>=2.0; python_version < '3.13'"]
                "#,
                Select(CodeActionRefactorRewriteName::UpdateDependencyToLatestVersion),
                project_root_path().join("pyproject.toml"),
                tombi_lsp::backend::Options {
                    offline: Some(true),
                    cache: tombi_cache::Options {
                        no_cache: Some(false),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                UseCacheResponses(vec![CachedResponseSpec::new(
                    "https://pypi.org/pypi/requests/json",
                    r#"{
                        "info": {
                            "version": "2.33.1"
                        }
                    }"#,
                )]),
            ) -> Ok(Some(
                r#"
                [project]
                dependencies = ["requests==2.33.1; python_version < '3.13'"]
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn pyproject_dependencies_update_to_latest_version_noop(
                r#"
                [project]
                dependencies = ["requests█==2.33.1; python_version < '3.13'"]
                "#,
                Select(CodeActionRefactorRewriteName::UpdateDependencyToLatestVersion),
                project_root_path().join("pyproject.toml"),
                tombi_lsp::backend::Options {
                    offline: Some(true),
                    cache: tombi_cache::Options {
                        no_cache: Some(false),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                UseCacheResponses(vec![CachedResponseSpec::new(
                    "https://pypi.org/pypi/requests/json",
                    r#"{
                        "info": {
                            "version": "2.33.1"
                        }
                    }"#,
                )]),
            ) -> Ok(Some(
                r#"
                [project]
                dependencies = ["requests==2.33.1; python_version < '3.13'"]
                "#
            ));
        }

        test_code_action_refactor_rewrite! {
            #[tokio::test]
            async fn pyproject_workspace_root_updates_dependency_to_latest_version(
                r#"
                [tool.uv.workspace]
                members = ["member1"]

                [project]
                dependencies = ["requests█>=2.0"]
                "#,
                Select(CodeActionRefactorRewriteName::UpdateDependencyToLatestVersion),
                project_root_path().join("pyproject.toml"),
                tombi_lsp::backend::Options {
                    offline: Some(true),
                    cache: tombi_cache::Options {
                        no_cache: Some(false),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                UseCacheResponses(vec![CachedResponseSpec::new(
                    "https://pypi.org/pypi/requests/json",
                    r#"{
                        "info": {
                            "version": "2.33.1"
                        }
                    }"#,
                )]),
            ) -> Ok(Some(
                r#"
                [tool.uv.workspace]
                members = ["member1"]

                [project]
                dependencies = ["requests==2.33.1"]
                "#
            ));
        }
    }

    #[macro_export]
    macro_rules! test_code_action_refactor_rewrite {
        (
            #[tokio::test]
            async fn $name:ident($source:expr $(, $arg:expr )* $(,)?) -> Ok(source);
        ) => {
            test_code_action_refactor_rewrite! {
                #[tokio::test]
                async fn $name($source $(, $arg)*) -> Ok($source);
            }
        };

        (
            #[tokio::test]
            async fn $name:ident($source:expr $(, $arg:expr )* $(,)?) -> Ok($expected:expr);
        ) => {
            #[tokio::test]
            async fn $name() -> Result<(), Box<dyn std::error::Error>> {
                use itertools::Itertools;
                use tombi_lsp::Backend;
                use tombi_lsp::handler::handle_code_action;
                use tombi_lsp::handler::handle_did_open;
                use tombi_text::IntoLsp;
                use tower_lsp_server::LspService;
                use tower_lsp_server::gen_lsp_types::{CodeActionParams, TextDocumentIdentifier, Uri};
                use tower_lsp_server::gen_lsp_types::{DidOpenTextDocumentParams, TextDocumentItem};

                tombi_test_lib::init_log();

                #[allow(unused)]
                #[derive(Default)]
                pub struct TestArgs {
                    select: Option<String>,
                    toml_file_path: Option<std::path::PathBuf>,
                    backend_options: tombi_lsp::backend::Options,
                    cached_responses: Vec<$crate::CachedResponseSpec>,
                }

                #[allow(unused)]
                pub trait ApplyTestArg {
                    fn apply(self, args: &mut TestArgs);
                }

                /// Code action title to select in assertions.
                #[allow(unused)]
                pub struct Select<T>(pub T);

                impl<T: ToString> ApplyTestArg for Select<T> {
                    fn apply(self, args: &mut TestArgs) {
                        args.select = Some(self.0.to_string());
                    }
                }

                impl ApplyTestArg for tombi_lsp::backend::Options {
                    fn apply(self, args: &mut TestArgs) {
                        args.backend_options = self;
                    }
                }

                impl ApplyTestArg for std::path::PathBuf {
                    fn apply(self, args: &mut TestArgs) {
                        args.toml_file_path = Some(self);
                    }
                }

                impl ApplyTestArg for $crate::UseCacheResponses {
                    fn apply(self, args: &mut TestArgs) {
                        args.cached_responses = self.0;
                    }
                }

                #[allow(unused_mut)]
                let mut args = TestArgs::default();
                $(ApplyTestArg::apply($arg, &mut args);)*

                let (service, _) = LspService::new(|client| {
                    Backend::new(client, &args.backend_options)
                });
                let backend = service.inner();
                let _cache_home =
                    (!args.cached_responses.is_empty()).then($crate::TestCacheHome::new);
                for response in &args.cached_responses {
                    $crate::write_cached_response(response.url, response.body).await;
                }
                let temp_file = tempfile::NamedTempFile::with_suffix_in(
                    ".toml",
                    std::env::current_dir().expect("failed to get current directory"),
                )?;

                let mut toml_text = textwrap::dedent($source).trim().to_string();
                let Some(index) = toml_text.find("█") else {
                    return Err(
                        "failed to find code action position marker (█) in the test data".into(),
                    );
                };
                toml_text.remove(index);
                log::debug!("test toml text: {:?}", toml_text);
                log::debug!("test toml text index: {:?}", index);

                let line_index =
                    tombi_text::LineIndex::new(toml_text.as_str());

                let toml_file_url = args
                    .toml_file_path
                    .as_ref()
                    .map(|path| Uri::from_file_path(path).expect("failed to convert file path to URL"))
                    .unwrap_or_else(|| {
                        Uri::from_file_path(temp_file.path())
                            .expect("failed to convert temp file path to URL")
                    });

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

                let params = CodeActionParams {
                    text_document: TextDocumentIdentifier {
                        uri: toml_file_url.clone(),
                    },
                    range: tombi_text::Span::empty(tombi_text::Offset::of(&toml_text[..index]))
                        .into_lsp(&line_index, tombi_text::EncodingKind::Utf16),
                    context: Default::default(),
                    work_done_progress_params: Default::default(),
                    partial_result_params: Default::default(),
                };

                let Ok(actions) = handle_code_action(backend, params).await else {
                    return Err("failed to get code actions".into());
                };

                log::debug!("code actions found: {:?}", actions);

                match (actions, $expected) {
                    (Some(actions), Some(expected)) => {
                        let Some(selected) = args.select.as_ref() else {
                            return Err("no code action selection provided via Select(..)".into());
                        };
                        let Some(action) = actions.into_iter().find_map(|a| match a {
                            tower_lsp_server::gen_lsp_types::CodeActionResponse::CodeAction(ca)
                                if ca.title == *selected =>
                            {
                                Some(ca)
                            }
                            _ => None,
                        }) else {
                            return Err(format!(
                                "failed to find the selected code action '{}'.",
                                selected
                            )
                            .into());
                        };
                        let Some(edit) = action.edit else {
                            return Err("selected code action has no edit".into());
                        };

                        let mut new_text = toml_text.clone();

                        if let Some(document_changes) = edit.document_changes {
                            let all_edits: Vec<_> = document_changes
                                .into_iter()
                                .filter_map(|change| match change {
                                    tower_lsp_server::gen_lsp_types::DocumentChange::TextDocumentEdit(
                                        edit,
                                    ) => Some(edit.edits),
                                    _ => None,
                                })
                                .flatten()
                                .collect();
                            new_text = $crate::apply_edits(&line_index, all_edits);
                        }
                        pretty_assertions::assert_eq!(new_text, textwrap::dedent(expected).trim());
                        Ok(())
                    }
                    (None, None) => {
                        if args.select.is_some() {
                            return Err("Select(..) should not be provided when expecting no code actions (Ok(None))".into());
                        };
                        log::debug!("no code actions found, as expected");
                        Ok(())
                    }
                    (Some(actions), None) => {
                        let Some(selected) = args.select.as_ref() else {
                            return Err("no code action selection provided via Select(..)".into());
                        };
                        let None = actions.iter().find_map(|a| match a {
                            tower_lsp_server::gen_lsp_types::CodeActionResponse::CodeAction(ca)
                                if ca.title == *selected =>
                            {
                                Some(ca)
                            }
                            _ => None,
                        }) else {
                            return Err(format!(
                                "expected '{}' but not included in {:?}",
                                selected,
                                actions
                                    .iter()
                                    .filter_map(|a| match a {
                                        tower_lsp_server::gen_lsp_types::CodeActionResponse::CodeAction(ca) =>
                                            Some(ca.title.clone()),
                                        _ => None,
                                    })
                                    .collect_vec()
                            )
                            .into());
                        };
                        Ok(())
                    }
                    (None, Some(_)) => {
                        return Err("expected code actions, but found none".into());
                    }
                }
            }
        };
    }
}
