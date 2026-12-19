use super::*;

fn sealed(password: &str, contents: Value) -> Vec<Value> {
    seal(&json!({"password": password, "contents": contents})).unwrap()["envelopes"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn secrets_sealed_with_a_password_open_with_it_into_their_places() {
    let envelopes = sealed(
        "correct horse",
        json!([
            {"values": [{"pointer": "/variable/0/value", "value": "s3cret"}],
             "vault": [{"name": "signing key", "value": "k-1", "allowedHosts": ["api.test"]}]},
            null,
            {"values": [{"pointer": "/values/1/value", "value": "1234"}]},
        ]),
    );
    assert!(envelopes[1].is_null());
    // One salt for the export, a nonce for each document.
    assert_eq!(envelopes[0]["kdf"]["salt"], envelopes[2]["kdf"]["salt"]);
    assert_ne!(envelopes[0]["nonce"], envelopes[2]["nonce"]);
    assert!(!envelopes[0].to_string().contains("s3cret"));

    let answer = json!({
        "kind": "collection", "name": "API",
        "value": {"variable": [{"key": "client_secret", "value": ""}], "nexoSecrets": envelopes[0]},
        "more": [
            {"kind": "environment", "name": "Dev", "value": {"values": [{"key": "a", "value": "x"}, {"key": "pin", "value": ""}], "nexoSecrets": envelopes[2]}},
            {"kind": "environment", "name": "Plain", "value": {"values": []}},
        ],
    });
    let opened = open(answer.clone(), &json!({"password": "correct horse"})).unwrap();
    assert_eq!(opened["value"]["variable"][0]["value"], "s3cret");
    assert_eq!(opened["more"][0]["value"]["values"][1]["value"], "1234");
    assert_eq!(opened["more"][0]["value"]["values"][0]["value"], "x");
    assert!(opened["value"].get("nexoSecrets").is_none());
    assert_eq!(
        opened["vault"],
        json!([{"name": "signing key", "value": "k-1", "allowedHosts": ["api.test"]}])
    );
    assert!(opened.get("sealedSecrets").is_none());

    // Without a password the secrets stay out and the answer says there were some.
    let unopened = open(answer.clone(), &json!({})).unwrap();
    assert_eq!(unopened["sealedSecrets"], true);
    assert!(unopened["value"].get("nexoSecrets").is_none());
    assert_eq!(unopened["value"]["variable"][0]["value"], "");
    assert!(unopened.get("vault").is_none());

    // A wrong password is said, and opens nothing.
    let refused = open(answer, &json!({"password": "wrong"})).unwrap_err();
    assert!(refused.to_string().contains("does not open"));
}

#[test]
fn a_damaged_envelope_or_a_pointer_elsewhere_changes_nothing() {
    let [envelope] = sealed(
        "pw",
        json!([{"values": [{"pointer": "/missing/0", "value": "x"}, {"pointer": "/name", "value": "y"}]}]),
    )
    .try_into()
    .unwrap();
    let answer = json!({"value": {"name": {"not": "a string"}, "nexoSecrets": envelope}});
    let opened = open(answer, &json!({"password": "pw"})).unwrap();
    assert_eq!(opened["value"], json!({"name": {"not": "a string"}}));

    let mut damaged = envelope.clone();
    damaged["data"] = json!("00".repeat(40));
    let answer = json!({"value": {"nexoSecrets": damaged}});
    assert!(open(answer, &json!({"password": "pw"})).is_err());
    let mut heavy = envelope;
    heavy["kdf"]["iterations"] = json!(50_000_000);
    let answer = json!({"value": {"nexoSecrets": heavy}});
    assert!(
        open(answer, &json!({"password": "pw"}))
            .unwrap_err()
            .to_string()
            .contains("damaged")
    );

    // Each export has one salt: a file with more than a few is not one of Nexo's.
    let salted = |_| sealed("pw", json!([{"values": []}])).remove(0);
    let many: Vec<Value> = (0..=MAX_KEYS).map(salted).collect();
    let more: Vec<Value> = many
        .iter()
        .map(|secrets| json!({"value": {"nexoSecrets": secrets}}))
        .collect();
    let answer = json!({"value": {}, "more": more});
    let refused = open(answer, &json!({"password": "pw"})).unwrap_err();
    assert!(refused.to_string().contains("damaged"));

    assert!(seal(&json!({"contents": []})).is_err());
    let long = "p".repeat(MAX_PASSWORD + 1);
    assert!(seal(&json!({"password": long, "contents": []})).is_err());
    // An answer without documents, or not an object, passes as it is.
    assert_eq!(open(json!([1]), &json!({})).unwrap(), json!([1]));
}
