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

    let mut continuation = false;
    for line in text.split_inclusive('\n') {
        let (content, ending) = if let Some(content) = line.strip_suffix("\r\n") {
            (content, "\r\n")
        } else if let Some(content) = line.strip_suffix('\n') {
            (content, "\n")
        } else {
            (line, "")
        };
        let trimmed = content.trim_start_matches([' ', '\t']);
        if continuation {
            if !trimmed.is_empty() {
                f.write_string_continuation_indent()?;
                f.write_str(trimmed)?;
            }
        } else {
            f.write_str(content)?;
        }
        f.write_str(ending)?;

        // Only an odd backslash run before TOML whitespace escapes the newline.
        // Blank lines remain in the same continuation whitespace region.
        let before_whitespace = content.trim_end_matches([' ', '\t']);
        let backslashes = before_whitespace
            .bytes()
            .rev()
            .take_while(|&byte| byte == b'\\')
            .count();
        continuation =
            !ending.is_empty() && ((continuation && trimmed.is_empty()) || backslashes % 2 == 1);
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
            "#.replace(r"\t", "\t")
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
            "#.replace(r"\t", "\t")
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
        async fn multiline_basic_ordinary_lines_unchanged(
            r#"
            key = """
              first
             x\
             y
             z
              """
            "#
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
        async fn multiline_basic_escaped_backslashes(
            r#"
            key = """two\\
             preserve
            three\\\
             change\
             """
            "#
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
            "#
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
