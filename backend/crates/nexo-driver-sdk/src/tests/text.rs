//! Messages a driver writes, as they travel to the host.
use crate::statements::Notice;
use crate::{DriverError, ErrorCode, PROTOCOL_VERSION, Text, text};
use serde_json::json;

#[test]
fn a_template_is_said_in_english_and_keeps_its_values() {
    let table = "orders";
    let message = text!("The table {table} has {rows} rows", table, rows = 3);
    assert_eq!(message, "The table orders has 3 rows");
    assert_eq!(
        message.template.as_deref(),
        Some("The table {table} has {rows} rows")
    );
    assert_eq!(message.params["rows"], "3");
    assert_eq!(text!("{{braces}} and {missing}"), "{braces} and {missing}");
}

#[test]
fn a_message_or_an_error_inside_a_message_stays_a_message() {
    let why = text!("A path does not leave the node");
    let error = DriverError::invalid(text!("Write a command"));
    let message = text!("{why}: {error}", why, error);
    assert_eq!(message, "A path does not leave the node: Write a command");
    assert_eq!(
        message.params["why"]["template"],
        "A path does not leave the node"
    );
    assert_eq!(message.params["error"]["text"], "Write a command");
    let borrowed = &why;
    let error = &DriverError::closed(Text::verbatim("gone"));
    assert_eq!(
        text!("{borrowed} {error}", borrowed, error),
        "A path does not leave the node gone"
    );
}

#[test]
fn an_error_carries_its_template_and_values_on_the_wire() {
    assert_eq!(
        PROTOCOL_VERSION, 2,
        "errors and notices bring their templates"
    );
    let module = "redis";
    let error = DriverError::unsupported(text!("The {module} module is not installed", module));
    let wire = serde_json::to_value(&error).unwrap();
    assert_eq!(
        wire,
        json!({
            "code": "unsupported",
            "message": "The redis module is not installed",
            "template": "The {module} module is not installed",
            "params": {"module": "redis"}
        })
    );
    let back: DriverError = serde_json::from_value(wire).unwrap();
    assert_eq!(back, error);
    assert_eq!(
        back.text(),
        text!("The {module} module is not installed", module)
    );
    let server = DriverError::new(ErrorCode::Syntax, Text::verbatim("near \"x\""));
    assert_eq!(
        serde_json::to_value(&server).unwrap(),
        json!({"code": "syntax", "message": "near \"x\""})
    );
    let old: DriverError =
        serde_json::from_value(json!({"code": "auth", "message": "no"})).unwrap();
    assert_eq!(old.template, None);
}

#[test]
fn a_notice_of_the_driver_is_translatable_and_one_of_the_server_is_not() {
    let id = 7;
    let driver = Notice::new("info", text!("Last inserted id: {id}", id));
    assert_eq!(driver.message, "Last inserted id: 7");
    let wire = serde_json::to_value(&driver).unwrap();
    assert_eq!(wire["messageText"]["template"], "Last inserted id: {id}");
    let server = Notice::server("warning", "NOTICE: table does not exist, skipping");
    assert_eq!(
        serde_json::to_value(&server).unwrap(),
        json!({"severity": "warning", "message": "NOTICE: table does not exist, skipping"})
    );
    assert_eq!(
        Notice::new("info", Text::verbatim("as said")).message_text,
        None
    );
}
