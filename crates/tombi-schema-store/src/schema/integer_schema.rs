use super::{AllOfSchema, AnyOfSchema, NotSchema, OneOfSchema};

#[derive(Debug, Default, Clone)]
pub struct IntegerSchema {
    pub title: Option<String>,
    pub description: Option<String>,
    pub span: tombi_text::Span,
    pub minimum: Option<tombi_json::Number>,
    pub maximum: Option<tombi_json::Number>,
    pub exclusive_minimum: Option<tombi_json::Number>,
    pub exclusive_maximum: Option<tombi_json::Number>,
    pub multiple_of: Option<tombi_json::Number>,
    pub r#enum: Option<Vec<i64>>,
    pub default: Option<i64>,
    pub const_value: Option<i64>,
    pub examples: Option<Vec<i64>>,
    pub deprecation: Option<crate::Deprecation>,
    pub one_of: Option<Box<OneOfSchema>>,
    pub any_of: Option<Box<AnyOfSchema>>,
    pub all_of: Option<Box<AllOfSchema>>,
    pub not: Option<Box<NotSchema>>,
}

impl IntegerSchema {
    pub fn new(
        object: &tombi_json::ObjectNode,
        string_formats: Option<&[tombi_x_keyword::StringFormat]>,
        dialect: Option<crate::JsonSchemaDialect>,
        anchor_collector: Option<&mut crate::AnchorCollector>,
        dynamic_anchor_collector: Option<&mut crate::DynamicAnchorCollector>,
    ) -> Self {
        let (one_of, any_of, all_of, not) = crate::scalar_adjacent_applicators(
            object,
            string_formats,
            dialect,
            anchor_collector,
            dynamic_anchor_collector,
        );
        Self {
            title: object
                .get("title")
                .and_then(|v| v.as_str().map(|s| s.to_string())),
            description: object
                .get("description")
                .and_then(|v| v.as_str().map(|s| s.to_string())),
            minimum: number_limit(object, "minimum"),
            maximum: number_limit(object, "maximum"),
            exclusive_minimum: number_limit(object, "exclusiveMinimum"),
            exclusive_maximum: number_limit(object, "exclusiveMaximum"),
            multiple_of: number_limit(object, "multipleOf"),
            r#enum: object
                .get("enum")
                .and_then(|v| v.as_array())
                .map(|v| v.items.iter().filter_map(|v| v.as_i64()).collect()),
            default: object.get("default").and_then(|v| v.as_i64()),
            const_value: object.get("const").and_then(|v| v.as_i64()),
            examples: object
                .get("examples")
                .and_then(|v| v.as_array())
                .map(|v| v.items.iter().filter_map(|v| v.as_i64()).collect()),
            deprecation: crate::Deprecation::new(object),
            one_of,
            any_of,
            all_of,
            not,
            span: object.span,
        }
    }

    pub fn value_type(&self) -> crate::ValueType {
        crate::ValueType::Integer
    }

    pub fn deprecated(&self) -> Option<bool> {
        self.deprecation.as_ref().map(|_| true)
    }
}

/// Keeps fractional limits, which are valid for integers too.
fn number_limit(object: &tombi_json::ObjectNode, keyword: &str) -> Option<tombi_json::Number> {
    match object.get(keyword)? {
        tombi_json::ValueNode::Number(number) => Some(number.value.clone()),
        _ => None,
    }
}
