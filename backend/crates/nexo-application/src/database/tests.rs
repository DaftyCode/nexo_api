use super::{
    confirmed,
    connection::{check_same, matches_template},
    writes::expected,
};
use crate::payloads::MongoConnection;
use serde_json::json;

#[test]
fn a_connection_may_differ_only_by_its_variables() {
    assert!(matches_template("mongodb://h", "mongodb://h"));
    assert!(!matches_template("mongodb://h", "mongodb://other"));
    assert!(matches_template(
        "mongodb://{{host}}:27017/{{db}}?tls=true",
        "mongodb://db.test:27017/shop?tls=true"
    ));
    assert!(!matches_template(
        "mongodb://{{host}}:27017/?tls=true",
        "mongodb://db.test:27018/?tls=true"
    ));
    assert!(!matches_template("mongodb://{{host}}/x", "mongodb://a/y"));
    let stored = json!({"uri": "mongodb://ana@{{host}}", "password": "{{vault:p}}"});
    let sent = |uri: &str, password: Option<&str>| MongoConnection {
        uri: uri.into(),
        password: password.map(String::from),
        ..Default::default()
    };
    assert!(check_same(&stored, &sent("mongodb://ana@db.test", Some("{{vault:p}}"))).is_ok());
    assert!(check_same(&stored, &sent("mongodb://ana@db.test", Some("typed"))).is_err());
    assert!(
        check_same(
            &stored,
            &sent("mongodb://root@db.test", Some("{{vault:p}}"))
        )
        .is_err()
    );
    assert!(check_same(&stored, &sent("mongodb://ana@db.test", None)).is_err());
}

#[test]
fn many_documents_need_their_count_and_everything_needs_the_name() {
    assert!(expected(true, None).is_err());
    assert_eq!(expected(true, Some(3)).unwrap(), Some(3));
    assert_eq!(expected(false, Some(3)).unwrap(), None);
    assert!(confirmed(Some(" orders "), "orders", "collection").is_ok());
    assert_eq!(
        confirmed(Some("order"), "orders", "collection")
            .unwrap_err()
            .to_string(),
        "Type the name of the collection to confirm: orders"
    );
    assert!(confirmed(None, "shop", "database").is_err());
}

#[test]
fn a_saved_connection_keeps_its_route_for_scripts() {
    let route = json!({"via": "socks5", "host": "proxy.test", "port": 1080});
    let saved = super::saved_connection(
        &json!({"uri": "mongodb://db.test", "nexoRoute": route}),
        &serde_json::Map::new(),
    );
    assert_eq!(saved, json!({"uri": "mongodb://db.test", "route": route}));
    let direct = super::saved_connection(&json!({"uri": "mongodb://db.test"}), &Default::default());
    assert!(direct.get("route").is_none());
}

#[test]
fn trusting_the_servers_with_the_oidc_sign_in_is_part_of_the_saved_connection() {
    let stored =
        json!({"uri": "mongodb://db.test/?authMechanism=MONGODB-OIDC", "oidc": {"trusted": true}});
    let sent = |trusted: Option<bool>| MongoConnection {
        uri: "mongodb://db.test/?authMechanism=MONGODB-OIDC".into(),
        oidc: Some(crate::payloads::MongoOidc {
            trusted,
            ..Default::default()
        }),
        ..Default::default()
    };
    assert!(check_same(&stored, &sent(Some(true))).is_ok());
    assert!(check_same(&stored, &sent(Some(false))).is_err());
    assert!(check_same(&stored, &sent(None)).is_err());
    let untrusted = json!({"uri": "mongodb://db.test/?authMechanism=MONGODB-OIDC"});
    assert!(check_same(&untrusted, &sent(None)).is_ok());
    assert!(check_same(&untrusted, &sent(Some(true))).is_err());
}

#[test]
fn a_saved_connection_keeps_only_the_oidc_settings_the_payload_knows() {
    let saved = super::saved_connection(
        &json!({"uri": "mongodb://db.test", "oidc": {
            "trusted": true, "idToken": "yes", "redirectUri": "http://localhost:27097/redirect", "other": 1
        }}),
        &serde_json::Map::new(),
    );
    assert_eq!(
        saved["oidc"],
        json!({"trusted": true, "redirectUri": "http://localhost:27097/redirect"})
    );
    let payload: MongoConnection = serde_json::from_value(saved).unwrap();
    assert_eq!(payload.oidc.unwrap().trusted, Some(true));
    let none = super::saved_connection(&json!({"uri": "u", "oidc": {"x": 1}}), &Default::default());
    assert!(none.get("oidc").is_none());
}
