use super::*;
use serde_json::json;

fn collection() -> Value {
    json!({
        "info": {"name": "API"},
        "variable": [
            {"key": "baseUrl", "value": "https://api.test"},
            {"key": "client_secret", "value": "s3cret"},
            {"key": "host", "value": "{{baseUrl}}"},
            {"key": "empty", "value": ""},
        ],
        "auth": {"type": "oauth2", "oauth2": [
            {"key": "clientId", "value": "app"},
            {"key": "clientSecret", "value": "oauth-secret"},
            {"key": "accessToken", "value": "{{vault:nexo-oauth2:t1}}"},
        ]},
        "item": [{
            "name": "Users",
            "item": [{
                "name": "Get user",
                "event": [{"listen": "prerequest", "script": {"exec": ["'{{vault:in-script}}'"]}}],
                "request": {"method": "GET", "url": "{{baseUrl}}/users", "header": [
                    {"key": "Authorization", "value": "Bearer {{token}}"},
                    {"key": "X-API-Key", "value": "key-1"},
                    {"key": "Accept", "value": "application/json"},
                    {"key": "X-Signed", "value": "{{vault:signing key}}"},
                ]},
            }],
        }],
    })
}

#[test]
fn an_export_lists_values_and_secrets_but_not_templates_or_personal_ones() {
    let collection = collection();
    let environment = json!({"name": "Dev", "values": [
        {"key": "user", "value": "ana", "type": "default"},
        {"key": "pin", "value": "1234", "type": "secret"},
        {"key": "signer", "value": "{{vault:signing key}}"},
    ]});
    let items = plan(&[
        Exported {
            id: "c1",
            kind: "collection",
            value: &collection,
        },
        Exported {
            id: "e1",
            kind: "environment",
            value: &environment,
        },
    ]);
    let listed: Vec<(&str, Group, &str, &str)> = items
        .iter()
        .map(|item| {
            (
                item.id.as_str(),
                item.group,
                item.origin,
                item.label.as_str(),
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            (
                "c1#/variable/0/value",
                Group::Variable,
                "variable",
                "baseUrl"
            ),
            (
                "c1#/variable/1/value",
                Group::Secret,
                "variable",
                "client_secret"
            ),
            (
                "c1#/auth/oauth2/1/value",
                Group::Secret,
                "auth",
                "clientSecret"
            ),
            (
                "c1#/item/0/item/0/request/header/1/value",
                Group::Secret,
                "header",
                "X-API-Key"
            ),
            ("vault:signing key", Group::Secret, "vault", "signing key"),
            ("e1#/values/0/value", Group::Variable, "variable", "user"),
            ("e1#/values/1/value", Group::Secret, "variable", "pin"),
        ]
    );
    assert_eq!(items[3].place, ["Users", "Get user"]);
    assert_eq!(items[4].document, "c1");
    let text = serde_json::to_string(&items).unwrap();
    for value in ["s3cret", "oauth-secret", "key-1", "1234", "pointer"] {
        assert!(!text.contains(value), "{value}");
    }
}

#[test]
fn what_is_not_chosen_leaves_empty_and_chosen_secrets_leave_the_text() {
    let mut value = collection();
    let items = plan(&[Exported {
        id: "c1",
        kind: "collection",
        value: &value.clone(),
    }]);
    let include: HashSet<String> = [
        "c1#/variable/0/value",
        "c1#/auth/oauth2/1/value",
        "vault:signing key",
    ]
    .map(String::from)
    .into();
    let sealed = apply(&mut value, &items, &include);
    assert_eq!(value["variable"][0]["value"], "https://api.test");
    assert_eq!(value["variable"][1]["value"], "");
    assert_eq!(value["variable"][2]["value"], "{{baseUrl}}");
    assert_eq!(value["auth"]["oauth2"][0]["value"], "app");
    assert_eq!(value["auth"]["oauth2"][1]["value"], "");
    let headers = &value["item"][0]["item"][0]["request"]["header"];
    assert_eq!(headers[0]["value"], "Bearer {{token}}");
    assert_eq!(headers[1]["value"], "");
    assert_eq!(headers[3]["value"], "{{vault:signing key}}");
    assert_eq!(
        sealed,
        Sealed {
            values: vec![("/auth/oauth2/1/value".into(), "oauth-secret".into())],
            vault: vec!["signing key".into()],
        }
    );
    assert!(!sealed.is_empty());
    assert!(apply(&mut value, &[], &include).is_empty());
}

#[test]
fn templates_and_personal_secrets_are_told_apart() {
    for (text, holds) in [
        ("", false),
        ("{{a}}", false),
        ("{{a}}{{b}}", false),
        ("Bearer {{token}}", false),
        ("Bearer abc", true),
        ("abc{{x}}", true),
        ("x-{{a}}", true),
        ("{{unclosed", true),
    ] {
        assert_eq!(holds_value(text), holds, "{text}");
    }
    for name in [
        "nexo-oauth2:t1",
        "team: Shop (1a2b)",
        "ai:anthropic",
        "ssh-p1",
        "db-password:c1",
    ] {
        assert!(is_personal_secret(name), "{name}");
    }
    assert!(!is_personal_secret("payments api key"));
    assert!(is_reference(" {{base}} ") && !is_reference("{{a}} {{b}}"));
    assert!(sensitive_name("Client_Secret") && !sensitive_name("client_id"));
}

#[test]
fn the_envelope_is_read_only_when_well_formed() {
    let envelope = Envelope {
        iterations: ITERATIONS,
        salt: "00".repeat(16),
        nonce: "11".repeat(12),
        data: "22".repeat(40),
    };
    let value = envelope.to_value();
    assert_eq!(read_envelope(&value).unwrap(), envelope);
    for (pointer, wrong) in [
        ("/kdf/iterations", json!(MAX_ITERATIONS + 1)),
        ("/kdf/iterations", json!(10)),
        ("/nonce", json!("zz")),
        ("/kdf/salt", json!("00")),
        ("/nexo", json!("other")),
    ] {
        let mut damaged = value.clone();
        *damaged.pointer_mut(pointer).unwrap() = wrong;
        assert!(read_envelope(&damaged).is_err(), "{pointer}");
    }
    let mut newer = value.clone();
    newer["version"] = json!(2);
    assert!(
        read_envelope(&newer)
            .unwrap_err()
            .to_string()
            .contains("newer Nexo")
    );

    let content = SealedContent {
        values: vec![("/values/1/value".into(), "1234".into())],
        vault: vec![("signing key".into(), "k".into(), vec!["api.test".into()])],
    };
    assert_eq!(SealedContent::read(&content.to_value()), content);
    let odd = json!({"values": [{"pointer": "values", "value": "x"}, {"value": 1}], "vault": [{}]});
    assert_eq!(SealedContent::read(&odd), SealedContent::default());
}
