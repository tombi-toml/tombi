use tombi_ast_syntax::{SyntaxKind::*, T};

use crate::{
    parse::{Parse, is_group_separator},
    parser::Parser,
    support::{peek_comma_leading_comments, peek_leading_comments},
    token_set::{TS_ARRAY_END, TS_VALUE_FIRST},
};

impl Parse for tombi_ast_syntax::ValueWithCommaGroup<'_> {
    fn parse(p: &mut Parser<'_>) {
        let m = p.start();

        loop {
            if is_group_separator(p) {
                break;
            }

            tombi_ast_syntax::Value::parse(p);

            let n = peek_comma_leading_comments(p);
            if p.nth_at(n, T![,]) {
                tombi_ast_syntax::Comma::parse(p);
            } else if p.nth_at_ts(n, TS_ARRAY_END) {
                break;
            }

            let n = peek_leading_comments(p);
            if !p.nth_at_ts(n, TS_VALUE_FIRST) {
                break;
            }
        }

        m.complete(p, VALUE_WITH_COMMA_GROUP);
    }
}
