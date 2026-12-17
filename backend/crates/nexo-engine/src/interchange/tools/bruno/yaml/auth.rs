//! Authorization in Bruno's YAML as the `auth` of its JSON (`{mode, <mode>: {…}}`), which
//! `auth::convert::from_bruno` reads.
use super::super::super::text;
use serde_json::{Map, Value, json};

/// `inherit`, `none`, or an object with its `type`; without one, `otherwise` (Bruno leaves
/// `none` out when it writes a request, and folders inherit).
pub(super) fn auth(auth: &Value, otherwise: &str) -> Value {
    let kind = text(&auth["type"]);
    let Some(written) = auth.as_object().filter(|_| !kind.is_empty()) else {
        let mode = auth
            .as_str()
            .filter(|mode| matches!(*mode, "inherit" | "none"))
            .unwrap_or(otherwise);
        return json!({"mode": mode});
    };
    let mut settings = written.clone();
    settings.remove("type");
    match kind.as_str() {
        "oauth2" => return json!({"mode": "oauth2", "oauth2": oauth2(auth)}),
        "apikey" if auth["placement"] == "query" => {
            settings.insert("placement".into(), json!("queryparams"));
        }
        "oauth1" => {
            let key = &auth["privateKey"];
            let (value, place) = match key.get("value") {
                Some(value) => (text(value), key["type"].as_str().unwrap_or("text")),
                None => (text(key), "text"),
            };
            settings.insert("privateKey".into(), json!(value));
            settings.insert("privateKeyType".into(), json!(place));
        }
        _ => {}
    }
    let key = if kind == "akamai-edgegrid" {
        "akamaiEdgegrid"
    } else {
        kind.as_str()
    };
    let mut converted = json!({"mode": kind});
    converted[key] = Value::Object(settings);
    converted
}

fn put(target: &mut Map<String, Value>, key: &str, value: &Value) {
    if !value.is_null() {
        target.insert(key.into(), value.clone());
    }
}

/// OAuth 2.0: its `flow`, `credentials`, `resourceOwner`, `tokenConfig`, `settings`, `pkce`
/// and `additionalParameters`, under the names of Bruno's JSON.
fn oauth2(auth: &Value) -> Value {
    let grant = match auth["flow"].as_str() {
        Some("resource_owner_password_credentials") => "password",
        Some(flow) => flow,
        None => "authorization_code",
    };
    let mut oauth2 = Map::new();
    put(&mut oauth2, "grantType", &json!(grant));
    for key in [
        "accessTokenUrl",
        "refreshTokenUrl",
        "authorizationUrl",
        "callbackUrl",
        "scope",
        "state",
    ] {
        put(&mut oauth2, key, &auth[key]);
    }
    let credentials = &auth["credentials"];
    put(&mut oauth2, "clientId", &credentials["clientId"]);
    put(&mut oauth2, "clientSecret", &credentials["clientSecret"]);
    put(
        &mut oauth2,
        "credentialsPlacement",
        &credentials["placement"],
    );
    put(&mut oauth2, "username", &auth["resourceOwner"]["username"]);
    put(&mut oauth2, "password", &auth["resourceOwner"]["password"]);
    let token = &auth["tokenConfig"];
    put(&mut oauth2, "credentialsId", &token["id"]);
    put(&mut oauth2, "tokenSource", &token["source"]);
    let placement = &token["placement"];
    if let Some(key) = placement.get("query") {
        put(&mut oauth2, "tokenPlacement", &json!("url"));
        put(&mut oauth2, "tokenQueryKey", key);
    } else if let Some(prefix) = placement.get("header") {
        put(&mut oauth2, "tokenPlacement", &json!("header"));
        put(&mut oauth2, "tokenHeaderPrefix", prefix);
    }
    put(
        &mut oauth2,
        "autoFetchToken",
        &auth["settings"]["autoFetchToken"],
    );
    put(
        &mut oauth2,
        "autoRefreshToken",
        &auth["settings"]["autoRefreshToken"],
    );
    if grant == "authorization_code" {
        let pkce = auth["pkce"].is_object() && auth["pkce"]["disabled"] != json!(true);
        put(&mut oauth2, "pkce", &json!(pkce));
    }
    let mut additional = Map::new();
    for (from, to) in [
        ("authorizationRequest", "authorization"),
        ("accessTokenRequest", "token"),
        ("refreshTokenRequest", "refresh"),
    ] {
        if let Some(rows) = auth["additionalParameters"][from].as_array() {
            let rows: Value = rows
                .iter()
                .map(|row| {
                    let place = match row["placement"].as_str() {
                        Some("query") => "queryparams",
                        Some("body") => "body",
                        _ => "headers",
                    };
                    json!({
                        "name": text(&row["name"]),
                        "value": text(&row["value"]),
                        "sendIn": place,
                        "enabled": row["disabled"] != json!(true),
                    })
                })
                .collect();
            additional.insert(to.into(), rows);
        }
    }
    if !additional.is_empty() {
        oauth2.insert("additionalParameters".into(), Value::Object(additional));
    }
    Value::Object(oauth2)
}
