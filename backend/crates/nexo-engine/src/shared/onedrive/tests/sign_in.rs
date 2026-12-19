//! Signing in to Microsoft: the token renewed or a sign-in asked, the way back to a free
//! port of localhost, and the client the payload names.
use super::*;

#[tokio::test]
async fn an_expired_token_is_renewed_keeping_the_new_refresh_token_or_a_sign_in_is_asked() {
    let (engine, _data, graph) = signed_in(-1).await;
    graph
        .lock()
        .unwrap()
        .put(FILE, "Team.nexo-collection", FOLDER, &plain("/a"));
    graph.lock().unwrap().renews = true;
    engine.onedrive_read(&at(FILE)).await.unwrap();
    let token = asked(&graph, "TOKEN").remove(0);
    assert!(token.contains("refresh_token=refresh-1") && token.contains("client_id=own-client"));
    assert!(!token.contains("client_secret"), "{token}");
    let kept = oauth2_tokens::list(&engine.vault).await.unwrap();
    let details = oauth2_tokens::details(&engine.vault, kept[0]["id"].as_str().unwrap())
        .await
        .unwrap();
    assert_eq!(details["refreshToken"], "refresh-2");
    graph.lock().unwrap().valid.clear();
    graph.lock().unwrap().renews = false;
    let refused = engine.onedrive_read(&at(FILE)).await;
    assert!(matches!(refused, Err(Error::SignIn(_))), "{refused:?}");
    let other = json!({"location": {"kind": "onedrive", "drive": DRIVE, "file": FILE},
                       "resolvedClient": {"id": "other"}});
    assert!(matches!(
        engine.onedrive_read(&other).await,
        Err(Error::SignIn(_))
    ));
}

#[tokio::test]
async fn the_sign_in_comes_back_to_a_free_port_of_localhost() {
    let (engine, _data, graph) = signed_in(3_600_000).await;
    graph.lock().unwrap().renews = true;
    let started = engine
        .onedrive_sign_in(&json!({"resolvedClient": client(), "openBrowser": false}))
        .await
        .unwrap();
    assert_eq!(started["provider"], "onedrive");
    assert_eq!(started["picker"], false);
    let address = url::Url::parse(started["authorizationUrl"].as_str().unwrap()).unwrap();
    let query: std::collections::HashMap<String, String> =
        address.query_pairs().into_owned().collect();
    assert_eq!(query["scope"], graph::SCOPE);
    assert_eq!(query["prompt"], "select_account");
    assert_eq!(query["code_challenge_method"], "S256");
    let redirect = started["redirectUri"]
        .as_str()
        .unwrap()
        .replace("localhost", "127.0.0.1");
    assert!(!redirect.contains(":0/"), "{redirect}");
    let back = format!("{redirect}?code=c1&state={}", query["state"]);
    assert!(reqwest::get(&back).await.unwrap().status().is_success());
    let done = engine
        .oauth2_progress(started["session"].as_str().unwrap())
        .await
        .unwrap();
    assert_eq!(done["state"], "done", "{done}");
    assert_eq!(done["token"]["name"], "OneDrive own-client");
}

#[test]
fn the_client_comes_from_the_payload_and_its_directory_is_checked() {
    let own =
        graph::Client::of(&json!({"resolvedClient": {"id": " mine ", "tenant": "contoso.com"}}))
            .unwrap();
    assert_eq!(
        (own.id.as_str(), own.tenant.as_str()),
        ("mine", "contoso.com")
    );
    let common = graph::Client::of(&json!({"resolvedClient": {"id": "mine"}})).unwrap();
    assert_eq!(common.tenant, "common");
    for tenant in ["a/b", "..", ".x", "a b"] {
        let payload = json!({"resolvedClient": {"id": "mine", "tenant": tenant}});
        assert!(graph::Client::of(&payload).is_err(), "{tenant}");
    }
    if option_env!("NEXO_MICROSOFT_CLIENT_ID").is_none() {
        assert!(graph::Client::of(&json!({})).is_err());
    }
    assert_eq!(
        graph::share_id("https://1drv.ms/u/s!A?b"),
        "u!aHR0cHM6Ly8xZHJ2Lm1zL3UvcyFBP2I"
    );
    assert!(matches!(graph::refused(412), Error::Conflict));
    assert!(matches!(graph::refused(401), Error::SignIn(_)));
    for status in [403, 409, 423, 429, 503, 418] {
        assert!(!graph::refused(status).to_string().is_empty());
    }
}
