//! Checking a payload against its type, with the path of what is wrong.
use nexo_domain::{Error, Result, text};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

pub(super) fn check<T: DeserializeOwned + Serialize>(
    operation: impl std::fmt::Display,
    payload: Value,
) -> Result<Value> {
    // serde would also read a struct from an array of its fields.
    if !payload.is_object() {
        return Err(Error::Validation(text!(
            "Invalid {operation} payload: expected an object",
            operation
        )));
    }
    let typed: T = serde_path_to_error::deserialize(payload).map_err(|error| {
        let path = error.path().to_string();
        let reason = error.into_inner();
        Error::Validation(if path == "." {
            text!("Invalid {operation} payload: {reason}", operation, reason)
        } else {
            text!(
                "Invalid {operation} payload at {path}: {reason}",
                operation,
                path,
                reason
            )
        })
    })?;
    serde_json::to_value(typed)
        .map_err(|error| Error::Infrastructure(nexo_domain::Text::verbatim(error.to_string())))
}
