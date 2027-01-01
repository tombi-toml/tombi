use std::fmt::Write;

use itertools::Itertools;
use tombi_ast_syntax::AstNode;
use tombi_config::StringQuoteStyle;

use crate::{
    Format,
    format::{format_basic_string_quote_style, format_literal_string_quote_style},
    types::{AlignmentWidth, WithAlignmentHint},
};

/// Returns the keys as they are written to the formatted document.
pub(crate) fn formatted_keys(
    keys: &tombi_ast_syntax::Keys<'_>,
    quote_style: StringQuoteStyle,
) -> String {
    keys.keys()
        .map(|key| match key {
            tombi_ast_syntax::Key::BareKey(it) => it.syntax().text().to_string(),
            tombi_ast_syntax::Key::BasicString(it) => {
                format_basic_string_quote_style(it.token().unwrap().text(), quote_style)
                    .into_owned()
            }
            tombi_ast_syntax::Key::LiteralString(it) => {
                format_literal_string_quote_style(it.token().unwrap().text(), quote_style)
                    .into_owned()
            }
        })
        .join(".")
}

impl<'t> Format for WithAlignmentHint<&tombi_ast_syntax::Keys<'t>> {
    fn format(&self, f: &mut crate::Formatter) -> Result<(), std::fmt::Error> {
        let mut keys_string = formatted_keys(self.value, f.key_quote_style());

        if let Some(keys_alignment_width) = self.equal_alignment_width {
            keys_string.push_str(&" ".repeat(
                (keys_alignment_width.value() - AlignmentWidth::new(&keys_string).value()) as usize,
            ));
        }

        write!(f, "{keys_string}")
    }
}

impl<'t> Format for tombi_ast_syntax::BareKey<'t> {
    fn format(&self, f: &mut crate::Formatter) -> Result<(), std::fmt::Error> {
        write!(f, "{}", self.syntax().text())
    }
}

impl<'t> Format for tombi_ast_syntax::Key<'t> {
    fn format(&self, f: &mut crate::Formatter) -> Result<(), std::fmt::Error> {
        match self {
            Self::BareKey(it) => it.format(f),
            Self::BasicString(it) => it.format(f),
            Self::LiteralString(it) => it.format(f),
        }
    }
}
