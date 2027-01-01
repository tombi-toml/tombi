mod error;

use itertools::Either;
use serde::Serialize;
use tombi_formatter::FormatOptions;
use tombi_schema_store::SchemaStore;
use tombi_toml_version::TomlVersion;
use typed_builder::TypedBuilder;

use crate::document::ToTomlString;
pub use error::Error;

/// Serialize the given data structure as a TOML string.
///
/// # Examples
///
/// ```
/// use serde::Serialize;
/// use tokio;
///
/// #[derive(Serialize)]
/// struct Config {
///     ip: String,
///     port: u16,
///     keys: Vec<String>,
/// }
///
/// #[tokio::main]
/// async fn main() {
///     let config = Config {
///         ip: "127.0.0.1".to_string(),
///         port: 8080,
///         keys: vec!["key1".to_string(), "key2".to_string()],
///     };
///
///     let toml = serde_tombi::to_string_async(&config).await.unwrap();
/// }
/// ```
pub async fn to_string_async<T>(value: &T) -> Result<String, crate::ser::Error>
where
    T: Serialize,
{
    Serializer::new().to_string_async(value).await
}

/// Serialize the given data structure as a TOML Document.
pub fn to_document<T>(value: &T) -> Result<crate::Document, crate::ser::Error>
where
    T: Serialize,
{
    Serializer::new().to_document(value)
}

// Actual serializer implementation
#[derive(TypedBuilder)]
pub struct Serializer<'a> {
    #[builder(default, setter(into, strip_option))]
    config: Option<&'a tombi_config::Config>,

    #[builder(default, setter(into, strip_option))]
    config_path: Option<&'a std::path::Path>,

    #[builder(default, setter(into, strip_option))]
    source_path: Option<&'a std::path::Path>,

    #[builder(default, setter(into, strip_option))]
    schema_store: Option<&'a tombi_schema_store::SchemaStore>,
}

impl Default for Serializer<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl Serializer<'_> {
    pub const fn new() -> Self {
        Self {
            config: None,
            config_path: None,
            source_path: None,
            schema_store: None,
        }
    }

    pub fn to_document<T>(&self, value: &T) -> Result<tombi_document::Document, crate::ser::Error>
    where
        T: Serialize,
    {
        match value.serialize(&mut ValueSerializer { accessors: &[] }) {
            Ok(Some(tombi_document::Value::Table(table))) => {
                Ok(tombi_document::Document::from(table))
            }
            Ok(Some(value)) => Err(crate::ser::Error::RootMustBeTable(value.kind())),
            Ok(None) => Ok(tombi_document::Document::new()),
            Err(error) => Err(crate::ser::Error::Serde(error.to_string())),
        }
    }

    #[cfg(not(feature = "wasm"))]
    pub fn to_string<T>(&self, value: &T) -> Result<String, crate::ser::Error>
    where
        T: Serialize,
    {
        tokio::runtime::Runtime::new()?.block_on(self.to_string_async(value))
    }

    pub async fn to_string_async<T>(&self, value: &T) -> Result<String, crate::ser::Error>
    where
        T: Serialize,
    {
        let document = to_document(value)?;
        let mut toml_text = std::string::String::new();
        document.to_toml_string(&mut toml_text, &[]);

        let format_options = FormatOptions::default();

        let owned_schema_store;
        let schema_store = match self.schema_store {
            Some(schema_store) => schema_store,
            None => {
                let loaded_config;
                let (config, config_path) = match self.config {
                    Some(config) => (config, self.config_path),
                    None => {
                        loaded_config = crate::config::load_with_path(
                            std::env::current_dir().ok(),
                            tombi_schema_store::http_client(
                                tombi_schema_store::HttpClientOptions::default(),
                            )
                            .as_ref(),
                        )
                        .await?;
                        (&loaded_config.0, loaded_config.1.as_deref())
                    }
                };
                let schema_options = config.schema.as_ref();
                owned_schema_store = SchemaStore::new_with_options(tombi_schema_store::Options {
                    strict: schema_options.and_then(|schema| schema.strict()),
                    format: schema_options.and_then(|schema| schema.format.clone()),
                    lint: schema_options.and_then(|schema| schema.lint.clone()),
                    ..Default::default()
                });
                owned_schema_store.load_config(config, config_path).await?;
                &owned_schema_store
            }
        };

        let formatter = tombi_formatter::Formatter::new(
            TomlVersion::default(),
            &format_options,
            self.source_path.map(Either::Right),
            schema_store,
        );

        match formatter.format(&toml_text).await {
            Ok(formatted) => Ok(formatted),
            Err(errors) => {
                log::trace!("toml_text:\n{}", toml_text);
                log::trace!("errors: {:?}", errors);
                unreachable!("Document must be valid TOML.")
            }
        }
    }
}

pub struct ValueSerializer<'a> {
    accessors: &'a [tombi_schema_store::Accessor],
}

impl<'a> serde::Serializer for &'a mut ValueSerializer<'a> {
    type Ok = Option<tombi_document::Value>;
    type Error = crate::ser::Error;
    type SerializeSeq = SerializeArray<'a>;
    type SerializeTuple = SerializeArray<'a>;
    type SerializeTupleStruct = SerializeArray<'a>;
    type SerializeTupleVariant = SerializeVariant<SerializeArray<'a>>;
    type SerializeMap = SerializeTable<'a>;
    type SerializeStruct = SerializeTable<'a>;
    type SerializeStructVariant = SerializeVariant<SerializeTable<'a>>;

    // Basic type serialization
    fn serialize_bool(self, v: bool) -> Result<Self::Ok, Self::Error> {
        Ok(Some(tombi_document::Value::Boolean(
            tombi_document::Boolean::new(v),
        )))
    }

    fn serialize_i8(self, v: i8) -> Result<Self::Ok, Self::Error> {
        self.serialize_i64(v as i64)
    }

    fn serialize_i16(self, v: i16) -> Result<Self::Ok, Self::Error> {
        self.serialize_i64(v as i64)
    }

    fn serialize_i32(self, v: i32) -> Result<Self::Ok, Self::Error> {
        self.serialize_i64(v as i64)
    }

    fn serialize_i64(self, v: i64) -> Result<Self::Ok, Self::Error> {
        Ok(Some(tombi_document::Value::Integer(
            tombi_document::Integer::new(v),
        )))
    }

    fn serialize_u8(self, v: u8) -> Result<Self::Ok, Self::Error> {
        self.serialize_i64(v as i64)
    }

    fn serialize_u16(self, v: u16) -> Result<Self::Ok, Self::Error> {
        self.serialize_i64(v as i64)
    }

    fn serialize_u32(self, v: u32) -> Result<Self::Ok, Self::Error> {
        self.serialize_i64(v as i64)
    }

    fn serialize_u64(self, v: u64) -> Result<Self::Ok, Self::Error> {
        let v = i64::try_from(v).map_err(|_| crate::ser::Error::IntegerOutOfRange(v))?;
        self.serialize_i64(v)
    }

    fn serialize_f32(self, v: f32) -> Result<Self::Ok, Self::Error> {
        self.serialize_f64(v as f64)
    }

    fn serialize_f64(self, v: f64) -> Result<Self::Ok, Self::Error> {
        Ok(Some(tombi_document::Value::Float(
            tombi_document::Float::new(v),
        )))
    }

    fn serialize_char(self, v: char) -> Result<Self::Ok, Self::Error> {
        self.serialize_str(&v.to_string())
    }

    fn serialize_str(self, v: &str) -> Result<Self::Ok, Self::Error> {
        Ok(Some(tombi_document::Value::String(
            tombi_document::String::new(tombi_document::StringKind::BasicString, v.to_string()),
        )))
    }

    fn serialize_bytes(self, _: &[u8]) -> Result<Self::Ok, Self::Error> {
        Err(crate::ser::Error::TomlMustBeUtf8)
    }

    fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
        Ok(None)
    }

    fn serialize_some<T>(self, value: &T) -> Result<Self::Ok, Self::Error>
    where
        T: ?Sized + Serialize,
    {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
        Err(crate::ser::Error::SerializeUnit)
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<Self::Ok, Self::Error> {
        Err(crate::ser::Error::SerializeUnitStruct)
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
    ) -> Result<Self::Ok, Self::Error> {
        self.serialize_str(variant)
    }

    fn serialize_newtype_struct<T>(
        self,
        name: &'static str,
        value: &T,
    ) -> Result<Self::Ok, Self::Error>
    where
        T: ?Sized + Serialize,
    {
        match name {
            tombi_date_time::OFFSET_DATE_TIME_NEWTYPE_NAME => value
                .serialize(DateTimeSerializer::new(self.accessors))
                .map(|dt| Some(tombi_document::Value::OffsetDateTime(dt))),
            tombi_date_time::LOCAL_DATE_TIME_NEWTYPE_NAME => value
                .serialize(DateTimeSerializer::new(self.accessors))
                .map(|dt| Some(tombi_document::Value::LocalDateTime(dt))),
            tombi_date_time::LOCAL_DATE_NEWTYPE_NAME => value
                .serialize(DateTimeSerializer::new(self.accessors))
                .map(|dt| Some(tombi_document::Value::LocalDate(dt))),
            tombi_date_time::LOCAL_TIME_NEWTYPE_NAME => value
                .serialize(DateTimeSerializer::new(self.accessors))
                .map(|dt| Some(tombi_document::Value::LocalTime(dt))),
            crate::private::INLINE_NEWTYPE_NAME => {
                let Some(mut value) = value.serialize(&mut ValueSerializer {
                    accessors: self.accessors,
                })?
                else {
                    return Ok(None);
                };

                force_inline(&mut value);
                Ok(Some(value))
            }
            _ => value.serialize(self),
        }
    }

    fn serialize_newtype_variant<T>(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Self::Ok, Self::Error>
    where
        T: ?Sized + Serialize,
    {
        // Without a value there is nothing to write the variant with.
        let Some(value) = value.serialize(&mut ValueSerializer {
            accessors: self.accessors,
        })?
        else {
            let mut accessors = self.accessors.to_vec();
            accessors.push(tombi_schema_store::Accessor::Key(variant.to_string()));

            return Err(crate::ser::Error::ValueRequired(
                tombi_schema_store::Accessors::from(accessors),
            ));
        };
        Ok(Some(variant_table(variant, value)))
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
        Ok(SerializeArray {
            accessors: self.accessors,
            values: match len {
                Some(len) => Vec::with_capacity(len),
                None => Vec::new(),
            },
        })
    }

    fn serialize_tuple(self, len: usize) -> Result<Self::SerializeTuple, Self::Error> {
        Ok(SerializeArray {
            accessors: self.accessors,
            values: Vec::with_capacity(len),
        })
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleStruct, Self::Error> {
        Ok(SerializeArray {
            accessors: self.accessors,
            values: Vec::with_capacity(len),
        })
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleVariant, Self::Error> {
        Ok(SerializeVariant {
            variant,
            content: self.serialize_tuple(len)?,
        })
    }

    fn serialize_map(self, len: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        Ok(SerializeTable {
            accessors: self.accessors,
            key: None,
            key_values: match len {
                Some(len) => Vec::with_capacity(len),
                None => Vec::new(),
            },
        })
    }

    fn serialize_struct(
        self,
        _name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        Ok(SerializeTable {
            accessors: self.accessors,
            key: None,
            key_values: Vec::with_capacity(len),
        })
    }

    fn serialize_struct_variant(
        self,
        name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStructVariant, Self::Error> {
        Ok(SerializeVariant {
            variant,
            content: self.serialize_struct(name, len)?,
        })
    }
}

/// Writes the content of an enum variant under the name of the variant,
/// which is what deserializing an externally tagged enum expects.
fn variant_table(variant: &'static str, content: tombi_document::Value) -> tombi_document::Value {
    let mut table = tombi_document::Table::new(tombi_document::TableKind::Table);
    table.insert(
        tombi_document::Key::from(tombi_document::String::new(
            tombi_document::StringKind::BasicString,
            variant.to_string(),
        )),
        content,
    );
    tombi_document::Value::Table(table)
}

// Enum variant serialization
pub struct SerializeVariant<T> {
    variant: &'static str,
    content: T,
}

// Sequence serialization
pub struct SerializeArray<'a> {
    accessors: &'a [tombi_schema_store::Accessor],
    values: Vec<tombi_document::Value>,
}

impl serde::ser::SerializeSeq for SerializeArray<'_> {
    type Ok = Option<tombi_document::Value>;
    type Error = crate::ser::Error;

    fn serialize_element<T>(&mut self, value: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        let Some(value) = value.serialize(&mut ValueSerializer {
            accessors: self.accessors,
        })?
        else {
            let mut accessors = self.accessors.to_vec();
            accessors.push(tombi_schema_store::Accessor::Index(self.values.len()));

            return Err(crate::ser::Error::ArrayValueRequired(
                tombi_schema_store::Accessors::from(accessors),
            ));
        };
        self.values.push(value);

        Ok(())
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        // `[[key]]` can only express a non-empty array whose values are all tables.
        let is_array_of_table = !self.values.is_empty()
            && self
                .values
                .iter()
                .all(|value| matches!(value, tombi_document::Value::Table(_)));

        let mut array = tombi_document::Array::new(if is_array_of_table {
            tombi_document::ArrayKind::ArrayOfTable
        } else {
            tombi_document::ArrayKind::Array
        });
        for mut value in self.values {
            if !is_array_of_table {
                force_inline(&mut value);
            }
            array.push(value);
        }
        Ok(Some(tombi_document::Value::Array(array)))
    }
}

impl serde::ser::SerializeTuple for SerializeArray<'_> {
    type Ok = Option<tombi_document::Value>;
    type Error = crate::ser::Error;

    #[inline]
    fn serialize_element<T>(&mut self, value: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        serde::ser::SerializeSeq::serialize_element(self, value)
    }

    #[inline]
    fn end(self) -> Result<Self::Ok, Self::Error> {
        serde::ser::SerializeSeq::end(self)
    }
}

impl serde::ser::SerializeTupleStruct for SerializeArray<'_> {
    type Ok = Option<tombi_document::Value>;
    type Error = crate::ser::Error;

    fn serialize_field<T>(&mut self, value: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        serde::ser::SerializeSeq::serialize_element(self, value)
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        serde::ser::SerializeSeq::end(self)
    }
}

impl serde::ser::SerializeTupleVariant for SerializeVariant<SerializeArray<'_>> {
    type Ok = Option<tombi_document::Value>;
    type Error = crate::ser::Error;

    fn serialize_field<T>(&mut self, value: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        serde::ser::SerializeSeq::serialize_element(&mut self.content, value)
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        let content = serde::ser::SerializeSeq::end(self.content)?;
        Ok(content.map(|content| variant_table(self.variant, content)))
    }
}

fn force_inline(value: &mut tombi_document::Value) {
    match value {
        tombi_document::Value::Table(table) => {
            *table.kind_mut() = tombi_document::TableKind::InlineTable;
            for child in table.key_values_mut().values_mut() {
                force_inline(child);
            }
        }
        tombi_document::Value::Array(array) => {
            *array.kind_mut() = tombi_document::ArrayKind::Array;
            for child in array.values_mut() {
                force_inline(child);
            }
        }
        _ => {}
    }
}

// Map serialization
pub struct SerializeTable<'a> {
    accessors: &'a [tombi_schema_store::Accessor],
    key: Option<tombi_document::Key>,
    key_values: Vec<(tombi_document::Key, tombi_document::Value)>,
}

impl serde::ser::SerializeMap for SerializeTable<'_> {
    type Ok = Option<tombi_document::Value>;
    type Error = crate::ser::Error;

    fn serialize_key<T>(&mut self, key: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        // Keys must be converted to strings
        match key.serialize(&mut ValueSerializer {
            accessors: self.accessors,
        }) {
            Ok(Some(tombi_document::Value::String(string))) => {
                self.key = Some(tombi_document::Key::from(string));
                Ok(())
            }
            Ok(Some(value)) => {
                self.key = None;
                Err(crate::ser::Error::KeyMustBeString(
                    tombi_schema_store::Accessors::from(self.accessors.to_vec()),
                    value.kind(),
                ))
            }
            Ok(None) => {
                self.key = None;
                Err(crate::ser::Error::KeyRequired(
                    tombi_schema_store::Accessors::from(self.accessors.to_vec()),
                ))
            }
            Err(error) => {
                self.key = None;
                Err(error)
            }
        }
    }

    fn serialize_value<T>(&mut self, value: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        let Some(key) = self.key.take() else {
            return Err(crate::ser::Error::KeyRequired(
                tombi_schema_store::Accessors::from(self.accessors.to_vec()),
            ));
        };
        let Some(value) = value.serialize(&mut ValueSerializer {
            accessors: self.accessors,
        })?
        else {
            self.key = None;
            return Ok(());
        };

        self.key_values.push((key, value));
        Ok(())
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        let mut table = tombi_document::Table::new(tombi_document::TableKind::Table);
        for (key, value) in self.key_values {
            table.insert(key, value);
        }
        Ok(Some(tombi_document::Value::Table(table)))
    }
}

impl serde::ser::SerializeStruct for SerializeTable<'_> {
    type Ok = Option<tombi_document::Value>;
    type Error = crate::ser::Error;

    #[inline]
    fn serialize_field<T>(&mut self, key: &'static str, value: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        serde::ser::SerializeMap::serialize_entry(self, key, value)
    }

    #[inline]
    fn end(self) -> Result<Self::Ok, Self::Error> {
        serde::ser::SerializeMap::end(self)
    }
}

impl serde::ser::SerializeStructVariant for SerializeVariant<SerializeTable<'_>> {
    type Ok = Option<tombi_document::Value>;
    type Error = crate::ser::Error;

    #[inline]
    fn serialize_field<T>(&mut self, key: &'static str, value: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        serde::ser::SerializeStruct::serialize_field(&mut self.content, key, value)
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        let content = serde::ser::SerializeStruct::end(self.content)?;
        Ok(content.map(|content| variant_table(self.variant, content)))
    }
}

struct DateTimeSerializer<'a, T> {
    accessors: &'a [tombi_schema_store::Accessor],
    _marker: std::marker::PhantomData<T>,
}

impl<'a, T> DateTimeSerializer<'a, T> {
    fn new(accessors: &'a [tombi_schema_store::Accessor]) -> Self {
        Self {
            accessors,
            _marker: std::marker::PhantomData,
        }
    }
}

impl<T> serde::ser::Serializer for DateTimeSerializer<'_, T>
where
    T: std::str::FromStr,
    T::Err: Into<tombi_date_time::parse::Error>,
{
    type Ok = T;
    type Error = crate::ser::Error;
    type SerializeSeq = serde::ser::Impossible<Self::Ok, Self::Error>;
    type SerializeTuple = serde::ser::Impossible<Self::Ok, Self::Error>;
    type SerializeTupleStruct = serde::ser::Impossible<Self::Ok, Self::Error>;
    type SerializeTupleVariant = serde::ser::Impossible<Self::Ok, Self::Error>;
    type SerializeMap = serde::ser::Impossible<Self::Ok, Self::Error>;
    type SerializeStruct = serde::ser::Impossible<Self::Ok, Self::Error>;
    type SerializeStructVariant = serde::ser::Impossible<Self::Ok, Self::Error>;

    fn serialize_str(self, s: &str) -> Result<Self::Ok, Self::Error> {
        match s.parse::<T>() {
            Ok(value) => Ok(value),
            Err(err) => Err(crate::ser::Error::DateTimeParseFailed {
                accessors: tombi_schema_store::Accessors::from(self.accessors.to_vec()),
                error: err.into(),
            }),
        }
    }

    fn serialize_bool(self, _v: bool) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_i8(self, _v: i8) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_i16(self, _v: i16) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_i32(self, _v: i32) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_i64(self, _v: i64) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_u8(self, _v: u8) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_u16(self, _v: u16) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_u32(self, _v: u32) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_u64(self, _v: u64) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_f32(self, _v: f32) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_f64(self, _v: f64) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_char(self, _v: char) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_bytes(self, _v: &[u8]) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_some<V>(self, _v: &V) -> Result<Self::Ok, Self::Error>
    where
        V: ?Sized + Serialize,
    {
        unreachable!()
    }

    fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
    ) -> Result<Self::Ok, Self::Error> {
        unreachable!()
    }

    fn serialize_newtype_struct<V>(
        self,
        _name: &'static str,
        _value: &V,
    ) -> Result<Self::Ok, Self::Error>
    where
        V: ?Sized + Serialize,
    {
        unreachable!()
    }

    fn serialize_newtype_variant<V>(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _value: &V,
    ) -> Result<Self::Ok, Self::Error>
    where
        V: ?Sized + Serialize,
    {
        unreachable!()
    }

    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
        unreachable!()
    }

    fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, Self::Error> {
        unreachable!()
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleStruct, Self::Error> {
        unreachable!()
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleVariant, Self::Error> {
        unreachable!()
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        unreachable!()
    }

    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        unreachable!()
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, Self::Error> {
        unreachable!()
    }
}
#[cfg(test)]
mod tests {

    use super::*;
    use jiff::Timestamp;
    use serde::Serialize;
    use tombi_test_lib::toml_text_assert_eq;

    #[tokio::test]
    async fn test_serialize_struct() {
        #[derive(Serialize)]
        struct Test {
            int: i32,
            float: f64,
            string: String,
            bool: bool,
            opt: Option<String>,
        }

        let test = Test {
            int: 42,
            float: std::f64::consts::PI,
            string: "hello".to_string(),
            bool: true,
            opt: Some("optional".to_string()),
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"
int = 42
float = 3.141592653589793
string = "hello"
bool = true
opt = "optional"
"#;

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_serialize_nested_struct() {
        tombi_test_lib::init_log();

        #[derive(Serialize)]
        struct Nested {
            value: String,
        }

        #[derive(Serialize)]
        struct Test {
            nested: Nested,
            simple_value: i32,
        }

        let test = Test {
            nested: Nested {
                value: "nested value".to_string(),
            },
            simple_value: 42,
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"
simple_value = 42

[nested]
value = "nested value"
"#;

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_serialize_array() {
        #[derive(Serialize)]
        struct SimpleArrayTest {
            values: Vec<i32>,
        }

        let test = SimpleArrayTest {
            values: vec![1, 2, 3],
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"values = [1, 2, 3]"#;

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_serialize_map() {
        #[derive(Serialize)]
        struct MapTest {
            string_map: tombi_hashmap::IndexMap<String, String>,
            int_map: tombi_hashmap::IndexMap<String, i32>,
        }

        let test = MapTest {
            string_map: tombi_hashmap::indexmap! {
                "key1".to_string() => "value1".to_string(),
                "key2".to_string() => "value2".to_string(),
            },
            int_map: tombi_hashmap::indexmap! {
                "one".to_string() => 1,
                "two".to_string() => 2,
                "three".to_string() => 3,
            },
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"
[string_map]
key1 = "value1"
key2 = "value2"

[int_map]
one = 1
two = 2
three = 3
"#
        .strip_prefix("\n")
        .unwrap();

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_serialize_enum() {
        #[derive(Serialize)]
        enum SimpleEnum {
            Variant1,
        }

        #[derive(Serialize)]
        struct EnumTest {
            enum_value: SimpleEnum,
        }

        let test = EnumTest {
            enum_value: SimpleEnum::Variant1,
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"enum_value = "Variant1""#;

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_serialize_enum_with_data() {
        #[derive(Debug, PartialEq, Serialize, serde::Deserialize)]
        enum DataEnum {
            Unit,
            Newtype(i32),
            Tuple(i32, String),
            Struct { x: i32 },
        }

        #[derive(Debug, PartialEq, Serialize, serde::Deserialize)]
        struct EnumTest {
            newtype: DataEnum,
            tuple: DataEnum,
            list: Vec<DataEnum>,
            structure: DataEnum,
        }

        let test = EnumTest {
            newtype: DataEnum::Newtype(1),
            tuple: DataEnum::Tuple(1, "a".to_string()),
            list: vec![DataEnum::Unit, DataEnum::Newtype(2)],
            structure: DataEnum::Struct { x: 3 },
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"
list = ["Unit", { Newtype = 2 }]

[newtype]
Newtype = 1

[tuple]
Tuple = [1, "a"]

[structure.Struct]
x = 3
"#
        .strip_prefix("\n")
        .unwrap();
        toml_text_assert_eq!(toml, expected);

        let deserialized: EnumTest = crate::from_str_async(&toml)
            .await
            .expect("TOML deserialization failed");
        pretty_assertions::assert_eq!(deserialized, test);
    }

    #[test]
    fn test_serialize_enum_with_none() {
        #[derive(Serialize)]
        enum OptionEnum {
            Newtype(Option<i32>),
        }

        let error = to_document(&OptionEnum::Newtype(None)).unwrap_err();
        pretty_assertions::assert_eq!(error.to_string(), "Value is required for Newtype");
    }

    #[tokio::test]
    async fn test_serialize_datetime() {
        #[derive(Serialize)]
        struct DateTimeTest {
            created_at: Timestamp,
            updated_at: Timestamp,
        }

        let test = DateTimeTest {
            created_at: "2023-05-15T10:30:00Z".parse().unwrap(),
            updated_at: "2023-07-20T14:45:30Z".parse().unwrap(),
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"
created_at = "2023-05-15T10:30:00Z"
updated_at = "2023-07-20T14:45:30Z"
"#;

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_serialize_unsigned_integer_boundaries() {
        #[derive(Serialize)]
        struct UnsignedTest {
            value: u64,
        }

        let toml = to_string_async(&UnsignedTest {
            value: i64::MAX as u64,
        })
        .await
        .expect("TOML serialization failed");
        toml_text_assert_eq!(toml, "value = 9223372036854775807");

        // TOML integers are 64-bit signed.
        let error = to_document(&UnsignedTest { value: u64::MAX }).unwrap_err();
        pretty_assertions::assert_eq!(
            error.to_string(),
            "Integer 18446744073709551615 does not fit in the 64-bit signed integers of TOML"
        );
    }

    #[tokio::test]
    async fn test_serialize_option() {
        #[derive(Serialize)]
        struct OptionTest {
            some: Option<String>,
            none: Option<String>,
        }

        let test = OptionTest {
            some: Some("optional".to_string()),
            none: None,
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"some = "optional""#;

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_builder_with_schema_store_cargo_dependencies() {
        // This test verifies that dependencies in a `Cargo.toml` file
        // are sorted alphabetically when the appropriate schema is used

        #[derive(Serialize)]
        struct CargoToml {
            package: Package,
            dependencies: tombi_hashmap::IndexMap<String, String>,
        }

        #[derive(Serialize)]
        struct Package {
            name: String,
            version: String,
        }

        // Create a `Cargo.toml` with unordered dependencies
        let cargo_toml = CargoToml {
            package: Package {
                name: "test-package".to_string(),
                version: "0.1.0".to_string(),
            },
            dependencies: tombi_hashmap::indexmap! {
                "zzz".to_string() => "1.0".to_string(),
                "aaa".to_string() => "1.0".to_string(),
                "mmm".to_string() => "1.0".to_string(),
            },
        };

        let toml = Serializer::builder()
            .source_path(std::path::Path::new("Cargo.toml"))
            .build()
            .to_string_async(&cargo_toml)
            .await
            .expect("TOML serialization failed");

        let expected = r#"[package]
name = "test-package"
version = "0.1.0"

[dependencies]
aaa = "1.0"
mmm = "1.0"
zzz = "1.0"
"#;

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_serialize_inline_table_attribute() {
        #[derive(Serialize)]
        struct Package {
            version: String,
            edition: String,
        }

        #[crate::tombi]
        #[derive(Serialize)]
        struct Config {
            #[tombi(inline)]
            package: Package,
        }

        let test = Config {
            package: Package {
                version: "1.0.0".to_string(),
                edition: "2024".to_string(),
            },
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"package = { version = "1.0.0", edition = "2024" }"#;

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_serialize_inline_array_of_tables_attribute() {
        #[derive(Serialize)]
        struct Dependency {
            name: String,
            version: String,
        }

        #[crate::tombi]
        #[derive(Serialize)]
        struct Config {
            #[tombi(inline)]
            dependencies: Vec<Dependency>,
        }

        let test = Config {
            dependencies: vec![
                Dependency {
                    name: "serde".to_string(),
                    version: "1".to_string(),
                },
                Dependency {
                    name: "tokio".to_string(),
                    version: "1".to_string(),
                },
            ],
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"dependencies = [{ name = "serde", version = "1" }, { name = "tokio", version = "1" }]"#;

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_serialize_inline_primitive_array_attribute_is_noop() {
        #[crate::tombi]
        #[derive(Serialize)]
        struct Config {
            #[tombi(inline)]
            numbers: Vec<u32>,
        }

        let test = Config {
            numbers: vec![1, 2, 3],
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"numbers = [1, 2, 3]"#;

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_serialize_inline_map_attribute() {
        #[crate::tombi]
        #[derive(Serialize)]
        struct Config {
            #[tombi(inline)]
            map: tombi_hashmap::IndexMap<String, u32>,
        }

        let test = Config {
            map: tombi_hashmap::indexmap! {
                "a".to_string() => 1,
                "b".to_string() => 2,
            },
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"map = { a = 1, b = 2 }"#;

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_serialize_inline_attribute_propagates_through_nested_arrays_and_tables() {
        #[derive(Serialize)]
        struct Leaf {
            value: String,
        }

        #[derive(Serialize)]
        struct Entry {
            leaves: Vec<Leaf>,
        }

        #[derive(Serialize)]
        struct Group {
            entries: Vec<Entry>,
        }

        #[crate::tombi]
        #[derive(Serialize)]
        struct Config {
            #[tombi(inline)]
            groups: Vec<Group>,
        }

        let test = Config {
            groups: vec![Group {
                entries: vec![Entry {
                    leaves: vec![
                        Leaf {
                            value: "a".to_string(),
                        },
                        Leaf {
                            value: "b".to_string(),
                        },
                    ],
                }],
            }],
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected =
            r#"groups = [{ entries = [{ leaves = [{ value = "a" }, { value = "b" }] }] }]"#;

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_serialize_values_that_need_escaping() {
        #[derive(Serialize)]
        struct Test {
            quoted: String,
            path: String,
            control: String,
            whole: f64,
            large: f64,
            not_a_number: f64,
            map: tombi_hashmap::IndexMap<String, i32>,
        }

        let test = Test {
            quoted: "say \"hi\"".to_string(),
            path: r"C:\temp".to_string(),
            control: "a\nb\u{1b}\0".to_string(),
            whole: 1.0,
            large: 1e20,
            not_a_number: f64::NAN,
            map: tombi_hashmap::indexmap! {
                "org.example".to_string() => 1,
                "two words".to_string() => 2,
            },
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"
quoted = "say \"hi\""
path = "C:\\temp"
control = "a\nb\u001b\u0000"
whole = 1.0
large = 100000000000000000000.0
not_a_number = nan

[map]
"org.example" = 1
"two words" = 2
"#;

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_serialize_array_of_tables_with_nested_tables() {
        #[derive(Serialize)]
        struct Test {
            items: Vec<Item>,
        }

        #[derive(Serialize)]
        struct Item {
            sub: Sub,
            children: Vec<Sub>,
            name: String,
        }

        #[derive(Serialize)]
        struct Sub {
            x: i32,
            y: i32,
        }

        let test = Test {
            items: vec![
                Item {
                    sub: Sub { x: 1, y: 2 },
                    children: vec![Sub { x: 3, y: 4 }, Sub { x: 5, y: 6 }],
                    name: "a".to_string(),
                },
                Item {
                    sub: Sub { x: 7, y: 8 },
                    children: vec![],
                    name: "b".to_string(),
                },
            ],
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"
[[items]]
name = "a"

[items.sub]
x = 1
y = 2

[[items.children]]
x = 3
y = 4

[[items.children]]
x = 5
y = 6

[[items]]
children = []
name = "b"

[items.sub]
x = 7
y = 8
"#;

        toml_text_assert_eq!(toml, expected);
    }

    #[tokio::test]
    async fn test_serialize_arrays_that_are_not_array_of_tables() {
        #[derive(Serialize)]
        #[serde(untagged)]
        enum Value {
            Integer(i32),
            Table { nested: Nested },
        }

        #[derive(Serialize)]
        struct Nested {
            x: i32,
        }

        #[derive(Serialize)]
        struct Test {
            empty: Vec<i32>,
            matrix: Vec<Vec<i32>>,
            table_first: Vec<Value>,
            table_last: Vec<Value>,
        }

        let table = || Value::Table {
            nested: Nested { x: 1 },
        };
        let test = Test {
            empty: vec![],
            matrix: vec![vec![1, 2], vec![]],
            table_first: vec![table(), Value::Integer(2)],
            table_last: vec![Value::Integer(2), table()],
        };

        let toml = to_string_async(&test)
            .await
            .expect("TOML serialization failed");
        let expected = r#"
empty = []
matrix = [[1, 2], []]
table_first = [{ nested = { x = 1 } }, 2]
table_last = [2, { nested = { x = 1 } }]
"#;

        toml_text_assert_eq!(toml, expected);
    }
}
