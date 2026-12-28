use std::borrow::Cow;

use tombi_toml_version::TomlVersion;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("invalid escape sequence")]
    InvalidEscapeSequence,

    #[error("invalid Unicode escape sequence")]
    InvalidUnicodeEscapeSequence,

    #[error("invalid Unicode code point")]
    InvalidUnicodeCodePoint,

    #[error("invalid newline character in input")]
    InvalidNewline,

    #[error("invalid whitespace escape sequence")]
    InvalidWhitespaceEscapeSequence,

    #[error("LineBreak allows only LF or CRLF")]
    InvalidLineBreak,

    #[error("invalid control character in input")]
    InvalidControlCharacter,

    #[error("bare key contains '+' character")]
    PlusCharacter,

    #[error("trailing backslash in input")]
    TrailingBackslash,

    #[error("\\e is allowed in TOML v1.1.0 or later")]
    EscapeCharacter,

    #[error("\\xXX is allowed in TOML v1.1.0 or later")]
    HexEscapeSequence,

    #[error("unicode key is allowed in TOML v1.1.0 or later")]
    UnicodeKey,
}

pub fn try_from_bare_key(value: &str) -> Result<Cow<'_, str>, ParseError> {
    // TODO: In toml `v1.1.0`, bare key unicode support was not merged and will likely be deferred for discussion in `v1.2.0`.
    //       See: https://github.com/toml-lang/toml/issues/954#issuecomment-1932268939
    for character in value.chars() {
        if character == '+' {
            return Err(ParseError::PlusCharacter);
        }
        if !matches!(
            character,
            // toml_version >= TomlVersion::V1_1_0_Preview ||
            'a'..='z' | 'A'..='Z' | '0'..='9' | '_' | '-'
            // FIXME: This code can be removed if we can handle keys of floats correctly.
            | '.'
        ) {
            return Err(ParseError::UnicodeKey);
        }
    }
    Ok(Cow::Borrowed(value))
}

pub fn try_from_basic_string(
    value: &str,
    toml_version: TomlVersion,
) -> Result<Cow<'_, str>, ParseError> {
    parse_basic_string(&value[1..value.len() - 1], toml_version, false)
}

pub fn try_from_literal_string(value: &str) -> Result<Cow<'_, str>, ParseError> {
    parse_literal_string(&value[1..value.len() - 1], false)
}

pub fn try_from_multi_line_basic_string(
    value: &str,
    toml_version: TomlVersion,
) -> Result<Cow<'_, str>, ParseError> {
    let content = trim_first_newline(&value[3..value.len() - 3]);
    parse_basic_string(content, toml_version, true)
}

pub fn try_from_multi_line_literal_string(value: &str) -> Result<Cow<'_, str>, ParseError> {
    let content = trim_first_newline(&value[3..value.len() - 3]);
    parse_literal_string(content, true)
}

/// Only the newline immediately following the opening delimiter is trimmed.
fn trim_first_newline(content: &str) -> &str {
    content
        .strip_prefix("\r\n")
        .or_else(|| content.strip_prefix('\n'))
        .unwrap_or(content)
}

pub fn parse_basic_string(
    input: &str,
    toml_version: TomlVersion,
    is_multi_line: bool,
) -> Result<Cow<'_, str>, ParseError> {
    if !input.contains('\\') {
        parse_literal_string(input, is_multi_line)?;
        return Ok(Cow::Borrowed(input));
    }

    let mut output = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut unicode_buf = String::new();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(&next_c) = chars.peek() {
                    match next_c {
                        'b' => {
                            output.push('\u{0008}');
                            chars.next();
                        }
                        'e' => {
                            if toml_version == TomlVersion::V1_0_0 {
                                return Err(ParseError::EscapeCharacter);
                            }
                            output.push('\u{001B}');
                            chars.next();
                        }
                        't' => {
                            output.push('\t');
                            chars.next();
                        }
                        'n' => {
                            output.push('\n');
                            chars.next();
                        }
                        'f' => {
                            output.push('\u{000C}');
                            chars.next();
                        }
                        'r' => {
                            output.push('\r');
                            chars.next();
                        }
                        '"' => {
                            output.push('\"');
                            chars.next();
                        }
                        '\\' => {
                            output.push('\\');
                            chars.next();
                        }
                        'u' => {
                            chars.next(); // consume 'u'
                            unicode_buf.clear();
                            for _ in 0..4 {
                                if let Some(hex_digit) = chars.next() {
                                    unicode_buf.push(hex_digit);
                                } else {
                                    return Err(ParseError::InvalidUnicodeEscapeSequence);
                                }
                            }
                            if let Ok(code_point) = u32::from_str_radix(&unicode_buf, 16) {
                                if let Some(unicode_char) = std::char::from_u32(code_point) {
                                    output.push(unicode_char);
                                } else {
                                    return Err(ParseError::InvalidUnicodeCodePoint);
                                }
                            } else {
                                return Err(ParseError::InvalidUnicodeEscapeSequence);
                            }
                        }
                        'U' => {
                            chars.next(); // consume 'U'
                            unicode_buf.clear();
                            for _ in 0..8 {
                                if let Some(hex_digit) = chars.next() {
                                    unicode_buf.push(hex_digit);
                                } else {
                                    return Err(ParseError::InvalidUnicodeEscapeSequence);
                                }
                            }
                            if let Ok(code_point) = u32::from_str_radix(&unicode_buf, 16) {
                                if let Some(unicode_char) = std::char::from_u32(code_point) {
                                    output.push(unicode_char);
                                } else {
                                    return Err(ParseError::InvalidUnicodeCodePoint);
                                }
                            } else {
                                return Err(ParseError::InvalidUnicodeEscapeSequence);
                            }
                        }
                        'x' => {
                            if toml_version == TomlVersion::V1_0_0 {
                                return Err(ParseError::HexEscapeSequence);
                            }

                            chars.next(); // consume 'x'

                            unicode_buf.clear();
                            for _ in 0..2 {
                                if let Some(hex_digit) = chars.next() {
                                    unicode_buf.push(hex_digit);
                                } else {
                                    return Err(ParseError::InvalidUnicodeEscapeSequence);
                                }
                            }

                            if let Ok(code_point) = u32::from_str_radix(&unicode_buf, 16) {
                                if let Some(unicode_char) = std::char::from_u32(code_point) {
                                    output.push(unicode_char);
                                } else {
                                    return Err(ParseError::InvalidUnicodeCodePoint);
                                }
                            } else {
                                return Err(ParseError::InvalidUnicodeEscapeSequence);
                            }
                        }
                        c if c.is_whitespace() => {
                            // Skip newline characters
                            let mut has_whitespace = c == '\n';

                            chars.next();
                            while let Some(&c) = chars.peek() {
                                if c.is_whitespace() {
                                    has_whitespace = has_whitespace || c == '\n';
                                    chars.next();
                                } else {
                                    break;
                                }
                            }
                            if !has_whitespace {
                                return Err(ParseError::InvalidWhitespaceEscapeSequence);
                            }
                        }
                        _ => {
                            return Err(ParseError::InvalidEscapeSequence);
                        }
                    }
                } else {
                    return Err(ParseError::TrailingBackslash);
                }
            }
            '\r' | '\n' if is_multi_line => {
                output.push(c);
                if c == '\r' {
                    if let Some(&'\n') = chars.peek() {
                        output.push(chars.next().unwrap());
                    } else {
                        return Err(ParseError::InvalidLineBreak);
                    }
                }
            }
            '\u{0000}'..='\u{0008}' | '\u{000A}'..='\u{001F}' | '\u{007F}' => {
                return Err(ParseError::InvalidControlCharacter);
            }
            _ => {
                output.push(c);
            }
        }
    }
    Ok(Cow::Owned(output))
}

pub fn parse_literal_string(input: &str, is_multi_line: bool) -> Result<Cow<'_, str>, ParseError> {
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '\r' | '\n' if is_multi_line => {
                if c == '\r' {
                    if let Some(&'\n') = chars.peek() {
                        chars.next();
                    } else {
                        return Err(ParseError::InvalidLineBreak);
                    }
                }
            }
            '\u{0000}'..='\u{0008}' | '\u{000A}'..='\u{001F}' | '\u{007F}' => {
                return Err(ParseError::InvalidControlCharacter);
            }
            _ => {}
        }
    }
    Ok(Cow::Borrowed(input))
}

pub fn to_basic_string(value: &str) -> String {
    let mut result = String::with_capacity(value.len() + 2);
    result.push('"');
    for c in value.chars() {
        match c {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            '\x00' => result.push_str("\\0"),
            '\x07' => result.push_str("\\a"),
            '\x08' => result.push_str("\\b"),
            '\x09' => result.push_str("\\t"),
            '\x0a' => result.push_str("\\n"),
            '\x0b' => result.push_str("\\v"),
            '\x0c' => result.push_str("\\f"),
            '\x0d' => result.push_str("\\r"),
            '\x1b' => result.push_str("\\e"),
            c if c.is_control() => {
                result.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => result.push(c),
        }
    }
    result.push('"');
    result
}

pub fn to_key_string(value: &str) -> String {
    if is_variable_placeholder(value) || is_display_bare_key(value) {
        value.to_string()
    } else {
        to_basic_string(value)
    }
}

fn is_variable_placeholder(value: &str) -> bool {
    value.starts_with("${") && value.ends_with('}')
}

fn is_display_bare_key(value: &str) -> bool {
    !value.is_empty() && !value.contains('.') && try_from_bare_key(value).is_ok()
}

pub fn to_literal_string(value: &str) -> String {
    format!("'{value}'")
}

pub fn to_multi_line_basic_string(value: &str) -> String {
    format!("\"\"\"\n{value}\"\"\"")
}

pub fn to_multi_line_literal_string(value: &str) -> String {
    format!("'''\n{value}'''")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_string_keeps_bare_key_when_valid() {
        assert_eq!(to_key_string("tombi-toml"), "tombi-toml");
    }

    #[test]
    fn key_string_quotes_non_bare_key() {
        assert_eq!(to_key_string("tombi-toml/cargo"), r#""tombi-toml/cargo""#);
    }

    #[test]
    fn key_string_escapes_basic_string_characters() {
        assert_eq!(to_key_string(r#"quote"slash\"#), r#""quote\"slash\\""#);
    }

    #[test]
    fn key_string_keeps_variable_placeholder_unquoted() {
        assert_eq!(to_key_string("${mod_id}"), "${mod_id}");
    }

    #[test]
    fn key_string_quotes_key_containing_dot() {
        assert_eq!(to_key_string("a.b"), r#""a.b""#);
    }

    #[test]
    fn key_string_quotes_empty_key() {
        assert_eq!(to_key_string(""), r#""""#);
    }
}
