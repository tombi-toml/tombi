use crate::{SyntaxKind::*, token_set::TS_LEADING_COMMENTS_KINDS};

pub fn peek_leading_comments(p: &mut crate::parser::Parser<'_>) -> usize {
    let mut n = 0;
    loop {
        if p.nth_at(n, LINE_BREAK) {
            n += 1;
        } else if p.nth_at(n, COMMENT)
            && p.nth_at(n + 1, LINE_BREAK)
            && !p.nth_at(n + 2, LINE_BREAK)
        {
            n += 2;
        } else {
            return n;
        }
    }
}

/// Counts the line breaks and comments in front of a comma.
///
/// Unlike [`peek_leading_comments`], a blank line does not end the comments,
/// because they cannot belong to anything other than the comma.
pub fn peek_comma_leading_comments(p: &mut crate::parser::Parser<'_>) -> usize {
    let mut n = 0;
    while p.nth_at_ts(n, TS_LEADING_COMMENTS_KINDS) {
        n += 1;
    }
    n
}

#[inline]
pub fn leading_comments(p: &mut crate::parser::Parser<'_>) {
    while p.eat_ts(TS_LEADING_COMMENTS_KINDS) {}
}

#[inline]
pub fn trailing_comment(p: &mut crate::parser::Parser<'_>) {
    while p.eat(COMMENT) {}
}
