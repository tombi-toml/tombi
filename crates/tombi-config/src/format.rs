//! Formatting options
//!
//! Options for adjusting the formatting of TOML files.
//! Initially, this structure contained settings related to `line-width`, etc.,
//! but to avoid unnecessary discussions about the format, all settings have been moved to [formatter::FormatDefinition].
//! In the future, there is a possibility that options will be added to this structure,
//! but considering the recent trend of formatters to avoid such discussions by restricting the settings and its results,
//! this structure is currently empty.

use crate::{
    ArrayBracketSpaceWidth, ArrayCommaSpaceWidth, BlankLines, BlankLinesLimit, CommentStyle,
    DateTimeDelimiter, IndentStyle, IndentWidth, InlineTableBraceSpaceWidth,
    InlineTableCommaSpaceWidth, KeyValueEqualsSignSpaceWidth, LineEnding, LineWidth,
    StringQuoteStyle, TrailingCommentSpaceWidth,
};

/// # Formatter options
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[cfg_attr(feature = "serde", serde(rename_all = "kebab-case"))]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(extend("x-tombi-table-keys-order" = tombi_x_keyword::TableKeysOrder::Ascending)))]
#[derive(Debug, Default, Clone, PartialEq)]
pub struct FormatOptions {
    /// # Format rules
    pub rules: Option<FormatRules>,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[cfg_attr(feature = "serde", serde(rename_all = "kebab-case"))]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(extend("x-tombi-table-keys-order" = tombi_x_keyword::TableKeysOrder::Ascending)))]
#[derive(Debug, Default, Clone, PartialEq)]
pub struct FormatRules {
    /// # The number of spaces inside the brackets of a single line array.
    ///
    /// ```toml
    /// key = [ 1, 2, 3 ]
    /// #      ^       ^  <- this
    /// ```
    #[cfg_attr(
        feature = "jsonschema",
        schemars(default = "ArrayBracketSpaceWidth::default")
    )]
    pub array_bracket_space_width: Option<ArrayBracketSpaceWidth>,

    /// # The number of spaces after the comma in a single line array.
    ///
    /// ```toml
    /// key = [ 1, 2, 3 ]
    /// #         ^  ^    <- this
    /// ```
    #[cfg_attr(
        feature = "jsonschema",
        schemars(default = "ArrayCommaSpaceWidth::default")
    )]
    pub array_comma_space_width: Option<ArrayCommaSpaceWidth>,

    /// # The style used to format comments
    ///
    /// - `normalize`: Normalize comment text according to Tombi's formatting rules.
    /// - `preserve`: Preserve the original comment text while formatting its placement normally.
    #[cfg_attr(feature = "jsonschema", schemars(default = "CommentStyle::default"))]
    pub comment_style: Option<CommentStyle>,

    /// # The delimiter between date and time
    ///
    /// In accordance with [RFC 3339](https://datatracker.ietf.org/doc/html/rfc3339), you can use `T` or space character between date and time.
    ///
    /// - `T`: Use `T` between date and time like `2001-01-01T00:00:00`
    /// - `space`: Use space between date and time like `2001-01-01 00:00:00`
    /// - `preserve`: Preserve the original delimiter.
    #[cfg_attr(
        feature = "jsonschema",
        schemars(default = "DateTimeDelimiter::default")
    )]
    pub date_time_delimiter: Option<DateTimeDelimiter>,

    /// # The blank lines limit between groups.
    ///
    /// Consecutive groups remain separate for sorting purposes,
    /// and existing blank lines between them are preserved up to this limit.
    ///
    /// ```toml
    /// # BEFORE
    /// key1 = "value1"
    /// key2 = "value2"
    ///
    /// key3 = "value3"
    ///
    ///
    /// key4 = "value4"
    ///
    /// # AFTER (`group-blank-lines-limit = 1`)
    /// key1 = "value1"
    /// key2 = "value2"
    ///
    /// key3 = "value3"
    ///
    /// key4 = "value4"
    /// ```
    #[cfg_attr(feature = "jsonschema", schemars(default = "BlankLinesLimit::default"))]
    pub group_blank_lines_limit: Option<BlankLinesLimit>,

    /// # Multi-line string indentation
    ///
    /// Indent multi-line basic strings using the configured indentation style
    /// and width. For strings with LF line endings, the formatter adds line
    /// continuations and escapes whitespace that is part of the string value.
    /// In strings containing CRLF, it indents existing continuation lines.
    ///
    /// ```toml
    /// # BEFORE
    /// message = """
    /// Hello, world!
    ///
    /// """
    ///
    /// # AFTER (`indent-multiline-strings = true`)
    /// message = """\
    ///   Hello, world!\n\
    ///   \n\
    ///   """
    /// ```
    #[cfg_attr(
        feature = "jsonschema",
        schemars(extend("default" = FormatRules::DEFAULT_INDENT_MULTILINE_STRINGS))
    )]
    pub indent_multiline_strings: Option<bool>,

    /// # The style of indentation
    ///
    /// Whether to use spaces or tabs for indentation.
    ///
    /// - `space`: Use spaces for indentation.
    /// - `tab`: Use tabs for indentation.
    #[cfg_attr(feature = "jsonschema", schemars(default = "IndentStyle::default"))]
    pub indent_style: Option<IndentStyle>,

    /// # Whether to indent the sub-tables
    ///
    /// If `true`, the sub-table will be indented.
    ///
    /// ```toml
    /// [table]
    ///     [table.sub-table]
    ///     key = "value"
    /// # ^^  <- this
    /// ```
    #[cfg_attr(feature = "jsonschema", schemars(default = "bool::default"))]
    pub indent_sub_tables: Option<bool>,

    /// # Whether to indent the table key-value pairs
    ///
    /// If `true`, the table key-value pairs will be indented.
    ///
    /// ```toml
    /// [table]
    ///     key = "value"
    /// # ^^  <- this
    /// ```
    #[cfg_attr(feature = "jsonschema", schemars(default = "bool::default"))]
    pub indent_table_key_value_pairs: Option<bool>,

    /// # The number of spaces per indentation level
    ///
    /// ⚠️ **WARNING** ⚠️\
    /// This option is only used when the indentation style is `space`.
    #[cfg_attr(feature = "jsonschema", schemars(default = "IndentWidth::default"))]
    pub indent_width: Option<IndentWidth>,

    /// # The number of spaces inside the brackets of a single line inline table.
    ///
    /// ```toml
    /// key = { a = 1, b = 2 }
    /// #      ^            ^  <- this
    /// ```
    #[cfg_attr(
        feature = "jsonschema",
        schemars(default = "InlineTableBraceSpaceWidth::default")
    )]
    pub inline_table_brace_space_width: Option<InlineTableBraceSpaceWidth>,

    /// # The number of spaces after the comma in a single line inline table.
    ///
    /// ```toml
    /// key = { a = 1, b = 2 }
    /// #             ^  <- this
    /// ```
    #[cfg_attr(
        feature = "jsonschema",
        schemars(default = "InlineTableCommaSpaceWidth::default")
    )]
    pub inline_table_comma_space_width: Option<InlineTableCommaSpaceWidth>,

    /// # Whether to align the equals sign in the key-value pairs.
    ///
    /// If `true`, the equals sign in the key-value pairs will be aligned.
    ///
    /// ⚠️ **WARNING** ⚠️\
    /// This feature does **not** apply to key-value pairs inside single line inline tables.
    ///
    /// ```toml
    /// # BEFORE
    /// key = "value1"
    /// key2 = "value2"
    /// key3.key4 = "value3"
    ///
    /// # AFTER
    /// key       = "value1"
    /// key2      = "value2"
    /// key3.key4 = "value3"
    /// ```
    #[cfg_attr(feature = "jsonschema", schemars(default = "bool::default"))]
    pub key_value_equals_sign_alignment: Option<bool>,

    /// # The preferred quote character for keys
    ///
    /// Choose which quote style the formatter prefers for quoted keys.
    /// If unspecified, `string-quote-style` is used.
    #[cfg_attr(feature = "jsonschema", schemars(default))]
    pub key_quote_style: Option<StringQuoteStyle>,

    /// # The preferred quote character for strings
    ///
    /// Choose which quote style the formatter prefers for basic strings.
    #[cfg_attr(
        feature = "jsonschema",
        schemars(default = "StringQuoteStyle::default")
    )]
    pub string_quote_style: Option<StringQuoteStyle>,

    /// # Whether to align the trailing comments in the key-value pairs.
    ///
    /// If `true`, the trailing comments in value/key-value pairs will be aligned.
    ///
    /// **📝 NOTE 📝**\
    /// The trailing comments of table header are not targeted by alignment.
    ///
    /// ```toml
    /// # BEFORE
    /// key = "value1"  # comment 1
    /// key2 = "value2"  # comment 2
    /// key3.key4 = "value3"  # comment 3
    ///
    /// # AFTER
    /// key = "value1"        # comment 1
    /// key2 = "value2"       # comment 2
    /// key3.key4 = "value3"  # comment 3
    /// ```
    #[cfg_attr(feature = "jsonschema", schemars(default = "bool::default"))]
    pub trailing_comment_alignment: Option<bool>,

    /// # The number of spaces around the equals sign in a key-value pair.
    ///
    /// ```toml
    /// key = "value"
    /// #  ^ ^  <- this
    /// ```
    #[cfg_attr(
        feature = "jsonschema",
        schemars(default = "KeyValueEqualsSignSpaceWidth::default")
    )]
    pub key_value_equals_sign_space_width: Option<KeyValueEqualsSignSpaceWidth>,

    /// # The type of line ending
    ///
    /// In TOML, the line ending must be either `LF` or `CRLF`.
    ///
    /// - `lf`: Line Feed only (`\n`), common on Linux and macOS as well as inside git repos.
    /// - `crlf`: Carriage Return Line Feed (`\r\n`), common on Windows.
    #[cfg_attr(feature = "jsonschema", schemars(default = "LineEnding::default"))]
    pub line_ending: Option<LineEnding>,

    /// # The maximum line width
    ///
    /// The formatter will try to keep lines within this width when specified.
    /// If omitted, there is no line-width limit.
    pub line_width: Option<LineWidth>,

    /// # The number of blank lines between tables.
    ///
    /// This applies when the formatter inserts spacing between table or array-of-table blocks.
    ///
    /// ```toml
    /// # BEFORE
    /// [aaa]
    /// key1 = "value1"
    /// [bbb]
    /// key2 = "value2"
    ///
    /// # AFTER (`table-blank-lines = 2`)
    /// [aaa]
    /// key1 = "value1"
    ///
    ///
    /// [bbb]
    /// key2 = "value2"
    /// ```
    ///
    /// Tight parent/child table adjacency is controlled separately, so this does not apply
    /// when a child table follows a parent table that has no key-value pairs.
    ///
    /// ```toml
    /// # BEFORE
    /// [aaa]
    ///
    /// [aaa.bbb]
    ///
    /// # AFTER
    /// [aaa]
    /// [aaa.bbb]
    /// ```
    #[cfg_attr(feature = "jsonschema", schemars(default = "BlankLines::default"))]
    pub table_blank_lines: Option<BlankLines>,

    /// # The number of spaces before the trailing comment.
    ///
    /// ```toml
    /// key = "value"  # trailing comment
    /// #            ^^  <- this
    /// ```
    #[cfg_attr(
        feature = "jsonschema",
        schemars(default = "TrailingCommentSpaceWidth::default")
    )]
    pub trailing_comment_space_width: Option<TrailingCommentSpaceWidth>,
}

impl FormatRules {
    pub const DEFAULT_INDENT_MULTILINE_STRINGS: bool = true;

    pub fn merge(self, override_rules: &Self) -> Self {
        Self {
            array_bracket_space_width: override_rules
                .array_bracket_space_width
                .or(self.array_bracket_space_width),
            array_comma_space_width: override_rules
                .array_comma_space_width
                .or(self.array_comma_space_width),
            comment_style: override_rules.comment_style.or(self.comment_style),
            date_time_delimiter: override_rules
                .date_time_delimiter
                .or(self.date_time_delimiter),
            group_blank_lines_limit: override_rules
                .group_blank_lines_limit
                .or(self.group_blank_lines_limit),
            indent_multiline_strings: override_rules
                .indent_multiline_strings
                .or(self.indent_multiline_strings),
            indent_style: override_rules.indent_style.or(self.indent_style),
            indent_sub_tables: override_rules.indent_sub_tables.or(self.indent_sub_tables),
            indent_table_key_value_pairs: override_rules
                .indent_table_key_value_pairs
                .or(self.indent_table_key_value_pairs),
            indent_width: override_rules.indent_width.or(self.indent_width),
            inline_table_brace_space_width: override_rules
                .inline_table_brace_space_width
                .or(self.inline_table_brace_space_width),
            inline_table_comma_space_width: override_rules
                .inline_table_comma_space_width
                .or(self.inline_table_comma_space_width),
            key_value_equals_sign_alignment: override_rules
                .key_value_equals_sign_alignment
                .or(self.key_value_equals_sign_alignment),
            key_quote_style: override_rules.key_quote_style.or(self.key_quote_style),
            string_quote_style: override_rules
                .string_quote_style
                .or(self.string_quote_style),
            trailing_comment_alignment: override_rules
                .trailing_comment_alignment
                .or(self.trailing_comment_alignment),
            key_value_equals_sign_space_width: override_rules
                .key_value_equals_sign_space_width
                .or(self.key_value_equals_sign_space_width),
            line_ending: override_rules.line_ending.or(self.line_ending),
            line_width: override_rules.line_width.or(self.line_width),
            table_blank_lines: override_rules.table_blank_lines.or(self.table_blank_lines),
            trailing_comment_space_width: override_rules
                .trailing_comment_space_width
                .or(self.trailing_comment_space_width),
        }
    }
}
