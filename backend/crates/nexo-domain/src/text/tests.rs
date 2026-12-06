use super::*;
use crate::Error;
use serde_json::json;

#[test]
fn a_template_is_said_in_english_and_keeps_its_values() {
    let module = "postgres";
    let message = text!("The {module} module is not installed", module);
    assert_eq!(message, "The postgres module is not installed");
    assert_eq!(
        message.template(),
        Some("The {module} module is not installed")
    );
    assert_eq!(
        message.json(),
        json!({
            "text": "The postgres module is not installed",
            "template": "The {module} module is not installed",
            "params": {"module": "postgres"}
        })
    );
}

#[test]
fn values_are_named_or_computed_and_shown_with_display() {
    let path = std::path::Path::new("/data/shop.db");
    let message = text!(
        "Cannot read {path}: {limit} rows",
        path = path.display(),
        limit = 10 * 2
    );
    assert_eq!(message.as_str(), "Cannot read /data/shop.db: 20 rows");
    assert_eq!(
        message.params_json(),
        json!({"path": "/data/shop.db", "limit": "20"})
            .as_object()
            .unwrap()
            .clone()
    );
}

#[test]
fn a_fixed_message_has_its_template_and_no_values() {
    let message = text!("Choose a masking set");
    assert_eq!(message.template(), Some("Choose a masking set"));
    assert_eq!(message.params().count(), 0);
    assert_eq!(
        message.json(),
        json!({"text": "Choose a masking set", "template": "Choose a masking set"})
    );
}

#[test]
fn braces_are_written_twice_and_unknown_names_stay() {
    let name = "a";
    let message = text!("Use {{\"$match\": …}} on {name}, not {other}", name);
    assert_eq!(message, "Use {\"$match\": …} on a, not {other}");
}

#[test]
fn messages_and_errors_inside_a_message_are_translated_too() {
    let inner = text!("Choose a masking set");
    let error = Error::NotFound;
    let message = text!(
        "Step {step} failed: {inner} ({error})",
        step = 2,
        inner,
        error
    );
    assert_eq!(
        message,
        "Step 2 failed: Choose a masking set (Resource not found)"
    );
    let params = message.params_json();
    assert_eq!(params["step"], "2");
    assert_eq!(params["inner"]["template"], "Choose a masking set");
    assert_eq!(params["error"]["template"], "Resource not found");
    let borrowed = &inner;
    let again = text!("Again: {borrowed}", borrowed);
    assert!(matches!(again.params().next(), Some((_, Param::Text(_)))));
}

#[test]
fn verbatim_words_have_no_template() {
    let message = Text::verbatim("ERROR: relation \"x\" does not exist");
    assert_eq!(message.template(), None);
    assert_eq!(
        message.json(),
        json!({"text": "ERROR: relation \"x\" does not exist"})
    );
    assert_eq!(String::from(message.clone()), message.into_string());
}

#[test]
fn json_round_trips_with_nested_messages() {
    let inner = text!("Choose a masking set");
    let message = text!("Step {step} failed: {inner}", step = 3, inner);
    let back = Text::from_json(&message.json()).unwrap();
    assert_eq!(back, message.clone());
    assert_eq!(back.json(), message.json());
    assert_eq!(
        Text::from_json(&json!("plain")).unwrap(),
        Text::verbatim("plain")
    );
    assert_eq!(Text::from_json(&json!(3)), None);
    let odd = Text::from_json(&json!({"text": "t", "template": "t {n}", "params": {"n": 4}}));
    assert!(matches!(odd.unwrap().params().next(), Some((_, Param::Value(value))) if value == "4"));
}

#[test]
fn put_writes_the_english_text_and_its_translatable_form() {
    let mut target = json!({});
    let module = "redis";
    text!("The {module} module is not installed", module).put(&mut target, "error");
    assert_eq!(target["error"], "The redis module is not installed");
    assert_eq!(target["errorText"]["params"]["module"], "redis");
    let mut plain = json!({});
    Text::verbatim("as it came").put(&mut plain, "reason");
    assert_eq!(plain, json!({"reason": "as it came"}));
}

#[test]
fn map_changes_the_text_and_the_values_but_not_the_template() {
    let secret = "s3cret";
    let inner = text!("Token {secret} refused", secret);
    let message = text!("Sign-in failed: {inner} with {secret}", inner, secret);
    let hidden = message.map(&|text| text.replace(secret, "[REDACTED]"));
    assert_eq!(
        hidden,
        "Sign-in failed: Token [REDACTED] refused with [REDACTED]"
    );
    assert!(!hidden.json().to_string().contains(secret));
    assert_eq!(hidden.template(), message.template());
}
