//! Driver errors as Nexo shows them: what went wrong and what to check. The driver is built
//! with `redact-errors`, so server errors about credentials come without them.
use crate::error::Error;
use mongodb::error::{Error as DriverError, ErrorKind};
use nexo_driver_sdk::{Text, text};

/// A driver error as a message for the person.
pub fn driver(error: DriverError) -> Error {
    let message = match error.kind.as_ref() {
        ErrorKind::Authentication { message, .. } => text!(
            "Authentication failed: check the user, the password and the authentication database ({message})",
            message
        ),
        ErrorKind::ServerSelection { message, .. } => server_selection(message),
        ErrorKind::DnsResolve { message, .. } => {
            text!("Cannot resolve the server name: {message}", message)
        }
        ErrorKind::InvalidArgument { message, .. } => {
            text!("Invalid connection settings: {message}", message)
        }
        ErrorKind::InvalidTlsConfig { message, .. } => {
            // The driver names the file Nexo wrote; the person only knows the field.
            let reason = message.split(" from ").next().unwrap_or(message);
            text!("Invalid TLS certificate or key: {reason}", reason)
        }
        ErrorKind::Command(command) => match command.code {
            50 => text!(
                "The query ran longer than the limit of 60 seconds: add a filter an index can use, or a smaller limit"
            ),
            11601 => text!("The query was cancelled"),
            43 => text!("These results are no longer open: run the query again"),
            13 => text!(
                "The user may not do this: {message}",
                message = command.message
            ),
            _ => text!(
                "The server refused the command: {message} ({code})",
                message = command.message,
                code = command.code_name
            ),
        },
        _ => Text::verbatim(error.to_string()),
    };
    Error::Validation(message)
}

/// No server could be used: the reason the driver gives, with a hint for the usual ones.
fn server_selection(message: &str) -> Text {
    let lower = message.to_ascii_lowercase();
    if lower.contains("certificate") || lower.contains("unknownissuer") {
        text!(
            "No server answered: {message}. The server's certificate is not trusted: add its CA certificate in the TLS settings, or allow invalid certificates.",
            message
        )
    } else if lower.contains("refused") {
        text!(
            "No server answered: {message}. Nothing is listening at that address and port.",
            message
        )
    } else if lower.contains("timed out") || lower.contains("timeout") {
        text!(
            "No server answered: {message}. Check the address, the port and whether TLS is needed.",
            message
        )
    } else {
        text!("No server answered: {message}.", message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_a_hint_to_the_usual_failures() {
        assert!(
            server_selection("invalid peer certificate: UnknownIssuer")
                .as_str()
                .contains("add its CA certificate")
        );
        assert!(
            server_selection("Connection refused (os error 111)")
                .as_str()
                .contains("Nothing is listening")
        );
        assert!(
            server_selection("timed out")
                .as_str()
                .contains("whether TLS is needed")
        );
        assert_eq!(server_selection("other"), "No server answered: other.");
    }
}
