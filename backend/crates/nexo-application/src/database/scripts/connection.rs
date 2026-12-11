//! The saved connection a script names, as the `mongo.*` operations receive it.
use serde_json::{Map, Value};

/// Replaces `{{ name }}` with the script variable of that name; others are left as written.
fn fill(text: &str, variables: &Map<String, Value>) -> String {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let Some(length) = rest[start + 2..].find("}}") else {
            break;
        };
        let name = rest[start + 2..start + 2 + length].trim();
        output.push_str(&rest[..start]);
        match variables.get(name) {
            Some(Value::String(value)) => output.push_str(value),
            Some(value) if !value.is_null() => output.push_str(&value.to_string()),
            _ => output.push_str(&rest[start..start + 4 + length]),
        }
        rest = &rest[start + 4 + length..];
    }
    output.push_str(rest);
    output
}

/// A saved connection as the operations receive it: variables filled where the interface
/// fills them, vault references left for the application to resolve.
pub(crate) fn connection(value: &Value, variables: &Map<String, Value>) -> Value {
    let mut connection = Map::new();
    for (key, filled) in [
        ("uri", true),
        ("password", false),
        ("caPem", true),
        ("certPem", true),
        ("keyPem", false),
    ] {
        if let Some(text) = value.get(key).and_then(Value::as_str) {
            if text.trim().is_empty() {
                continue;
            }
            let text = if filled {
                fill(text, variables)
            } else {
                text.to_string()
            };
            connection.insert(key.into(), Value::String(text));
        }
    }
    if let Some(route) = value.get("nexoRoute").filter(|route| route.is_object()) {
        connection.insert("route".into(), route.clone());
    }
    // MONGODB-OIDC: only what the payload knows.
    if let Some(oidc) = value.get("oidc").and_then(Value::as_object) {
        let known: Map<String, Value> = oidc
            .iter()
            .filter(|(key, value)| match key.as_str() {
                "trusted" | "idToken" => value.is_boolean(),
                "redirectUri" => value.is_string(),
                _ => false,
            })
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        if !known.is_empty() {
            connection.insert("oidc".into(), Value::Object(known));
        }
    }
    Value::Object(connection)
}
