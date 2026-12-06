//! A message for people, in every language.
//!
//! Nexo writes its messages in English from a template, such as
//! `The {module} module is not installed`, and keeps the template with the values that fill
//! it. The template is the message's stable code: the interface finds it in its catalogs (as
//! `The {{module}} module is not installed`) and says the message in the person's language,
//! while the CLI, the logs and MCP clients read the English text. What Nexo did not write (a
//! server's or a library's words) is kept verbatim and shown as it came.
//!
//! Write every message with [`text!`](crate::text!): `npm run i18n:check` finds each template
//! in the code and fails when one has no translation or names other values than it is given.
use serde_json::{Map, Value};
use std::borrow::Cow;
use std::fmt;

/// Its parts live in a box, so an error that holds one stays small.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text(Box<Parts>);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Parts {
    /// The message in English, as the CLI, the logs and MCP clients read it.
    text: String,
    /// What Nexo wrote it from; `None` for words that came from elsewhere.
    template: Option<Cow<'static, str>>,
    params: Vec<(Cow<'static, str>, Param)>,
}

/// A value that fills a template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Param {
    /// What reads the same in every language: a name, a number, a path, a server's words.
    Value(String),
    /// Another message, said in the person's language too.
    Text(Text),
}

impl Param {
    fn english(&self) -> &str {
        match self {
            Self::Value(value) => value,
            Self::Text(text) => &text.0.text,
        }
    }
    fn json(&self) -> Value {
        match self {
            Self::Value(value) => Value::String(value.clone()),
            Self::Text(text) => text.json(),
        }
    }
}

/// Writes a message from its English template and the values it names:
/// `text!("The {module} module is not installed", module)` or
/// `text!("Use 1 to {max} rows", max = limits.rows)`. A value that is itself a message (a
/// [`Text`](crate::Text) or an [`Error`](crate::Error)) is translated too.
#[macro_export]
macro_rules! text {
    ($template:literal $(,)?) => {
        $crate::Text::fixed($template)
    };
    ($template:literal, $($name:ident $(= $value:expr)?),+ $(,)?) => {{
        #[allow(unused_imports)]
        use $crate::text::{MessageParam as _, ValueParam as _};
        $crate::Text::new(
            $template,
            ::std::vec![$((
                ::std::stringify!($name),
                (&&$crate::text::Wrap(&$crate::text!(@value $name $(= $value)?))).param(),
            )),+],
        )
    }};
    (@value $name:ident = $value:expr) => {
        $value
    };
    (@value $name:ident) => {
        $name
    };
}

impl Text {
    /// A message without values.
    pub fn fixed(template: &'static str) -> Self {
        Self::new(template, Vec::new())
    }
    /// A message from its template and values; [`text!`](crate::text!) writes this call.
    pub fn new(template: &'static str, params: Vec<(&'static str, Param)>) -> Self {
        let params: Vec<_> = params
            .into_iter()
            .map(|(name, value)| (Cow::Borrowed(name), value))
            .collect();
        Self(Box::new(Parts {
            text: render(template, &params),
            template: Some(Cow::Borrowed(template)),
            params,
        }))
    }
    /// Words Nexo did not write, such as what a server answered: shown as they came.
    pub fn verbatim(text: impl Into<String>) -> Self {
        Self(Box::new(Parts {
            text: text.into(),
            template: None,
            params: Vec::new(),
        }))
    }
    /// A message as a driver sent it: its English text and, when the driver wrote it, its
    /// template and values.
    pub fn from_parts(text: String, template: Option<String>, params: &Map<String, Value>) -> Self {
        let Some(template) = template else {
            return Self::verbatim(text);
        };
        let params = params
            .iter()
            .map(|(name, value)| (Cow::Owned(name.clone()), param_of(value)))
            .collect();
        Self(Box::new(Parts {
            text,
            template: Some(Cow::Owned(template)),
            params,
        }))
    }
    /// A message in the JSON form [`Text::json`] writes; plain text is taken verbatim.
    pub fn from_json(value: &Value) -> Option<Self> {
        if let Some(text) = value.as_str() {
            return Some(Self::verbatim(text));
        }
        let text = value.get("text")?.as_str()?.to_owned();
        let template = value
            .get("template")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let empty = Map::new();
        let params = value
            .get("params")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        Some(Self::from_parts(text, template, params))
    }
    pub fn as_str(&self) -> &str {
        &self.0.text
    }
    pub fn into_string(self) -> String {
        self.0.text
    }
    /// The template the message was written from, if Nexo wrote it.
    pub fn template(&self) -> Option<&str> {
        self.0.template.as_deref()
    }
    pub fn params(&self) -> impl Iterator<Item = (&str, &Param)> {
        self.0
            .params
            .iter()
            .map(|(name, value)| (name.as_ref(), value))
    }
    /// The values by name, as JSON: text, or a message of their own.
    pub fn params_json(&self) -> Map<String, Value> {
        self.0
            .params
            .iter()
            .map(|(name, value)| (name.to_string(), value.json()))
            .collect()
    }
    /// `{"text", "template", "params"}`, or only `{"text"}` for words Nexo did not write.
    pub fn json(&self) -> Value {
        let mut json = Map::new();
        json.insert("text".into(), Value::String(self.0.text.clone()));
        if let Some(template) = &self.0.template {
            json.insert("template".into(), Value::String(template.to_string()));
            if !self.0.params.is_empty() {
                json.insert("params".into(), Value::Object(self.params_json()));
            }
        }
        Value::Object(json)
    }
    /// Puts the message in `target[field]` as English text and, when Nexo wrote it, its
    /// translatable form in `target[fieldText]`, for the interface.
    pub fn put(&self, target: &mut Value, field: &str) {
        target[field] = Value::String(self.0.text.clone());
        if self.0.template.is_some() {
            target[format!("{field}Text")] = self.json();
        }
    }
    /// The same message with `change` applied to its text and to each value, such as
    /// hiding secrets. The template is Nexo's own words and stays.
    pub fn map(&self, change: &dyn Fn(&str) -> String) -> Self {
        Self(Box::new(Parts {
            text: change(&self.0.text),
            template: self.0.template.clone(),
            params: self
                .0
                .params
                .iter()
                .map(|(name, value)| {
                    let value = match value {
                        Param::Value(value) => Param::Value(change(value)),
                        Param::Text(text) => Param::Text(text.map(change)),
                    };
                    (name.clone(), value)
                })
                .collect(),
        }))
    }
}

fn param_of(value: &Value) -> Param {
    match value {
        Value::String(text) => Param::Value(text.clone()),
        Value::Object(_) => {
            Text::from_json(value).map_or_else(|| Param::Value(value.to_string()), Param::Text)
        }
        other => Param::Value(other.to_string()),
    }
}

/// The template with each `{name}` replaced by its value; `{{` and `}}` are braces.
fn render(template: &str, params: &[(Cow<'static, str>, Param)]) -> String {
    let mut text = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(at) = rest.find(['{', '}']) {
        text.push_str(&rest[..at]);
        let tail = &rest[at..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            text.push_str(&tail[..1]);
            rest = &tail[2..];
            continue;
        }
        let end = tail.find('}').filter(|_| tail.starts_with('{'));
        match end.and_then(|end| {
            let name = &tail[1..end];
            params
                .iter()
                .find(|(each, _)| each == name)
                .map(|(_, value)| (end, value))
        }) {
            Some((end, value)) => {
                text.push_str(value.english());
                rest = &tail[end + 1..];
            }
            None => {
                text.push_str(&tail[..1]);
                rest = &tail[1..];
            }
        }
    }
    text.push_str(rest);
    text
}

impl fmt::Display for Text {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0.text)
    }
}
impl PartialEq<str> for Text {
    fn eq(&self, other: &str) -> bool {
        self.0.text == other
    }
}
impl PartialEq<&str> for Text {
    fn eq(&self, other: &&str) -> bool {
        self.0.text == *other
    }
}
impl From<Text> for String {
    fn from(text: Text) -> Self {
        text.0.text
    }
}

mod params;
pub use params::{MessageParam, ValueParam, Wrap};

#[cfg(test)]
mod tests;
