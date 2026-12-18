//! The errors of the domain, as every layer reports them. Each one says what happened in a
//! [`Text`], so the interface can say it in the person's language.
use crate::{Text, text};
use serde_json::Value;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Validation(Text),
    #[error("Open Nexo from its launcher to start a session")]
    Unauthorized,
    #[error("Resource not found")]
    NotFound,
    #[error("Resource changed since it was opened; reload before saving")]
    Conflict,
    #[error("{0}")]
    Unavailable(Text),
    /// A place in the cloud (a shared collection in Google Drive) needs the person to sign
    /// in, in the browser, before Nexo can reach it. The interface answers it by signing in.
    #[error("{0}")]
    SignIn(Text),
    /// Something of Nexo itself failed. The interface answers it as an internal failure;
    /// the message goes to the log and to the places that show what a step did.
    #[error("{0}")]
    Infrastructure(Text),
    /// A database refused or failed a statement. `code` is stable (`syntax`, `auth`,
    /// `cancelled`…) and `detail` says more, such as the position of a syntax error. The
    /// message is the server's own words, or Nexo's when Nexo refused it.
    #[error("{message}")]
    Database {
        code: String,
        message: Text,
        detail: Option<Value>,
    },
}
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// What the error says, as a message to translate.
    pub fn text(&self) -> Text {
        match self {
            Self::Validation(text)
            | Self::Unavailable(text)
            | Self::Infrastructure(text)
            | Self::SignIn(text) => text.clone(),
            Self::Database { message, .. } => message.clone(),
            Self::Unauthorized => text!("Open Nexo from its launcher to start a session"),
            Self::NotFound => text!("Resource not found"),
            Self::Conflict => {
                text!("Resource changed since it was opened; reload before saving")
            }
        }
    }
    /// The same error with `change` applied to its words and values, such as hiding secrets.
    pub fn map_text(self, change: &dyn Fn(&str) -> String) -> Self {
        match self {
            Self::Validation(text) => Self::Validation(text.map(change)),
            Self::Unavailable(text) => Self::Unavailable(text.map(change)),
            Self::SignIn(text) => Self::SignIn(text.map(change)),
            Self::Infrastructure(text) => Self::Infrastructure(text.map(change)),
            Self::Database {
                code,
                message,
                detail,
            } => Self::Database {
                code,
                message: message.map(change),
                detail,
            },
            other => other,
        }
    }
}
