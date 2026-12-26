use itertools::Itertools;
use tombi_ast_syntax::{AstNode, TombiValueCommentDirective};

use crate::{DocumentTreeAndErrors, IntoDocumentTreeWithContext, Value, ValueImpl, ValueType};

use tombi_document_tree::ArrayKind;

#[derive(Debug, Clone, PartialEq)]
pub struct Array<'t> {
    kind: ArrayKind,
    span: tombi_text::Span,
    symbol_span: tombi_text::Span,
    values: Vec<Value<'t>>,
    pub(crate) header_comment_directives: Option<Vec<TombiValueCommentDirective>>,
    pub(crate) body_comment_directives: Option<Vec<TombiValueCommentDirective>>,
    pub(crate) group_boundary_comment_directives: Option<Vec<TombiValueCommentDirective>>,
}

impl<'t> Array<'t> {
    #[inline]
    pub(crate) fn new_array(node: &tombi_ast_syntax::Array<'t>) -> Self {
        Self {
            kind: ArrayKind::Array,
            values: vec![],
            span: node.span(),
            symbol_span: match (node.bracket_start(), node.bracket_end()) {
                (Some(start), Some(end)) => {
                    tombi_text::Span::new(start.span().start, end.span().end)
                }
                _ => node.span(),
            },
            header_comment_directives: None,
            body_comment_directives: None,
            group_boundary_comment_directives: None,
        }
    }

    #[inline]
    pub(crate) fn new_array_of_tables(table: &crate::Table<'t>) -> Self {
        Self {
            kind: ArrayKind::ArrayOfTable,
            values: vec![],
            span: table.span(),
            symbol_span: table.symbol_span(),
            header_comment_directives: None,
            body_comment_directives: None,
            group_boundary_comment_directives: None,
        }
    }

    #[inline]
    pub(crate) fn new_parent_array_of_tables(table: &crate::Table<'t>) -> Self {
        Self {
            kind: ArrayKind::ParentArrayOfTable,
            values: vec![],
            span: table.span(),
            symbol_span: table.symbol_span(),
            header_comment_directives: None,
            body_comment_directives: None,
            group_boundary_comment_directives: None,
        }
    }

    #[inline]
    pub fn get(&self, index: usize) -> Option<&Value<'t>> {
        self.values.get(index)
    }

    #[inline]
    pub fn get_mut(&mut self, index: usize) -> Option<&mut Value<'t>> {
        self.values.get_mut(index)
    }

    #[inline]
    pub fn first(&self) -> Option<&Value<'t>> {
        self.values.first()
    }

    #[inline]
    pub fn last(&self) -> Option<&Value<'t>> {
        self.values.last()
    }

    #[inline]
    pub fn push(&mut self, value: Value<'t>) {
        self.span += value.span();
        self.symbol_span += value.symbol_span();

        self.values.push(value);
    }

    #[inline]
    pub fn extend(&mut self, values: Vec<Value<'t>>) {
        for value in values {
            self.push(value);
        }
    }

    pub fn merge(&mut self, mut other: Self) -> Result<(), Vec<crate::Error>> {
        use ArrayKind::*;

        let mut errors = Vec::new();

        match (self.kind(), other.kind()) {
            (ArrayOfTable | ParentArrayOfTable, ParentArrayOfTable) => {
                let Some(Value::Table(table2)) = other.values.pop() else {
                    unreachable!("Parent of array of tables must have one table.")
                };
                if let Some(Value::Table(table1)) = self.values.last_mut() {
                    if let Err(errs) = table1.merge(table2) {
                        errors.extend(errs);
                    }
                } else {
                    self.push(Value::Table(table2));
                }
            }
            (ArrayOfTable | ParentArrayOfTable, ArrayOfTable) | (Array, Array) => {
                self.extend(other.values);
            }
            (Array, _) | (_, Array) => {
                errors.push(crate::Error::ArrayConflict {
                    range1: self.symbol_span,
                    range2: other.symbol_span,
                });
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    #[inline]
    pub fn kind(&self) -> ArrayKind {
        self.kind
    }

    #[inline]
    pub fn values(&self) -> &[Value<'t>] {
        &self.values
    }

    #[inline]
    pub fn values_mut(&mut self) -> &mut Vec<Value<'t>> {
        &mut self.values
    }

    #[inline]
    pub fn span(&self) -> tombi_text::Span {
        self.span
    }

    #[inline]
    pub fn symbol_span(&self) -> tombi_text::Span {
        self.symbol_span
    }

    #[inline]
    pub fn comment_directives(
        &self,
    ) -> Option<impl Iterator<Item = &TombiValueCommentDirective> + '_> {
        if self.header_comment_directives.is_none() && self.body_comment_directives.is_none() {
            None
        } else {
            Some(itertools::chain!(
                self.header_comment_directives.iter().flatten(),
                self.body_comment_directives.iter().flatten()
            ))
        }
    }

    #[inline]
    pub fn header_comment_directives(
        &self,
    ) -> Option<impl Iterator<Item = &TombiValueCommentDirective> + '_> {
        self.header_comment_directives.as_deref().map(|d| d.iter())
    }

    #[inline]
    pub fn body_comment_directives(
        &self,
    ) -> Option<impl Iterator<Item = &TombiValueCommentDirective> + '_> {
        self.body_comment_directives.as_deref().map(|d| d.iter())
    }

    #[inline]
    pub fn group_boundary_comment_directives(
        &self,
    ) -> Option<impl Iterator<Item = &TombiValueCommentDirective> + '_> {
        self.group_boundary_comment_directives
            .as_deref()
            .map(|d| d.iter())
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Value<'t>> {
        self.values.iter()
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.values.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

impl<'t> std::fmt::Display for Array<'t> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "[{}]",
            self.values
                .iter()
                .filter_map(|v| if let crate::Value::Incomplete { .. } = &v {
                    None
                } else {
                    Some(v.to_string())
                })
                .join(", ")
        )
    }
}

impl<'t> ValueImpl for Array<'t> {
    fn value_type(&self) -> ValueType {
        ValueType::Array
    }

    fn span(&self) -> tombi_text::Span {
        self.span
    }
}

impl<'t> IntoDocumentTreeWithContext<'t, crate::Value<'t>> for tombi_ast_syntax::Array<'t> {
    fn into_document_tree_with_context(
        self,
        context: &crate::DocumentTreeContext<'t>,
    ) -> crate::DocumentTreeAndErrors<crate::Value<'t>> {
        let mut array = Array::new_array(&self);
        let mut errors = Vec::new();

        {
            let mut header_comment_directives = Vec::new();
            let mut body_comment_directives = Vec::new();

            // Collect comment directives from the array.
            for comment in self.leading_comments() {
                if let Err(error) = crate::support::comment::try_new_comment(&comment) {
                    errors.push(error);
                }
                if let Some(comment_directive) = comment.get_tombi_value_directive() {
                    body_comment_directives.push(comment_directive);
                }
            }

            if let Some(comment) = self.bracket_start_trailing_comment() {
                if let Err(error) = crate::support::comment::try_new_comment(&comment) {
                    errors.push(error);
                }
                if let Some(comment_directive) = comment.get_tombi_value_directive() {
                    body_comment_directives.push(comment_directive);
                }
            }

            for comment_group in self.dangling_comment_groups() {
                for comment in comment_group.comments() {
                    if let Err(error) = crate::support::comment::try_new_comment(&comment) {
                        errors.push(error);
                    }
                    if let Some(comment_directive) = comment.get_tombi_value_directive() {
                        body_comment_directives.push(comment_directive);
                    }
                }
            }

            if let Some(comment) = self.trailing_comment() {
                if let Err(error) = crate::support::comment::try_new_comment(&comment) {
                    errors.push(error);
                }
                if let Some(comment_directive) = comment.get_tombi_value_directive() {
                    header_comment_directives.push(comment_directive);
                }
            }
            if !header_comment_directives.is_empty() {
                array.header_comment_directives = Some(header_comment_directives);
            }
            if !body_comment_directives.is_empty() {
                array.body_comment_directives = Some(body_comment_directives);
            }
        }

        let mut group_boundary_comment_directives = Vec::new();
        let value_or_key_values_with_comma = self
            .value_with_comma_groups()
            .filter_map(|group| match group {
                tombi_ast_syntax::DanglingCommentGroupOr::ItemGroup(value_group) => {
                    Some(value_group.value_or_key_values_with_comma().collect_vec())
                }
                tombi_ast_syntax::DanglingCommentGroupOr::DanglingCommentGroup(comment_group) => {
                    for comment in comment_group.comments() {
                        if let Err(error) = crate::support::comment::try_new_comment(&comment) {
                            errors.push(error);
                        }
                        if let Some(comment_directive) = comment.get_tombi_value_directive() {
                            group_boundary_comment_directives.push(comment_directive);
                        }
                    }
                    None
                }
            })
            .flatten()
            .collect_vec();

        if !group_boundary_comment_directives.is_empty() {
            array.group_boundary_comment_directives = Some(group_boundary_comment_directives);
        }

        for (value_or_key, comma) in value_or_key_values_with_comma {
            // Note: leading comments. trailing comments are collected in value side.
            match value_or_key {
                tombi_ast_syntax::ValueOrKeyValue::Value(value) => {
                    let (mut value, errs) = value.into_document_tree_with_context(context).into();

                    if !errs.is_empty() {
                        errors.extend(errs);
                    }

                    if let Some(comma) = comma {
                        let mut comma_comment_directives = vec![];
                        for comment in comma.leading_comments() {
                            if let Err(error) = crate::support::comment::try_new_comment(&comment) {
                                errors.push(error);
                            }

                            if let Some(comment_directive) = comment.get_tombi_value_directive() {
                                comma_comment_directives.push(comment_directive);
                            }
                        }
                        if let Some(comment) = comma.trailing_comment() {
                            if let Err(error) = crate::support::comment::try_new_comment(&comment) {
                                errors.push(error);
                            }

                            if let Some(comment_directive) = comment.get_tombi_value_directive() {
                                comma_comment_directives.push(comment_directive);
                            }
                        }
                        if !comma_comment_directives.is_empty() {
                            value.extend_comment_directives(comma_comment_directives);
                        }
                    }
                    array.push(value);
                }
                tombi_ast_syntax::ValueOrKeyValue::KeyValue(key_value) => {
                    let (table, errs) = key_value.into_document_tree_with_context(context).into();
                    if !errs.is_empty() {
                        errors.extend(errs);
                    }

                    let mut value = crate::Value::Table(table);
                    if let Some(comma) = comma {
                        let mut comma_comment_directives = vec![];
                        for comment in comma.leading_comments() {
                            if let Err(error) = crate::support::comment::try_new_comment(&comment) {
                                errors.push(error);
                            }

                            if let Some(comment_directive) = comment.get_tombi_value_directive() {
                                comma_comment_directives.push(comment_directive);
                            }
                        }
                        if let Some(comment) = comma.trailing_comment() {
                            if let Err(error) = crate::support::comment::try_new_comment(&comment) {
                                errors.push(error);
                            }

                            if let Some(comment_directive) = comment.get_tombi_value_directive() {
                                comma_comment_directives.push(comment_directive);
                            }
                        }
                        if !comma_comment_directives.is_empty() {
                            value.extend_comment_directives(comma_comment_directives);
                        }
                    }

                    array.push(value);
                }
            }
        }

        DocumentTreeAndErrors {
            tree: crate::Value::Array(array),
            errors,
        }
    }
}

impl<'t> IntoIterator for Array<'t> {
    type Item = Value<'t>;
    type IntoIter = std::vec::IntoIter<Value<'t>>;

    fn into_iter(self) -> Self::IntoIter {
        self.values.into_iter()
    }
}
