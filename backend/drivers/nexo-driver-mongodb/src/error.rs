//! The errors of the driver: a message for the person, what went wrong and what to check,
//! as Nexo showed them when MongoDB was built in. Each reaches the host as `invalid`, except
//! a failure of this computer, which is `internal`, and an answer of the host itself (a
//! MONGODB-OIDC sign-in it asks for), which goes back as it came.
use nexo_driver_sdk::{DriverError, Text};

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    Validation(Text),
    Infrastructure(Text),
    Host(DriverError),
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Validation(message) | Self::Infrastructure(message) => {
                formatter.write_str(message.as_str())
            }
            Self::Host(error) => formatter.write_str(&error.message),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<Error> for Text {
    fn from(error: Error) -> Self {
        match error {
            Error::Validation(text) | Error::Infrastructure(text) => text,
            Error::Host(error) => error.text(),
        }
    }
}

impl From<Error> for DriverError {
    fn from(error: Error) -> Self {
        match error {
            Error::Validation(message) => DriverError::invalid(message),
            Error::Infrastructure(message) => DriverError::internal(message),
            Error::Host(error) => error,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexo_driver_sdk::{ErrorCode, text};
    use serde_json::json;

    #[test]
    fn a_message_reaches_the_host_as_it_was_written() {
        let invalid: DriverError = Error::Validation(text!("No server answered")).into();
        assert_eq!(invalid.code, ErrorCode::Invalid);
        assert_eq!(invalid.message, "No server answered");
        assert_eq!(invalid.template.as_deref(), Some("No server answered"));
        let internal: DriverError = Error::Infrastructure(text!("disk")).into();
        assert_eq!(internal.code, ErrorCode::Internal);
        assert_eq!(Error::Validation(text!("x")).to_string(), "x");
    }

    #[test]
    fn an_answer_of_the_host_goes_back_with_its_code_and_detail() {
        let asked = DriverError::auth(text!("Sign in")).with_detail(json!({"oidc": {}}));
        let error = Error::Host(asked.clone());
        assert_eq!(error.to_string(), "Sign in");
        assert_eq!(Text::from(error.clone()), asked.text());
        assert_eq!(DriverError::from(error), asked);
    }
}
