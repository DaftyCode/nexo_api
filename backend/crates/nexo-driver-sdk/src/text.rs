//! A message a driver writes for people, in every language.
//!
//! As in the rest of Nexo, a driver writes its messages in English from a template, such as
//! `The table {table} has no primary key`, and sends the template with its values: the
//! interface says the message in the person's language and the logs read the English text.
//! What the server said is sent verbatim. Write every message with [`text!`](crate::text!):
//! `npm run i18n:check` finds each template and fails when one has no translation.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fmt;

/// A message as it travels: `{"text", "template", "params"}`, as Nexo's own messages are
/// written in its answers. A value is text, or a message of its own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Text {
    pub text: String,
    /// What the driver wrote it from; none for the server's own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub params: Map<String, Value>,
}

/// Writes a message from its English template and the values it names:
/// `text!("The table {table} has no primary key", table)` or
/// `text!("Use 1 to {max} rows", max = limits::ROWS)`. A value that is itself a
/// [`Text`](crate::Text) is translated too.
#[macro_export]
macro_rules! text {
    ($template:literal $(,)?) => {
        $crate::text::Text::fixed($template)
    };
    ($template:literal, $($name:ident $(= $value:expr)?),+ $(,)?) => {{
        #[allow(unused_imports)]
        use $crate::text::{MessageParam as _, ValueParam as _};
        $crate::text::Text::new(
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
    pub fn new(template: &'static str, params: Vec<(&'static str, Value)>) -> Self {
        let params: Map<String, Value> = params
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect();
        Self {
            text: render(template, &params),
            template: Some(template.to_owned()),
            params,
        }
    }
    /// What the server or a library said, sent as it is.
    pub fn verbatim(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            template: None,
            params: Map::new(),
        }
    }
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

/// The English of a value: its text, or the text of the message it is.
fn english(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Object(message) => message
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        other => other.to_string(),
    }
}

/// The template with each `{name}` replaced by its value; `{{` and `}}` are braces.
fn render(template: &str, params: &Map<String, Value>) -> String {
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
        let found = tail
            .find('}')
            .filter(|_| tail.starts_with('{'))
            .and_then(|end| params.get(&tail[1..end]).map(|value| (end, value)));
        match found {
            Some((end, value)) => {
                text.push_str(&english(value));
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
        formatter.write_str(&self.text)
    }
}
impl PartialEq<str> for Text {
    fn eq(&self, other: &str) -> bool {
        self.text == other
    }
}
impl PartialEq<&str> for Text {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}

/// How [`text!`](crate::text!) tells a message from a plain value: a [`Text`] (or a
/// [`DriverError`](crate::DriverError)) stays a message, anything that displays becomes text.
#[doc(hidden)]
pub struct Wrap<'a, T: ?Sized>(pub &'a T);
#[doc(hidden)]
pub trait MessageParam {
    fn param(&self) -> Value;
}
#[doc(hidden)]
pub trait ValueParam {
    fn param(&self) -> Value;
}
impl MessageParam for &Wrap<'_, Text> {
    fn param(&self) -> Value {
        serde_json::to_value(self.0).unwrap_or_default()
    }
}
impl MessageParam for &Wrap<'_, &Text> {
    fn param(&self) -> Value {
        serde_json::to_value(*self.0).unwrap_or_default()
    }
}
impl MessageParam for &Wrap<'_, crate::DriverError> {
    fn param(&self) -> Value {
        serde_json::to_value(self.0.text()).unwrap_or_default()
    }
}
impl MessageParam for &Wrap<'_, &crate::DriverError> {
    fn param(&self) -> Value {
        serde_json::to_value(self.0.text()).unwrap_or_default()
    }
}
impl<T: fmt::Display + ?Sized> ValueParam for Wrap<'_, T> {
    fn param(&self) -> Value {
        Value::String(self.0.to_string())
    }
}
