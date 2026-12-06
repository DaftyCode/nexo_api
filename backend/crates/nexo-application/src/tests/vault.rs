//! Finding vault references and encoding their values.
use crate::testing::*;
use crate::vault::{redact_error, replace_vault, vault_references};
use nexo_domain::{Error, Text, text};

#[test]
fn vault_references_skip_script_fields() {
    let payload = json!({
        "request": {
            "url": "https://api.test/{{vault:url_secret}}",
            "prerequest": "// {{vault:script_secret}}",
            "event": [{"script": {"exec": ["{{vault:event_secret}}"]}}]
        },
        "context": {"ancestors": [{"auth": {"bearer": [{"value": "{{ vault:token }}"}]}}]}
    });
    let mut names = vault_references(&payload);
    names.sort();
    assert_eq!(names, vec!["token", "url_secret"]);
}

#[test]
fn vault_values_are_encoded_inside_uris() {
    let values = vec![("u".to_string(), "ana@corp:1/x".to_string())];
    assert_eq!(
        replace_vault("mongodb://{{vault:u}}@h/{{db}}", &values, true),
        "mongodb://ana%40corp%3A1%2Fx@h/{{db}}"
    );
    assert_eq!(
        replace_vault("{{vault:u}} {{x", &values, false),
        "ana@corp:1/x {{x"
    );
}

#[test]
fn secrets_leave_the_text_and_the_values_of_an_error() {
    let values = vec![("token".to_string(), "s3cret-value".to_string())];
    let url = "https://api.test/?key=s3cret-value";
    let inner = text!("Cannot reach {url}", url);
    let error = Error::Validation(text!("The request failed: {inner}", inner));
    let hidden = redact_error(error, &values);
    let Error::Validation(message) = &hidden else {
        panic!("{hidden}");
    };
    assert!(!message.as_str().contains("s3cret"));
    assert!(!message.json().to_string().contains("s3cret"));
    assert_eq!(message.template(), Some("The request failed: {inner}"));
    let database = Error::Database {
        code: "auth".into(),
        message: Text::verbatim("password s3cret-value refused"),
        detail: Some(json!({"sql": "s3cret-value"})),
    };
    let Error::Database {
        message, detail, ..
    } = redact_error(database, &values)
    else {
        panic!("not a database error");
    };
    assert_eq!(message, "password [redacted] refused");
    assert_eq!(detail.unwrap()["sql"], "[redacted]");
}
