use itertools::EitherOrBoth;
use itertools::Itertools;

/// Iterator which breaks an identifier into various [VersionChunk]s.
struct VersionChunkIter<'a> {
    ident: &'a str,
    start: usize,
}

impl<'a> VersionChunkIter<'a> {
    pub(crate) fn new(ident: &'a str) -> Self {
        Self { ident, start: 0 }
    }

    fn parse_numeric_chunk(
        &mut self,
        chars: std::str::CharIndices<'a>,
    ) -> Option<VersionChunk<'a>> {
        let mut end = self.start;
        let mut is_end_of_chunk = false;

        for (idx, c) in chars {
            end = self.start + idx;

            if c.is_ascii_digit() {
                continue;
            }

            is_end_of_chunk = true;
            break;
        }

        let source = if is_end_of_chunk {
            let value = &self.ident[self.start..end];
            self.start = end;
            value
        } else {
            let value = &self.ident[self.start..];
            self.start = self.ident.len();
            value
        };

        let zeros = source.chars().take_while(|c| *c == '0').count();
        // Digit runs too large for `usize` saturate; `version_sort` then falls
        // back to comparing the digit strings so the chunk is not dropped.
        let value = source.parse::<usize>().unwrap_or(usize::MAX);

        Some(VersionChunk::Number {
            value,
            zeros,
            source,
        })
    }

    fn parse_str_chunk(&mut self, chars: std::str::CharIndices<'a>) -> Option<VersionChunk<'a>> {
        let mut end = self.start;
        let mut is_end_of_chunk = false;
        let mut version_op_pos = None;

        for (idx, c) in chars {
            end = self.start + idx;

            if c == '_' || c == '-' {
                is_end_of_chunk = true;
                break;
            }

            if !c.is_ascii_digit() {
                // Check if we've found a version operator at this position
                if let Some(op_end) = self.check_version_operator_at(self.start + idx) {
                    version_op_pos = Some(self.start + idx);
                    end = op_end;
                    is_end_of_chunk = true;
                    break;
                }
                continue;
            }

            is_end_of_chunk = true;
            break;
        }

        // If we found a version operator, return the string part first
        if let Some(op_pos) = version_op_pos {
            let str_part = &self.ident[self.start..op_pos];
            self.start = op_pos;
            if !str_part.is_empty() {
                return Some(VersionChunk::Str(str_part));
            }
        }

        let source = if is_end_of_chunk {
            let value = &self.ident[self.start..end];
            self.start = end;
            value
        } else {
            let value = &self.ident[self.start..];
            self.start = self.ident.len();
            value
        };

        Some(VersionChunk::Str(source))
    }

    fn check_version_operator_at(&self, pos: usize) -> Option<usize> {
        let remaining = &self.ident[pos..];
        for &op in &[
            "===", ">=", "<=", "==", "!=", "~=", "~>", ">", "<", "=", "^", "~",
        ] {
            if remaining.starts_with(op) {
                return Some(pos + op.len());
            }
        }
        None
    }
}

impl<'a> Iterator for VersionChunkIter<'a> {
    type Item = VersionChunk<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let mut chars = self.ident[self.start..].char_indices();
        let (_, next) = chars.next()?;

        if next == '_' {
            self.start += next.len_utf8();
            return Some(VersionChunk::Underscore);
        }

        if next == '-' {
            self.start += next.len_utf8();
            return Some(VersionChunk::Hyphen);
        }

        if next.is_ascii_digit() {
            return self.parse_numeric_chunk(chars);
        }

        // Check for version operators at the current position
        if let Some(op_end) = self.check_version_operator_at(self.start) {
            let op = &self.ident[self.start..op_end];
            self.start = op_end;
            return Some(VersionChunk::VersionOp(op));
        }

        self.parse_str_chunk(chars)
    }
}

/// Represents a chunk in the version-sort algorithm
#[derive(Debug, PartialEq, Eq)]
enum VersionChunk<'a> {
    /// A single `_` in an identifier. Underscores are sorted before other characters except version operators.
    Underscore,
    /// A single `-` in an identifier. Hyphens are sorted before other characters except version operators.
    Hyphen,
    /// A version comparison operator (>=, <=, >, <, =, ==, !=, ~=, etc.)
    VersionOp(&'a str),
    /// A &str chunk in the version sort.
    Str(&'a str),
    /// A numeric chunk in the version sort. Keeps track of the numeric value and leading zeros.
    Number {
        value: usize,
        zeros: usize,
        source: &'a str,
    },
}

/// Determine which side of the version-sort comparison had more leading zeros.
#[derive(Debug, PartialEq, Eq)]
enum MoreLeadingZeros {
    Left,
    Right,
    Equal,
}

/// Compare two identifiers based on the version sorting algorithm described in [the style guide]
///
/// [the style guide]: https://doc.rust-lang.org/nightly/style-guide/#sorting
pub fn version_sort(a: &str, b: &str) -> std::cmp::Ordering {
    let iter_a = VersionChunkIter::new(a);
    let iter_b = VersionChunkIter::new(b);
    let mut more_leading_zeros = MoreLeadingZeros::Equal;

    for either_or_both in iter_a.zip_longest(iter_b) {
        match either_or_both {
            EitherOrBoth::Left(_) => return std::cmp::Ordering::Greater,
            EitherOrBoth::Right(_) => return std::cmp::Ordering::Less,
            EitherOrBoth::Both(a, b) => match (a, b) {
                // Version operators have highest priority
                (VersionChunk::VersionOp(ca), VersionChunk::VersionOp(cb)) => match ca.cmp(cb) {
                    std::cmp::Ordering::Equal => continue,
                    order => return order,
                },
                (VersionChunk::VersionOp(_), _) => return std::cmp::Ordering::Less,
                (_, VersionChunk::VersionOp(_)) => return std::cmp::Ordering::Greater,
                // Underscores and hyphens have second highest priority
                (
                    VersionChunk::Underscore | VersionChunk::Hyphen,
                    VersionChunk::Underscore | VersionChunk::Hyphen,
                ) => {
                    continue;
                }
                (VersionChunk::Underscore | VersionChunk::Hyphen, _) => {
                    return std::cmp::Ordering::Less;
                }
                (_, VersionChunk::Underscore | VersionChunk::Hyphen) => {
                    return std::cmp::Ordering::Greater;
                }
                (VersionChunk::Str(ca), VersionChunk::Str(cb))
                | (VersionChunk::Str(ca), VersionChunk::Number { source: cb, .. })
                | (VersionChunk::Number { source: ca, .. }, VersionChunk::Str(cb)) => {
                    match ca.cmp(cb) {
                        std::cmp::Ordering::Equal => {
                            continue;
                        }
                        order => return order,
                    }
                }
                (
                    VersionChunk::Number {
                        value: va,
                        zeros: lza,
                        source: sa,
                    },
                    VersionChunk::Number {
                        value: vb,
                        zeros: lzb,
                        source: sb,
                    },
                ) => match va.cmp(&vb).then_with(|| {
                    if va == usize::MAX {
                        // Saturated values: compare by magnitude of the digit strings.
                        let sa = sa.trim_start_matches('0');
                        let sb = sb.trim_start_matches('0');
                        sa.len().cmp(&sb.len()).then_with(|| sa.cmp(sb))
                    } else {
                        std::cmp::Ordering::Equal
                    }
                }) {
                    std::cmp::Ordering::Equal => {
                        if lza == lzb {
                            continue;
                        }

                        if more_leading_zeros == MoreLeadingZeros::Equal && lza > lzb {
                            more_leading_zeros = MoreLeadingZeros::Left;
                        } else if more_leading_zeros == MoreLeadingZeros::Equal && lza < lzb {
                            more_leading_zeros = MoreLeadingZeros::Right;
                        }
                        continue;
                    }
                    order => return order,
                },
            },
        }
    }

    match more_leading_zeros {
        MoreLeadingZeros::Equal => std::cmp::Ordering::Equal,
        MoreLeadingZeros::Left => std::cmp::Ordering::Less,
        MoreLeadingZeros::Right => std::cmp::Ordering::Greater,
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_chunks() {
        let mut iter = VersionChunkIter::new("x86_128");
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str("x")));
        pretty_assertions::assert_eq!(
            iter.next(),
            Some(VersionChunk::Number {
                value: 86,
                zeros: 0,
                source: "86"
            })
        );
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Underscore));
        pretty_assertions::assert_eq!(
            iter.next(),
            Some(VersionChunk::Number {
                value: 128,
                zeros: 0,
                source: "128"
            })
        );
        pretty_assertions::assert_eq!(iter.next(), None);

        let mut iter = VersionChunkIter::new("w005s09t");
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str("w")));
        pretty_assertions::assert_eq!(
            iter.next(),
            Some(VersionChunk::Number {
                value: 5,
                zeros: 2,
                source: "005"
            })
        );
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str("s")));
        pretty_assertions::assert_eq!(
            iter.next(),
            Some(VersionChunk::Number {
                value: 9,
                zeros: 1,
                source: "09"
            })
        );
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str("t")));
        pretty_assertions::assert_eq!(iter.next(), None);

        let mut iter = VersionChunkIter::new("ZY_WX");
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str("ZY")));
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Underscore));
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str("WX")));

        let mut iter = VersionChunkIter::new("_v1");
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Underscore));
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str("v")));
        pretty_assertions::assert_eq!(
            iter.next(),
            Some(VersionChunk::Number {
                value: 1,
                zeros: 0,
                source: "1"
            })
        );

        let mut iter = VersionChunkIter::new("_1v");
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Underscore));
        pretty_assertions::assert_eq!(
            iter.next(),
            Some(VersionChunk::Number {
                value: 1,
                zeros: 0,
                source: "1"
            })
        );
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str("v")));

        let mut iter = VersionChunkIter::new("v009");
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str("v")));
        pretty_assertions::assert_eq!(
            iter.next(),
            Some(VersionChunk::Number {
                value: 9,
                zeros: 2,
                source: "009"
            })
        );

        // '๙' = U+0E59 THAI DIGIT NINE, General Category Nd
        let mut iter = VersionChunkIter::new("x๙v");
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str("x๙v")));

        // Test hyphen parsing
        let mut iter = VersionChunkIter::new("pydantic-settings");
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str("pydantic")));
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Hyphen));
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str("settings")));
        pretty_assertions::assert_eq!(iter.next(), None);

        let mut iter = VersionChunkIter::new("test-123");
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str("test")));
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Hyphen));
        pretty_assertions::assert_eq!(
            iter.next(),
            Some(VersionChunk::Number {
                value: 123,
                zeros: 0,
                source: "123"
            })
        );
        pretty_assertions::assert_eq!(iter.next(), None);

        // Test version operator parsing
        let mut iter = VersionChunkIter::new("pydantic>=0.1.0");
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str("pydantic")));
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::VersionOp(">=")));
        pretty_assertions::assert_eq!(
            iter.next(),
            Some(VersionChunk::Number {
                value: 0,
                zeros: 1,
                source: "0"
            })
        );
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str(".")));
        pretty_assertions::assert_eq!(
            iter.next(),
            Some(VersionChunk::Number {
                value: 1,
                zeros: 0,
                source: "1"
            })
        );
        pretty_assertions::assert_eq!(iter.next(), Some(VersionChunk::Str(".")));
        pretty_assertions::assert_eq!(
            iter.next(),
            Some(VersionChunk::Number {
                value: 0,
                zeros: 1,
                source: "0"
            })
        );
        pretty_assertions::assert_eq!(iter.next(), None);
    }

    #[test]
    fn test_empty_and_simple_strings() {
        let mut input = vec!["", "b", "a"];
        let expected = vec!["", "a", "b"];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_same_length_strings() {
        let mut input = vec!["x7x", "xxx"];
        let expected = vec!["x7x", "xxx"];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_unicode_strings() {
        let mut input = vec!["x๙x", "xéx", "x0x"];
        let expected = vec!["x0x", "xéx", "x๙x"];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_string_containment() {
        let mut input = vec!["applesauce", "apple"];
        let expected = vec!["apple", "applesauce"];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_case_sensitive_sorting() {
        let mut input = vec!["A", "AA", "B", "a", "aA", "aa", "b"];
        let expected = vec!["A", "AA", "B", "a", "aA", "aa", "b"];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_underscore_in_strings() {
        let mut input = vec!["aaaaa", "aaa_a"];
        let expected = vec!["aaa_a", "aaaaa"];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_mixed_alphanumeric_with_underscores() {
        let mut input = vec!["AAAAA", "AAA1A", "BBBBB", "BB_BB", "C3CCC"];
        let expected = vec!["AAA1A", "AAAAA", "BB_BB", "BBBBB", "C3CCC"];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_numeric_with_underscores() {
        let mut input = vec!["1_000_000", "1_010_001"];
        let expected = vec!["1_000_000", "1_010_001"];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_complex_numeric_sorting() {
        let mut input = vec![
            "5", "50", "500", "5_000", "5_005", "5_050", "5_500", "50_000", "50_005", "50_050",
            "50_500",
        ];
        let expected = vec![
            "5", "5_000", "5_005", "5_050", "5_500", "50", "50_000", "50_005", "50_050", "50_500",
            "500",
        ];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_case_sensitive_underscore_sorting() {
        let mut input = vec!["X86_64", "x86_64", "X86_128", "x86_128"];
        let expected = vec!["X86_64", "X86_128", "x86_64", "x86_128"];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_multiple_underscores() {
        let mut input = vec!["__", "_"];
        let expected = vec!["_", "__"];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_underscore_at_end() {
        let mut input = vec!["foo_", "foo"];
        let expected = vec!["foo", "foo_"];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_hyphen_vs_underscore_vs_regular() {
        let mut input = vec!["test-1", "test_1", "test1"];
        let expected = vec!["test-1", "test_1", "test1"];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_hyphen_underscore_regular_priority() {
        let mut input = vec!["a-b", "a_b", "ab"];
        let expected = vec!["a-b", "a_b", "ab"];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_version_operators() {
        // Version operator priority tests
        let mut input = vec!["pydantic-settings", "pydantic>=0.1.0", "pydantic_extra"];
        let expected = vec!["pydantic>=0.1.0", "pydantic_extra", "pydantic-settings"];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_comprehensive_sorting() {
        // Comprehensive test with many different types
        let mut input = vec![
            "x86_128", "usize", "uz", "v000", "v00", "v0", "v0s", "v00t", "v0u", "v001", "v01",
            "v1", "v009", "x87", "zyxw", "_ZYXW", "_abcd", "A2", "ABCD", "Z_YXW", "ZY_XW", "ZY_XW",
            "ZYXW", "v09", "v9", "v010", "v10", "w005s09t", "w5s009t", "x64", "x86", "x86_32",
            "ua", "x86_64", "ZYXW_", "a1", "abcd", "u_zzz", "u8", "u16", "u32", "u64", "u128",
            "u256",
        ];
        let expected = vec![
            "_ZYXW", "_abcd", "A2", "ABCD", "Z_YXW", "ZY_XW", "ZY_XW", "ZYXW", "ZYXW_", "a1",
            "abcd", "u_zzz", "u8", "u16", "u32", "u64", "u128", "u256", "ua", "usize", "uz",
            "v000", "v00", "v0", "v0s", "v00t", "v0u", "v001", "v01", "v1", "v009", "v09", "v9",
            "v010", "v10", "w005s09t", "w5s009t", "x64", "x86", "x86_32", "x86_64", "x86_128",
            "x87", "zyxw",
        ];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_version_sorting_with_prerelease_identifiers() {
        let mut input = vec![
            "1.0.0-alpha.beta",
            "1.0.0-alpha1",
            "1.0.0-alpha.1",
            "0.2.7",
            "0.3.0-pre.2",
            "0.2.0-pre.1",
            "0.1.12",
        ];
        let expected = vec![
            "0.1.12",
            "0.2.0-pre.1",
            "0.2.7",
            "0.3.0-pre.2",
            "1.0.0-alpha1",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
        ];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }

    #[test]
    fn test_numbers_larger_than_usize() {
        // 2^64 does not fit in a 64-bit `usize`, but is still greater than 2.
        pretty_assertions::assert_eq!(
            version_sort("v18446744073709551616", "v2"),
            std::cmp::Ordering::Greater
        );
        pretty_assertions::assert_eq!(
            version_sort("v2", "v18446744073709551616"),
            std::cmp::Ordering::Less
        );

        // Very large numbers are compared by magnitude, not truncated.
        pretty_assertions::assert_eq!(
            version_sort("v99999999999999999999999", "v100000000000000000000000"),
            std::cmp::Ordering::Less
        );

        // Text after an oversized number still takes part in the comparison.
        pretty_assertions::assert_eq!(
            version_sort("k99999999999999999999999a", "k99999999999999999999999b"),
            std::cmp::Ordering::Less
        );

        let mut input = vec![
            "pkg-100000000000000000000000",
            "pkg-99999999999999999999999",
            "pkg-2",
        ];
        let expected = vec![
            "pkg-2",
            "pkg-99999999999999999999999",
            "pkg-100000000000000000000000",
        ];
        input.sort_by(|a, b| version_sort(a, b));
        pretty_assertions::assert_eq!(input, expected);
    }
}
