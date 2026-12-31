pub mod definitions;

use std::fmt::Write;

use itertools::Either;
use tombi_config::{IndentStyle, TomlVersion};
use tombi_diagnostic::{Diagnostic, SetDiagnostics};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    Format,
    format::key::formatted_keys,
    types::{AlignmentWidth, WithAlignmentHint},
};

pub struct Formatter<'a> {
    toml_version: TomlVersion,
    indent_depth: u8,
    skip_indent: bool,
    skip_comment: bool,
    single_line_mode: bool,
    definitions: crate::FormatDefinitions,
    line_ending: &'static str,
    source_uri_or_path: Option<Either<&'a tombi_uri::Uri, &'a std::path::Path>>,
    schema_store: &'a tombi_schema_store::SchemaStore,
    buf: String,
    /// Memoized results of `exceeds_line_width` for arrays and inline tables.
    ///
    /// Without it, every nesting level re-evaluates its children twice
    /// (once recursively, once through `format_to_string`), which is exponential in the depth.
    exceeds_line_width_cache: std::collections::HashMap<ExceedsLineWidthKey, bool>,
}

/// Everything `exceeds_line_width` depends on besides the immutable options.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct ExceedsLineWidthKey {
    is_array: bool,
    range: (tombi_text::Offset, tombi_text::Offset),
    current_line_width: usize,
    indent_depth: u8,
    skip_indent: bool,
    skip_comment: bool,
    single_line_mode: bool,
}

impl<'a> Formatter<'a> {
    #[inline]
    pub fn new(
        toml_version: TomlVersion,
        options: &'a crate::FormatOptions,
        source_uri_or_path: Option<Either<&'a tombi_uri::Uri, &'a std::path::Path>>,
        schema_store: &'a tombi_schema_store::SchemaStore,
    ) -> Self {
        Self {
            toml_version,
            indent_depth: 0,
            skip_indent: false,
            skip_comment: false,
            single_line_mode: false,
            definitions: crate::FormatDefinitions::new(options),
            line_ending: tombi_text::LineEnding::default().into(),
            source_uri_or_path,
            schema_store,
            buf: String::new(),
            exceeds_line_width_cache: Default::default(),
        }
    }

    /// Format a TOML document and return the result as a string
    pub async fn format(self, source: &str) -> Result<String, Vec<Diagnostic>> {
        self.format_parsed(&tombi_parser::parse(source)).await
    }

    /// Format a parsed TOML document and return the result as a string.
    ///
    /// The caller can keep [`tombi_parser::ParseResult::line_index`] to convert the spans of
    /// the diagnostics into ranges, without indexing the lines of the source again.
    pub async fn format_parsed(
        mut self,
        parsed: &tombi_parser::ParseResult<'_>,
    ) -> Result<String, Vec<Diagnostic>> {
        let root = parsed.root();
        let (source_schema, tombi_document_comment_directive) = (
            self.schema_store
                .resolve_source_schema_from_ast(&root, self.source_uri_or_path)
                .await
                .ok()
                .flatten(),
            tombi_validator::comment_directive::get_tombi_document_comment_directive(&root).await,
        );

        if let Some(tombi_document_comment_directive) = &tombi_document_comment_directive
            && let Some(format) = &tombi_document_comment_directive.format
            && format.disabled.unwrap_or_default()
        {
            match self.source_uri_or_path.map(|path| match path {
                Either::Left(url) => url.to_string(),
                Either::Right(path) => path.to_string_lossy().to_string(),
            }) {
                Some(source_url_or_path) => {
                    log::info!(
                        "skip formatting for \"{source_url_or_path}\" due to `format.disable`"
                    );
                }
                None => {
                    log::info!("skip formatting for stdin due to `format.disable`");
                }
            }
            return Ok(parsed.line_index().text().to_string());
        }

        self.toml_version = tombi_document_comment_directive
            .as_ref()
            .and_then(|directive| directive.toml_version)
            .unwrap_or_else(|| {
                source_schema
                    .as_ref()
                    .and_then(|schema| schema.toml_version())
                    .unwrap_or(self.toml_version)
            });

        self.line_ending = match self.definitions.line_ending {
            tombi_config::LineEnding::Auto => parsed.line_ending.into(),
            tombi_config::LineEnding::Lf => "\n",
            tombi_config::LineEnding::Crlf => "\r\n",
        };

        if !parsed.errors.is_empty() {
            log::trace!("parsed TOML AST with errors: {:#?}", root);

            let mut diagnostics = vec![];
            for error in &parsed.errors {
                error.clone().set_diagnostics(&mut diagnostics);
            }

            return Err(diagnostics);
        }

        let source_path = self.source_uri_or_path.and_then(|path| match path {
            Either::Left(url) => url.to_file_path().ok(),
            Either::Right(path) => Some(path.to_path_buf()),
        });

        let edited_source = crate::editor::edit(
            root,
            source_path.as_deref(),
            &tombi_schema_store::SchemaContext {
                toml_version: self.toml_version,
                root_schema: source_schema
                    .as_ref()
                    .and_then(|schema| schema.root_schema.as_deref()),
                sub_schema_link_map: source_schema
                    .as_ref()
                    .map(|schema| &schema.sub_schema_link_map),
                deprecated_lint_level: source_schema
                    .as_ref()
                    .and_then(|schema| schema.deprecated_lint_level),
                schema_format_rules: source_schema
                    .as_ref()
                    .map(|schema| &schema.schema_format_rules),
                schema_lint_rules: source_schema
                    .as_ref()
                    .map(|schema| &schema.schema_lint_rules),
                schema_overrides: source_schema
                    .as_ref()
                    .map(|schema| &schema.schema_overrides),
                schema_visits: Default::default(),
                store: self.schema_store,
                strict: tombi_document_comment_directive
                    .as_ref()
                    .and_then(|directive| {
                        directive.schema.as_ref().and_then(|schema| schema.strict)
                    }),
            },
        )
        .await;

        let edited = edited_source.as_deref().map(tombi_parser::parse);
        let root = match &edited {
            Some(edited) if edited.errors.is_empty() => edited.root(),
            Some(edited) => {
                log::error!(
                    "formatter source rewrite produced invalid TOML: {:#?}",
                    edited.errors
                );
                root
            }
            None => root,
        };

        log::trace!("edited TOML AST: {:#?}", root);

        let line_ending = {
            root.format(&mut self).unwrap();
            self.line_ending()
        };

        Ok(if self.buf.is_empty() {
            self.buf
        } else {
            self.buf + line_ending
        })
    }

    /// Format a node and return the result as a string
    pub(crate) fn format_to_string<T: Format>(
        &mut self,
        node: &T,
    ) -> Result<String, std::fmt::Error> {
        let old_buf = std::mem::take(&mut self.buf);
        let old_indent = self.indent_depth;
        let old_skip = self.skip_indent;

        node.format(self)?;
        let result = std::mem::take(&mut self.buf);

        self.buf = old_buf;
        self.indent_depth = old_indent;
        self.skip_indent = old_skip;

        Ok(result)
    }

    pub(crate) fn format_to_string_without_comment<T: Format>(
        &mut self,
        node: &T,
    ) -> Result<String, std::fmt::Error> {
        self.skip_comment = true;
        let result = self.format_to_string(node)?;
        self.skip_comment = false;
        Ok(result)
    }

    pub(crate) fn format_tombi_comment_directive_content(
        &mut self,
        content: &str,
    ) -> Result<String, std::fmt::Error> {
        let parsed = tombi_parser::parse(content);
        let Ok(root) = parsed.try_root() else {
            return Ok(content.trim().to_string());
        };
        self.single_line_mode = true;
        let formatted = self.format_to_string(&root)?;
        self.single_line_mode = false;
        Ok(formatted)
    }

    #[inline]
    pub(crate) const fn toml_version(&self) -> TomlVersion {
        self.toml_version
    }

    #[inline]
    pub(crate) fn skip_comment(&self) -> bool {
        self.skip_comment
    }

    #[inline]
    pub(crate) fn single_line_mode(&self) -> bool {
        self.single_line_mode
    }

    #[inline]
    pub(crate) const fn line_width(&self) -> Option<u8> {
        self.definitions.line_width
    }

    #[inline]
    pub const fn line_ending(&self) -> &'static str {
        self.line_ending
    }

    #[inline]
    pub(crate) const fn group_blank_lines_limit(&self) -> u8 {
        self.definitions.group_blank_lines_limit
    }

    #[inline]
    pub(crate) const fn table_blank_lines(&self) -> u8 {
        self.definitions.table_blank_lines
    }

    #[inline]
    pub(crate) const fn indent_sub_tables(&self) -> bool {
        self.definitions.indent_sub_tables
    }

    #[inline]
    pub(crate) const fn indent_table_key_values(&self) -> bool {
        self.definitions.indent_table_key_values
    }

    #[inline]
    pub(crate) fn key_value_equal_space(&self) -> &'static str {
        // SAFETY: The lifetime of `key_value_equal_space` is `'static`.
        //         It is guaranteed by the `FormatDefinitions` struct.
        unsafe {
            std::mem::transmute::<&str, &'static str>(&self.definitions.key_value_equal_space)
        }
    }

    #[inline]
    pub(crate) fn trailing_comment_alignment_width<'b, T: Format + Sized + 'b>(
        &mut self,
        values: impl Iterator<Item = &'b T>,
        equal_alignment_width: Option<AlignmentWidth>,
    ) -> Result<Option<AlignmentWidth>, std::fmt::Error>
    where
        WithAlignmentHint<&'b T>: Format,
    {
        if self.definitions.trailing_comment_alignment {
            let mut widths = vec![];
            for value in values {
                let formatted = self.format_to_string_without_comment(
                    &WithAlignmentHint::new_with_equal_alignment_width(
                        value,
                        equal_alignment_width,
                    ),
                )?;
                widths.push(AlignmentWidth::new(&formatted));
            }
            Ok(widths.into_iter().max())
        } else {
            Ok(None)
        }
    }

    #[inline]
    pub(crate) fn trailing_comment_space(&self) -> &'static str {
        // SAFETY: The lifetime of `trailing_comment_space` is `'static`.
        //         It is guaranteed by the `FormatDefinitions` struct.
        unsafe {
            std::mem::transmute::<&str, &'static str>(&self.definitions.trailing_comment_space)
        }
    }

    #[inline]
    pub(crate) fn string_quote_style(&self) -> tombi_config::StringQuoteStyle {
        self.definitions.string_quote_style
    }

    #[inline]
    pub(crate) fn comment_style(&self) -> tombi_config::CommentStyle {
        self.definitions.comment_style
    }

    #[inline]
    pub(crate) fn key_quote_style(&self) -> tombi_config::StringQuoteStyle {
        self.definitions.key_quote_style
    }

    #[inline]
    pub(crate) fn date_time_delimiter(&self) -> Option<&str> {
        self.definitions.date_time_delimiter
    }

    #[inline]
    pub(crate) fn array_bracket_space(&self) -> &'static str {
        // SAFETY: The lifetime of `array_bracket_space` is `'static`.
        //         It is guaranteed by the `FormatDefinitions` struct.
        unsafe { std::mem::transmute::<&str, &'static str>(&self.definitions.array_bracket_space) }
    }

    #[inline]
    pub(crate) fn array_comma_space(&self) -> &'static str {
        // SAFETY: The lifetime of `array_comma_space` is `'static`.
        //         It is guaranteed by the `FormatDefinitions` struct.
        unsafe { std::mem::transmute::<&str, &'static str>(&self.definitions.array_comma_space) }
    }

    #[inline]
    pub(crate) fn inline_table_brace_space(&self) -> &'static str {
        // SAFETY: The lifetime of `inline_table_brace_space` is `'static`.
        //         It is guaranteed by the `FormatDefinitions` struct.
        unsafe {
            std::mem::transmute::<&str, &'static str>(&self.definitions.inline_table_brace_space)
        }
    }

    #[inline]
    pub(crate) fn inline_table_comma_space(&self) -> &'static str {
        // SAFETY: The lifetime of `inline_table_comma_space` is `'static`.
        //         It is guaranteed by the `FormatDefinitions` struct.
        unsafe {
            std::mem::transmute::<&str, &'static str>(&self.definitions.inline_table_comma_space)
        }
    }

    #[inline]
    pub(crate) fn key_value_equal_alignment_width<'b, 't: 'b>(
        &self,
        key_values: impl Iterator<Item = &'b tombi_ast_syntax::KeyValue<'t>>,
    ) -> Option<AlignmentWidth> {
        if self.definitions.key_value_equal_alignment {
            key_values
                .filter_map(|key_value| key_value.keys())
                .map(|keys| AlignmentWidth::new(&formatted_keys(&keys, self.key_quote_style())))
                .max()
        } else {
            None
        }
    }

    #[inline]
    pub(crate) fn reset(&mut self) {
        self.reset_indent();
    }

    #[inline]
    pub(crate) fn write_line_ending(&mut self) -> Result<(), std::fmt::Error> {
        write!(self, "{}", self.line_ending())
    }

    #[inline]
    pub(crate) fn write_blank_lines(&mut self, count: u8) -> Result<(), std::fmt::Error> {
        self.write_str(&self.line_ending().repeat(usize::from(count) + 1))
    }

    #[inline]
    fn indent(&self, depth: u8) -> String {
        match self.definitions.indent_style {
            IndentStyle::Space => {
                " ".repeat(usize::from(self.definitions.indent_width) * usize::from(depth))
            }
            IndentStyle::Tab => "\t".repeat(depth as usize),
        }
    }

    #[inline]
    pub(crate) fn write_indent(&mut self) -> Result<(), std::fmt::Error> {
        if self.skip_indent {
            self.skip_indent = false;

            Ok(())
        } else {
            write!(self, "{}", self.indent(self.indent_depth))
        }
    }

    pub(crate) fn indent_multiline_strings(&self) -> bool {
        self.definitions
            .indent_multiline_strings
            .unwrap_or_default()
    }

    pub(crate) fn write_string_continuation_indent(&mut self) -> std::fmt::Result {
        self.write_str(&self.indent(self.indent_depth.saturating_add(1)))
    }

    #[inline]
    pub(crate) fn inc_indent(&mut self) {
        self.indent_depth += 1;
    }

    #[inline]
    pub(crate) fn dec_indent(&mut self) {
        self.indent_depth = self.indent_depth.saturating_sub(1);
    }

    #[inline]
    pub(crate) fn skip_indent(&mut self) {
        self.skip_indent = true;
    }

    #[inline]
    pub(crate) fn reset_indent(&mut self) {
        self.indent_depth = 0;
    }

    pub(crate) fn exceeds_line_width_key(
        &self,
        is_array: bool,
        node: &tombi_ast_syntax::SyntaxNode,
    ) -> ExceedsLineWidthKey {
        let span = node.span();
        ExceedsLineWidthKey {
            is_array,
            range: (span.start, span.end),
            current_line_width: self.current_line_width(),
            indent_depth: self.indent_depth,
            skip_indent: self.skip_indent,
            skip_comment: self.skip_comment,
            single_line_mode: self.single_line_mode,
        }
    }

    #[inline]
    pub(crate) fn cached_exceeds_line_width(&self, key: &ExceedsLineWidthKey) -> Option<bool> {
        self.exceeds_line_width_cache.get(key).copied()
    }

    #[inline]
    pub(crate) fn cache_exceeds_line_width(&mut self, key: ExceedsLineWidthKey, value: bool) {
        self.exceeds_line_width_cache.insert(key, value);
    }

    #[inline]
    pub(crate) fn current_line_width(&self) -> usize {
        let line_start = self.buf.rfind('\n').map_or(0, |index| index + 1);
        self.buf[line_start..].graphemes(true).count()
    }
}

impl std::fmt::Write for Formatter<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.buf.write_str(s)
    }
}
