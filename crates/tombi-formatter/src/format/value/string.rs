use itertools::Itertools;
use std::fmt::Write;

use tombi_ast_syntax::AstNode;

use super::LiteralNode;
use crate::{
    format::{
        Format, format_basic_string_quote_style, format_literal_string_quote_style,
        write_trailing_comment_alignment_space,
    },
    types::WithAlignmentHint,
};

impl<'t> Format for tombi_ast_syntax::BasicString<'t> {
    #[inline]
    fn format(&self, f: &mut crate::Formatter) -> Result<(), std::fmt::Error> {
        WithAlignmentHint::new(self).format(f)
    }
}

impl<'t> Format for WithAlignmentHint<&tombi_ast_syntax::BasicString<'t>> {
    fn format(&self, f: &mut crate::Formatter) -> Result<(), std::fmt::Error> {
        let value = self.value;
        value.leading_comments().collect_vec().format(f)?;

        f.write_indent()?;
        let token = value.token().unwrap();
        let text = format_basic_string_quote_style(token.text(), f.string_quote_style());
        write!(f, "{text}")?;

        if let Some(comment) = value.trailing_comment() {
            if let Some(trailing_comment_alignment_width) = self.trailing_comment_alignment_width {
                write_trailing_comment_alignment_space(f, trailing_comment_alignment_width)?;
            }
            comment.format(f)?;
        }

        Ok(())
    }
}

impl<'t> Format for tombi_ast_syntax::LiteralString<'t> {
    fn format(&self, f: &mut crate::Formatter) -> Result<(), std::fmt::Error> {
        WithAlignmentHint::new(self).format(f)
    }
}

impl<'t> Format for WithAlignmentHint<&tombi_ast_syntax::LiteralString<'t>> {
    fn format(&self, f: &mut crate::Formatter) -> Result<(), std::fmt::Error> {
        let value = self.value;
        value.leading_comments().collect_vec().format(f)?;

        f.write_indent()?;
        let token = value.token().unwrap();
        let text = format_literal_string_quote_style(token.text(), f.string_quote_style());
        write!(f, "{text}")?;

        if let Some(comment) = value.trailing_comment() {
            if let Some(trailing_comment_alignment_width) = self.trailing_comment_alignment_width {
                write_trailing_comment_alignment_space(f, trailing_comment_alignment_width)?;
            }
            comment.format(f)?;
        }

        Ok(())
    }
}

impl<'t> Format for tombi_ast_syntax::MultiLineBasicString<'t> {
    #[inline]
    fn format(&self, f: &mut crate::Formatter) -> Result<(), std::fmt::Error> {
        WithAlignmentHint::new(self).format(f)
    }
}

impl<'t> Format for WithAlignmentHint<&tombi_ast_syntax::MultiLineBasicString<'t>> {
    fn format(&self, f: &mut crate::Formatter) -> Result<(), std::fmt::Error> {
        let value = self.value;
        value.leading_comments().collect_vec().format(f)?;

        f.write_indent()?;
        let token = value.token().unwrap();
        write_multiline_basic_string(f, token.text())?;

        if let Some(comment) = value.trailing_comment() {
            if let Some(trailing_comment_alignment_width) = self.trailing_comment_alignment_width {
                write_trailing_comment_alignment_space(f, trailing_comment_alignment_width)?;
            }
            comment.format(f)?;
        }

        Ok(())
    }
}

fn write_multiline_basic_string(f: &mut crate::Formatter, text: &str) -> std::fmt::Result {
    if !f.indent_multiline_strings() {
        return f.write_str(text);
    }

    struct Line<'a> {
        content: &'a str,
        ending: &'a str,
        continued: bool,
        continues: bool,
    }

    let lines = text.split_inclusive('\n').scan(false, |continued, line| {
        let (content, ending) = if let Some(content) = line.strip_suffix("\r\n") {
            (content, "\r\n")
        } else if let Some(content) = line.strip_suffix('\n') {
            (content, "\n")
        } else {
            (line, "")
        };
        let content = if *continued {
            content.trim_start_matches([' ', '\t'])
        } else {
            content
        };
        let backslashes = content
            .trim_end_matches([' ', '\t'])
            .bytes()
            .rev()
            .take_while(|&byte| byte == b'\\')
            .count();
        let continues =
            !ending.is_empty() && ((*continued && content.is_empty()) || backslashes % 2 == 1);
        let line = Line {
            content,
            ending,
            continued: *continued,
            continues,
        };
        *continued = continues;
        Some(line)
    });

    let rewrite_newlines = !text.contains("\r\n")
        && !lines
            .clone()
            .skip(1)
            .any(|line| !line.continued && line.content.starts_with(char::is_whitespace));

    for (index, line) in lines.enumerate() {
        let Line {
            content,
            ending,
            continued,
            continues,
        } = line;
        if (continued && !content.is_empty()) || (!continued && rewrite_newlines && index > 0) {
            f.write_string_continuation_indent()?;
        }
        f.write_str(content)?;
        if rewrite_newlines && !ending.is_empty() && !continues {
            // TOML discards exactly the initial newline after the opening quotes.
            if index != 0 || content != "\"\"\"" {
                f.write_str("\\n")?;
            }
            f.write_char('\\')?;
        }
        f.write_str(ending)?;
    }
    Ok(())
}

impl<'t> LiteralNode<'t> for tombi_ast_syntax::MultiLineLiteralString<'t> {
    fn token(&self) -> Option<tombi_ast_syntax::SyntaxToken<'t>> {
        self.token()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Formatter, test_format};
    use tombi_config::{IndentStyle, StringQuoteStyle, format::FormatRules};

    test_format! {
        #[tokio::test]
        async fn basic_string_value1(r#"key = "value""#) -> Ok(source)
    }

    test_format! {
        #[tokio::test]
        async fn basic_string_value2(r#"key    = "value""#) -> Ok(r#"key = "value""#)
    }

    test_format! {
        #[tokio::test]
        async fn basic_string_value_quote_style_single1(
            r#"key = "value""#,
            FormatOptions {
                rules: Some(FormatRules {
                    string_quote_style: Some(StringQuoteStyle::Single),
                    ..Default::default()
                }),
            }
        ) -> Ok(r#"key = 'value'"#)
    }

    test_format! {
        #[tokio::test]
        async fn basic_string_value_quote_style_single2(
            r#"key = "'value'""#,
            FormatOptions {
                rules: Some(FormatRules {
                    string_quote_style: Some(StringQuoteStyle::Single),
                    ..Default::default()
                }),
            }
        ) -> Ok(source)
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_continuations(
            &r#"
            key = """\
             unindented\ \t
            \t second\
             \t
              \t
             """ # end
            "#.replace(r"\t", "\t"),
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(true),
                    ..Default::default()
                }),
            },
        ) -> Ok(
            &r#"
            key = """\
              unindented\ \t
              second\


              """  # end
            "#.replace(r"\t", "\t")
        )
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_continuations_idempotent(
            &r#"
            key = """\
              unindented\ \t
              second\


              """  # end
            "#.replace(r"\t", "\t"),
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(true),
                    ..Default::default()
                }),
            },
        ) -> Ok(source)
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_continuations_disabled(
            r#"
            key = """\
             unindented\
             """
            "#,
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(false),
                    ..Default::default()
                }),
            }
        ) -> Ok(source)
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_continuations_four_spaces(
            r#"
            key = """\
             x\
             """
            "#,
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(true),
                    indent_width: Some(4.into()),
                    ..Default::default()
                }),
            }
        ) -> Ok(
            r#"
            key = """\
                x\
                """
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_continuations_tabs(
            r#"
            key = [
            """\
             x\
             """
            ]
            "#,
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(true),
                    indent_style: Some(IndentStyle::Tab),
                    ..Default::default()
                }),
            }
        ) -> Ok(
            &r#"
            key = [
            \t"""\
            \t\tx\
            \t\t"""
            ]
            "#.replace(r"\t", "\t")
        )
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_ordinary_lines(
            r#"
            key = """
              first
             x\
             y
             z
              """
            "#,
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(true),
                    ..Default::default()
                }),
            },
        ) -> Ok(
            r#"
            key = """
              first
             x\
              y
             z
              """
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_ordinary_sample(
            r#"
            key = [
            """
            first
            second
            """
            ]
            "#,
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(true),
                    ..Default::default()
                }),
            },
        ) -> Ok(
            r#"
            key = [
              """\
                first\n\
                second\n\
                """
            ]
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_preserves_existing_indentation(
            r#"
            key3 = """
              multi line basic string
            """
            "#,
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(true),
                    ..Default::default()
                }),
            },
        ) -> Ok(source)
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_ordinary_whitespace(
            &r#"
            key = """

             \tfirst\s\s

            \tsecond
             """
            "#.replace(r"\t", "\t").replace(r"\s", " "),
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(true),
                    ..Default::default()
                }),
            },
        ) -> Ok(source)
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_ordinary_idempotent(
            r#"
            key = """\
              \n\
              \u0020	first  \n\
              \n\
              \tsecond\n\
              \u0020"""
            "#,
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(true),
                    ..Default::default()
                }),
            },
        ) -> Ok(source)
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_ordinary_unicode_whitespace(
            r#"
            key = """
              value
            """
            "#,
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(true),
                    ..Default::default()
                }),
            },
        ) -> Ok(source)
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_ordinary_disabled_by_default(
            r#"
            key = """
            first
            second
            """
            "#
        ) -> Ok(source)
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_single_physical_line(
            r#"key = """  value\nvalue  """"#,
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(true),
                    ..Default::default()
                }),
            },
        ) -> Ok(source)
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_escaped_backslashes(
            r#"
            key = """two\\
             preserve
            three\\\
             change\
             """
            "#,
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(true),
                    ..Default::default()
                }),
            },
        ) -> Ok(
            r#"
            key = """two\\
             preserve
            three\\\
              change\
              """
            "#
        )
    }

    test_format! {
        #[tokio::test]
        async fn multiline_literal_continuations_unchanged(
            r#"
            key = '''\
             unindented\
             '''
            "#,
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(true),
                    ..Default::default()
                }),
            },
        ) -> Ok(source)
    }

    test_format! {
        #[tokio::test]
        async fn multiline_basic_continuation_nested_table(
            r#"
            [outer]
            key = """\
             x\
             """
            "#,
            FormatOptions {
                rules: Some(FormatRules {
                    indent_multiline_strings: Some(true),
                    indent_table_key_value_pairs: Some(true),
                    ..Default::default()
                }),
            }
        ) -> Ok(
            r#"
            [outer]
              key = """\
                x\
                """
            "#
        )
    }
}
