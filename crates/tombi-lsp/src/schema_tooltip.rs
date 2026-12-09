use std::borrow::Cow;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) enum SchemaTooltip {
    Content(SchemaTooltipContent),
    Markdown(String),
    Composite(Box<CompositeSchemaTooltip>),
}

#[derive(Clone, Copy)]
pub(crate) enum SchemaTooltipContext<'a> {
    Completion,
    Hover {
        keys: Option<&'a str>,
        string_value: Option<&'a str>,
    },
}

impl SchemaTooltip {
    pub(crate) fn composite(contents: Vec<SchemaTooltip>) -> Option<Self> {
        let mut flattened = Vec::with_capacity(contents.len());
        for content in contents {
            match content {
                Self::Composite(composite) => flattened.extend(composite.contents),
                content => flattened.push(content),
            }
        }

        let mut unique_contents = Vec::with_capacity(flattened.len());
        for content in flattened {
            if !unique_contents.contains(&content) {
                unique_contents.push(content);
            }
        }

        match unique_contents.len() {
            0 => None,
            1 => unique_contents.pop(),
            _ => Some(Self::Composite(Box::new(CompositeSchemaTooltip {
                contents: unique_contents,
            }))),
        }
    }

    pub(crate) fn render(&self, context: SchemaTooltipContext<'_>) -> String {
        let mut output = String::new();
        self.write_markdown(&mut output, context)
            .expect("writing Markdown to a String cannot fail");
        output
    }

    pub(crate) fn with_common_content(self, common: SchemaTooltipContent) -> Self {
        Self::Content(common).combine(self)
    }

    pub(crate) fn combine(self, other: Self) -> Self {
        match (self, other) {
            (Self::Content(common), Self::Content(specific)) => {
                Self::Content(common.merge(specific))
            }
            (Self::Composite(composite), other) => {
                Self::Composite(Box::new(CompositeSchemaTooltip {
                    contents: composite
                        .contents
                        .into_iter()
                        .map(|content| content.combine(other.clone()))
                        .collect(),
                }))
            }
            (content, Self::Composite(composite)) => {
                Self::Composite(Box::new(CompositeSchemaTooltip {
                    contents: composite
                        .contents
                        .into_iter()
                        .map(|branch| content.clone().combine(branch))
                        .collect(),
                }))
            }
            (Self::Markdown(mut left), Self::Markdown(right)) => {
                if !left.is_empty() && !left.ends_with("\n\n") {
                    left.push_str("\n\n");
                }
                left.push_str(&right);
                Self::Markdown(left)
            }
            (Self::Content(mut content), Self::Markdown(markdown))
            | (Self::Markdown(markdown), Self::Content(mut content)) => {
                content.description = merge_text(content.description, Some(markdown));
                Self::Content(content)
            }
        }
    }

    fn write_markdown(
        &self,
        output: &mut String,
        context: SchemaTooltipContext<'_>,
    ) -> std::fmt::Result {
        use std::fmt::Write;

        match self {
            Self::Content(content) => content.write_markdown(output, context),
            Self::Markdown(markdown) => {
                if let SchemaTooltipContext::Hover {
                    keys: Some(keys), ..
                } = context
                {
                    writeln!(output, "Keys: {}\n", inline_code(keys))?;
                }
                output.push_str(markdown);
                if !markdown.ends_with('\n') {
                    output.push('\n');
                }
                Ok(())
            }
            Self::Composite(composite) => {
                for (index, content) in composite.contents.iter().enumerate() {
                    if index > 0 {
                        // Keep the thematic break separate from the preceding
                        // paragraph. Without the blank line, Markdown parses
                        // `---` as a setext heading underline, making every
                        // composite entry before the last one look like a
                        // heading.
                        if !output.ends_with("\n\n") {
                            output.push('\n');
                        }
                        writeln!(output, "---\n")?;
                    }
                    content.write_markdown(output, context)?;
                }
                Ok(())
            }
        }
    }
}

impl std::fmt::Display for SchemaTooltip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.render(SchemaTooltipContext::Completion))
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct CompositeSchemaTooltip {
    contents: Vec<SchemaTooltip>,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct SchemaTooltipContent {
    pub(crate) title: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) value_type: String,
    pub(crate) constraints: Option<String>,
    pub(crate) schema: Option<String>,
}

impl SchemaTooltipContent {
    fn merge(self, specific: Self) -> Self {
        Self {
            title: specific.title.or(self.title),
            description: merge_text(specific.description, self.description),
            value_type: specific.value_type,
            constraints: merge_text(self.constraints, specific.constraints),
            schema: merge_text(self.schema, specific.schema),
        }
    }

    fn write_markdown(
        &self,
        output: &mut String,
        context: SchemaTooltipContext<'_>,
    ) -> std::fmt::Result {
        use std::fmt::Write;

        if let Some(title) = &self.title {
            writeln!(output, "#### {title}\n")?;
        }
        if let Some(description) = &self.description {
            writeln!(output, "{description}\n")?;
        }
        match context {
            SchemaTooltipContext::Completion => {
                writeln!(output, "Value: `{}`\n", self.value_type)?;
            }
            SchemaTooltipContext::Hover { keys, string_value } => {
                if let Some(keys) = keys {
                    writeln!(output, "Keys: {}\n", inline_code(keys))?;
                }
                writeln!(output, "Type: `{}`\n", self.value_type)?;
                if let Some(value) = string_value {
                    let value = if value.contains(['\r', '\n']) {
                        Cow::Owned(
                            value
                                .replace('\\', "\\\\")
                                .replace('\r', "\\r")
                                .replace('\n', "\\n"),
                        )
                    } else {
                        Cow::Borrowed(value)
                    };
                    writeln!(output, "Value: {}\n", inline_code(&value))?;
                }
            }
        }
        if let Some(constraints) = &self.constraints {
            output.push_str(constraints);
            if !constraints.ends_with('\n') {
                output.push('\n');
            }
        }
        if let Some(schema) = &self.schema {
            writeln!(output, "{schema}\n")?;
        }
        Ok(())
    }
}

fn merge_text(primary: Option<String>, secondary: Option<String>) -> Option<String> {
    match (primary, secondary) {
        (Some(primary), Some(secondary)) if primary != secondary => Some(format!(
            "{}\n\n{}",
            primary.trim_end(),
            secondary.trim_start()
        )),
        (Some(primary), _) => Some(primary),
        (None, secondary) => secondary,
    }
}

fn longest_backtick_run(value: &str) -> usize {
    value.split(|ch| ch != '`').map(str::len).max().unwrap_or(0)
}

fn inline_code(value: &str) -> String {
    if value.is_empty() {
        return "<code></code>".to_owned();
    }
    let delimiter = "`".repeat(longest_backtick_run(value) + 1);
    if value.starts_with('`')
        || value.ends_with('`')
        || (value.starts_with(' ') && value.ends_with(' ') && value.chars().any(|ch| ch != ' '))
    {
        format!("{delimiter} {value} {delimiter}")
    } else {
        format!("{delimiter}{value}{delimiter}")
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case(
        SchemaTooltipContext::Completion,
        "More details\n\nValue: `String`\n\n"
    )]
    #[case(
        SchemaTooltipContext::Hover { keys: Some("name"), string_value: Some("Tombi") },
        "More details\n\nKeys: `name`\n\nType: `String`\n\nValue: `Tombi`\n\n"
    )]
    fn combined_markdown_uses_rendering_context(
        #[case] context: SchemaTooltipContext<'_>,
        #[case] expected: &str,
    ) {
        let tooltip = SchemaTooltip::Content(SchemaTooltipContent {
            title: None,
            description: None,
            value_type: "String".into(),
            constraints: None,
            schema: None,
        })
        .combine(SchemaTooltip::Markdown("More details".into()));

        assert_eq!(tooltip.render(context), expected);
    }
}
