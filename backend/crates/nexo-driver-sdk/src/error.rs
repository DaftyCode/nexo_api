//! What a driver answers when it cannot do what it was asked, with a stable code and a
//! message the interface translates.
use crate::text::Text;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ErrorCode {
    /// The server refused the user or the password.
    Auth,
    /// The server cannot be reached, or the egress policy does not allow it.
    Network,
    Tls,
    /// The statement is not valid for the server.
    Syntax,
    /// The user may not do this on the server.
    Permission,
    Timeout,
    Cancelled,
    /// The driver, or its database engine, does not have this.
    Unsupported,
    /// The request itself is wrong: a missing field, an unknown connection or cursor.
    Invalid,
    /// The driver process stopped, or its connection was closed.
    Closed,
    Internal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DriverError {
    pub code: ErrorCode,
    /// In English, for the logs; the interface says it from its template.
    pub message: String,
    /// What the driver wrote the message from; none for the server's own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// In a box, so a `Result` with an error stays small.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub params: Box<Map<String, Value>>,
    /// What the server said besides the message, such as the position of a syntax error.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<Box<Value>>,
}
pub type Result<T> = std::result::Result<T, DriverError>;

macro_rules! constructors {
    ($($name:ident => $code:ident),* $(,)?) => {$(
        pub fn $name(message: Text) -> Self {
            Self::new(ErrorCode::$code, message)
        }
    )*};
}
impl DriverError {
    pub fn new(code: ErrorCode, message: Text) -> Self {
        Self {
            code,
            message: message.text,
            template: message.template,
            params: Box::new(message.params),
            detail: None,
        }
    }
    /// The message, to say it again inside another one or send it on.
    pub fn text(&self) -> Text {
        Text {
            text: self.message.clone(),
            template: self.template.clone(),
            params: (*self.params).clone(),
        }
    }
    constructors! {
        auth => Auth, network => Network, tls => Tls, syntax => Syntax,
        permission => Permission, timeout => Timeout, cancelled => Cancelled,
        unsupported => Unsupported, invalid => Invalid, closed => Closed,
        internal => Internal,
    }
    pub fn with_detail(mut self, detail: Value) -> Self {
        self.detail = Some(Box::new(detail));
        self
    }
}
impl std::fmt::Display for DriverError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}
impl std::error::Error for DriverError {}
