mod all_of_schema;
mod any_of_schema;
mod any_schema;
mod array_schema;
mod boolean_schema;
mod deprecation;
mod document_schema;
mod float_schema;
mod if_then_else_schema;
mod integer_schema;
mod local_date_schema;
mod local_date_time_schema;
mod local_time_schema;
mod not_schema;
mod offset_date_time_schema;
mod one_of_schema;
mod referable_schema;
mod schema_context;
mod schema_cycle_guard;
mod schema_document_resources;
mod schema_view;
mod semantic_schema;
mod source_schema;
mod string_schema;
mod table_schema;

use std::sync::Arc;

use crate::{Accessor, SchemaStore};
pub use all_of_schema::AllOfSchema;
pub use any_of_schema::AnyOfSchema;
pub use any_schema::AnythingSchema;
pub use array_schema::{ArraySchema, XTombiArrayValuesOrder};
pub use boolean_schema::BooleanSchema;
pub use deprecation::Deprecation;
pub use document_schema::DocumentSchema;
pub use float_schema::FloatSchema;
pub use if_then_else_schema::IfThenElseSchema;
pub use integer_schema::IntegerSchema;
pub use local_date_schema::LocalDateSchema;
pub use local_date_time_schema::LocalDateTimeSchema;
pub use local_time_schema::LocalTimeSchema;
pub use not_schema::NotSchema;
pub use offset_date_time_schema::OffsetDateTimeSchema;
pub use one_of_schema::OneOfSchema;
pub use referable_schema::{
    CurrentSchema, Referable, ReferenceKind, is_online_url, resolve_and_collect_schemas,
    resolve_and_collect_schemas_in_scope, resolve_and_collect_schemas_with_errors,
    resolve_and_collect_schemas_with_errors_in_scope, resolve_json_pointer, resolve_schema_item,
    resolve_schema_item_in_scope,
};
pub use schema_context::{ResolvedFormatOrder, SchemaContext};
pub use schema_cycle_guard::{SchemaCycleGuard, SchemaVisits};
pub(crate) use schema_document_resources::{SchemaDocumentResources, resolve_schema_resource_uri};
pub use schema_view::*;
pub use semantic_schema::*;
pub use source_schema::{
    SchemaFormatRulesMap, SchemaLintRulesMap, SchemaOverridesMap, SourceSchema, SubSchemaLink,
    SubSchemaLinkMap,
};
pub use string_schema::StringSchema;
pub use table_schema::{Dependency, TableKeysOrderGroup, TableSchema, XTombiTableKeysOrder};
pub use tombi_accessor::{PatternAccessor, PatternAccessors, SchemaAccessor, SchemaAccessors};
pub use tombi_uri::{CatalogUri, SchemaUri};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderOverride<T: Copy> {
    pub target: Vec<PatternAccessor>,
    pub disabled: bool,
    pub order: Option<T>,
}

pub type ArrayOrderOverride = OrderOverride<tombi_x_keyword::ArrayValuesOrder>;
pub type TableOrderOverride = OrderOverride<tombi_x_keyword::TableKeysOrder>;

#[derive(Debug, Clone, PartialEq)]
pub struct DeprecatedOverride {
    pub target: Vec<PatternAccessor>,
    pub level: tombi_severity_level::SeverityLevelDefaultWarn,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeprecatedOverrides {
    inner: Vec<DeprecatedOverride>,
}

impl DeprecatedOverrides {
    pub fn find(&self, accessors: &[Accessor]) -> Option<&DeprecatedOverride> {
        find_best_pattern_match(&self.inner, accessors, |override_item| {
            &override_item.target
        })
    }
}

impl Extend<DeprecatedOverride> for DeprecatedOverrides {
    fn extend<I: IntoIterator<Item = DeprecatedOverride>>(&mut self, iter: I) {
        self.inner.extend(iter);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderOverrides<T: Copy> {
    inner: Vec<OrderOverride<T>>,
}

impl<T: Copy> Default for OrderOverrides<T> {
    fn default() -> Self {
        Self { inner: Vec::new() }
    }
}

impl<T: Copy> OrderOverrides<T> {
    pub fn push(&mut self, override_item: OrderOverride<T>) {
        self.inner.push(override_item);
    }

    pub fn find(&self, accessors: &[Accessor]) -> Option<&OrderOverride<T>> {
        find_best_pattern_match(&self.inner, accessors, |override_item| {
            &override_item.target
        })
    }
}

impl<T: Copy> Extend<OrderOverride<T>> for OrderOverrides<T> {
    fn extend<I: IntoIterator<Item = OrderOverride<T>>>(&mut self, iter: I) {
        self.inner.extend(iter);
    }
}

pub type ArrayOrderOverrides = OrderOverrides<tombi_x_keyword::ArrayValuesOrder>;
pub type TableOrderOverrides = OrderOverrides<tombi_x_keyword::TableKeysOrder>;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SchemaOverrides {
    pub deprecated: DeprecatedOverrides,
    pub array_values_order: ArrayOrderOverrides,
    pub table_keys_order: TableOrderOverrides,
}

pub type SchemaProperties =
    Arc<tokio::sync::RwLock<tombi_hashmap::IndexMap<SchemaAccessor, PropertySchema>>>;
pub type SchemaPatternProperties =
    Arc<tokio::sync::RwLock<tombi_hashmap::HashMap<String, PropertySchema>>>;
pub type SchemaItem = Arc<tokio::sync::RwLock<Referable<SchemaView>>>;
pub type SchemaMap = tombi_hashmap::HashMap<String, Referable<SchemaView>>;
pub type SchemaDefinitions = Arc<tokio::sync::RwLock<SchemaMap>>;
pub type SchemaAnchors = Arc<tokio::sync::RwLock<SchemaMap>>;
pub type SchemaDynamicAnchors = Arc<tokio::sync::RwLock<SchemaMap>>;
pub type AnchorCollector = SchemaMap;
pub type DynamicAnchorCollector = SchemaMap;
pub type ReferableSchemaViews = Arc<tokio::sync::RwLock<Vec<Referable<SchemaView>>>>;

pub(crate) fn pattern_match_score(
    pattern: &[PatternAccessor],
    accessors: &[Accessor],
) -> Option<usize> {
    if pattern.len() != accessors.len() {
        return None;
    }

    let mut exact_count = 0;
    for (expected, actual) in pattern.iter().zip(accessors) {
        match (expected, actual) {
            (PatternAccessor::Key(expected_key), Accessor::Key(actual_key)) => {
                if expected_key != actual_key {
                    return None;
                }
                exact_count += 1;
            }
            (PatternAccessor::AnyKey, Accessor::Key(_)) => {}
            (PatternAccessor::AnyIndex, Accessor::Index(_)) => {}
            (PatternAccessor::Index(expected_index), Accessor::Index(actual_index)) => {
                if expected_index != actual_index {
                    return None;
                }
                exact_count += 1;
            }
            _ => return None,
        }
    }

    Some(exact_count)
}

fn find_best_pattern_match<'a, T>(
    items: &'a [T],
    accessors: &[Accessor],
    pattern: impl Fn(&'a T) -> &'a [PatternAccessor],
) -> Option<&'a T> {
    let mut best_item = None;
    let mut best_score = None;

    for item in items {
        let Some(score) = pattern_match_score(pattern(item), accessors) else {
            continue;
        };

        if best_score.is_none_or(|best_score| score > best_score) {
            best_item = Some(item);
            best_score = Some(score);
        }
    }

    best_item
}

pub trait CompositeSchema {
    fn title(&self) -> Option<String>;
    fn description(&self) -> Option<String>;
    fn schemas(&self) -> &ReferableSchemaViews;
}

impl CompositeSchema for OneOfSchema {
    fn title(&self) -> Option<String> {
        self.title.clone()
    }

    fn description(&self) -> Option<String> {
        self.description.clone()
    }

    fn schemas(&self) -> &ReferableSchemaViews {
        &self.schemas
    }
}

impl CompositeSchema for AnyOfSchema {
    fn title(&self) -> Option<String> {
        self.title.clone()
    }

    fn description(&self) -> Option<String> {
        self.description.clone()
    }

    fn schemas(&self) -> &ReferableSchemaViews {
        &self.schemas
    }
}

impl CompositeSchema for AllOfSchema {
    fn title(&self) -> Option<String> {
        self.title.clone()
    }

    fn description(&self) -> Option<String> {
        self.description.clone()
    }

    fn schemas(&self) -> &ReferableSchemaViews {
        &self.schemas
    }
}

pub(crate) fn referable_from_schema_value(
    value: &tombi_json::ValueNode,
    string_formats: Option<&[tombi_x_keyword::StringFormat]>,
    dialect: Option<crate::JsonSchemaDialect>,
    anchor_collector: Option<&mut AnchorCollector>,
    dynamic_anchor_collector: Option<&mut DynamicAnchorCollector>,
) -> Option<Referable<SchemaView>> {
    match value {
        tombi_json::ValueNode::Object(object) => {
            // A non-fragment `$id` starts a new schema resource. Match `$defs` handling:
            // expose it as a `$ref` to that identity so resolve() loads the embedded
            // DocumentSchema (correct base / anchors / definitions) instead of an
            // inline Resolved with `schema_base_uri: None` that would inherit the parent.
            if let Some(id) = object.get("$id").and_then(tombi_json::ValueNode::as_str)
                && id
                    .split_once('#')
                    .is_none_or(|(_, fragment)| fragment.is_empty())
            {
                let reference = id
                    .split_once('#')
                    .map(|(base, _)| base.to_string())
                    .unwrap_or_else(|| id.to_string());
                return Some(Referable::Ref {
                    reference,
                    kind: ReferenceKind::Ref,
                    semantic_schema: None,
                    title: None,
                    description: None,
                    default: None,
                    examples: None,
                    deprecation: None,
                });
            }
            Referable::<SchemaView>::new(
                object,
                string_formats,
                dialect,
                anchor_collector,
                dynamic_anchor_collector,
            )
        }
        tombi_json::ValueNode::Bool(bool) => Some(Referable::Resolved {
            schema_base_uri: None,
            value: Arc::new(bool_schema_view(bool.value, bool.span)),
            semantic_schema: SemanticSchema::from_value_node(value, dialect).map(Arc::new),
        }),
        _ => None,
    }
}

pub(crate) fn schema_item_from_schema_value(
    value: &tombi_json::ValueNode,
    string_formats: Option<&[tombi_x_keyword::StringFormat]>,
    dialect: Option<crate::JsonSchemaDialect>,
    anchor_collector: Option<&mut AnchorCollector>,
    dynamic_anchor_collector: Option<&mut DynamicAnchorCollector>,
) -> Option<SchemaItem> {
    referable_from_schema_value(
        value,
        string_formats,
        dialect,
        anchor_collector,
        dynamic_anchor_collector,
    )
    .map(|schema| Arc::new(tokio::sync::RwLock::new(schema)))
}

pub(crate) fn schema_item_from_schema_value_for_type(
    value: &tombi_json::ValueNode,
    instance_type: SchemaType,
    string_formats: Option<&[tombi_x_keyword::StringFormat]>,
    dialect: Option<crate::JsonSchemaDialect>,
    anchor_collector: Option<&mut AnchorCollector>,
    dynamic_anchor_collector: Option<&mut DynamicAnchorCollector>,
) -> Option<SchemaItem> {
    let mut referable = referable_from_schema_value(
        value,
        string_formats,
        dialect,
        anchor_collector,
        dynamic_anchor_collector,
    )?;
    if let Referable::Resolved {
        value,
        semantic_schema: Some(semantic_schema),
        ..
    } = &mut referable
        && let Some(projected) = semantic_schema.schema_view_for_type(instance_type, string_formats)
    {
        *value = Arc::new(projected);
    }
    Some(Arc::new(tokio::sync::RwLock::new(referable)))
}

pub(crate) fn bool_schema_view(allow: bool, span: tombi_text::Span) -> SchemaView {
    if allow {
        SchemaView::Anything(AnythingSchema {
            title: None,
            description: None,
            span,
        })
    } else {
        SchemaView::Nothing(span)
    }
}

type AdjacentApplicators = (
    Option<Box<OneOfSchema>>,
    Option<Box<AnyOfSchema>>,
    Option<Box<AllOfSchema>>,
    Option<Box<NotSchema>>,
);

/// [`adjacent_applicators`] for the schemas of scalar values, which have no
/// field of their own for `if` / `then` / `else`. A conditional that no
/// `oneOf` / `anyOf` / `allOf` already carries is held by an empty `allOf`.
pub(crate) fn scalar_adjacent_applicators(
    object: &tombi_json::ObjectNode,
    string_formats: Option<&[tombi_x_keyword::StringFormat]>,
    dialect: Option<crate::JsonSchemaDialect>,
    mut anchor_collector: Option<&mut AnchorCollector>,
    mut dynamic_anchor_collector: Option<&mut DynamicAnchorCollector>,
) -> AdjacentApplicators {
    let (one_of, any_of, mut all_of, not) = adjacent_applicators(
        object,
        string_formats,
        dialect,
        anchor_collector.as_deref_mut(),
        dynamic_anchor_collector.as_deref_mut(),
    );
    if one_of.is_none() && any_of.is_none() && all_of.is_none() && object.get("if").is_some() {
        let conditional = AllOfSchema {
            span: object.span,
            if_then_else: IfThenElseSchema::new(
                object,
                string_formats,
                dialect,
                anchor_collector,
                dynamic_anchor_collector,
            )
            .map(Box::new),
            ..Default::default()
        };
        all_of = Some(Box::new(conditional));
    }
    (one_of, any_of, all_of, not)
}

pub(crate) fn adjacent_applicators(
    object: &tombi_json::ObjectNode,
    string_formats: Option<&[tombi_x_keyword::StringFormat]>,
    dialect: Option<crate::JsonSchemaDialect>,
    mut anchor_collector: Option<&mut AnchorCollector>,
    mut dynamic_anchor_collector: Option<&mut DynamicAnchorCollector>,
) -> AdjacentApplicators {
    let one_of = object
        .get("oneOf")
        .is_some()
        .then(|| {
            OneOfSchema::new(
                object,
                string_formats,
                dialect,
                anchor_collector.as_deref_mut(),
                dynamic_anchor_collector.as_deref_mut(),
            )
        })
        .map(Box::new);
    let any_of = object
        .get("anyOf")
        .is_some()
        .then(|| {
            AnyOfSchema::new(
                object,
                string_formats,
                dialect,
                anchor_collector.as_deref_mut(),
                dynamic_anchor_collector.as_deref_mut(),
            )
        })
        .map(Box::new);
    let all_of = object
        .get("allOf")
        .is_some()
        .then(|| {
            AllOfSchema::new(
                object,
                string_formats,
                dialect,
                anchor_collector.as_deref_mut(),
                dynamic_anchor_collector.as_deref_mut(),
            )
        })
        .map(Box::new);
    let not = NotSchema::new(
        object,
        string_formats,
        dialect,
        anchor_collector,
        dynamic_anchor_collector,
    )
    .map(Box::new);

    (one_of, any_of, all_of, not)
}

pub(crate) fn update_named_anchors(
    object: &tombi_json::ObjectNode,
    referable: &Referable<SchemaView>,
    dialect: Option<crate::JsonSchemaDialect>,
    mut anchor_collector: Option<&mut AnchorCollector>,
    mut dynamic_anchor_collector: Option<&mut DynamicAnchorCollector>,
) {
    if crate::supports_keyword(dialect, "$anchor")
        && let Some(anchor) = object
            .get("$anchor")
            .and_then(|value| value.as_str())
            .filter(|anchor| is_plain_name_fragment(anchor))
        && let Some(anchor_collector) = anchor_collector.as_deref_mut()
    {
        anchor_collector
            .entry(format!("#{anchor}"))
            .or_insert_with(|| referable.clone());
    }
    // Draft-07 location-independent identifiers: `$id` with a plain-name fragment.
    if dialect == Some(crate::JsonSchemaDialect::Draft07)
        && let Some(id) = object.get("$id").and_then(|value| value.as_str())
        && let Some(fragment) = id.strip_prefix('#')
        && is_plain_name_fragment(fragment)
        && let Some(anchor_collector) = anchor_collector
    {
        anchor_collector
            .entry(format!("#{fragment}"))
            .or_insert_with(|| referable.clone());
    }
    if crate::supports_keyword(dialect, "$dynamicAnchor")
        && let Some(dynamic_anchor) = object
            .get("$dynamicAnchor")
            .and_then(|value| value.as_str())
            .filter(|dynamic_anchor| is_plain_name_fragment(dynamic_anchor))
        && let Some(dynamic_anchor_collector) = dynamic_anchor_collector.as_deref_mut()
    {
        dynamic_anchor_collector
            .entry(format!("#{dynamic_anchor}"))
            .or_insert_with(|| referable.clone());
    }
    if crate::supports_keyword(dialect, "$recursiveAnchor")
        && object
            .get("$recursiveAnchor")
            .and_then(|value| value.as_bool())
            == Some(true)
        && let Some(dynamic_anchor_collector) = dynamic_anchor_collector
    {
        dynamic_anchor_collector
            .entry("#".to_string())
            .or_insert_with(|| referable.clone());
    }
}

#[inline]
fn is_plain_name_fragment(fragment: &str) -> bool {
    !fragment.is_empty() && !fragment.contains('/')
}

#[derive(Debug, Clone)]
pub struct PropertySchema {
    pub key_span: tombi_text::Span,
    pub property_schema: Referable<SchemaView>,
}

#[derive(Debug, Clone)]
pub struct Schema {
    pub title: Option<String>,
    pub description: Option<String>,
    pub deprecated_lint_level: Option<tombi_severity_level::SeverityLevelDefaultWarn>,
    pub format_rules: Option<tombi_config::SchemaFormatRules>,
    pub lint_rules: Option<tombi_config::SchemaLintRules>,
    pub overrides: SchemaOverrides,
    pub toml_version: Option<tombi_config::TomlVersion>,
    pub strict: Option<tombi_schema_type::BoolDefaultTrue>,
    pub schema_uri: tombi_uri::SchemaUri,
    pub catalog_uri: Option<Arc<tombi_uri::CatalogUri>>,
    pub include: Vec<String>,
    pub exclude: Option<Vec<String>>,
    pub sub_root_accessors: Option<Vec<PatternAccessor>>,
}

pub trait FindSchemaCandidates {
    fn find_schema_candidates<'a: 'b, 'b>(
        &'a self,
        accessors: &'a [Accessor],
        schema_base_uri: &'a SchemaUri,
        definitions: &'a SchemaDefinitions,
        strict: Option<tombi_schema_type::BoolDefaultTrue>,
        schema_store: &'a SchemaStore,
    ) -> tombi_future::BoxFuture<'b, (Vec<SchemaView>, Vec<crate::Error>)>;
}
