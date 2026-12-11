use super::*;
use crate::connections::Connection;
use nexo_application::ports::IdentitySignIn;
use nexo_driver_sdk::ErrorCode;
use std::{net::SocketAddr, time::Instant};

/// Allows every destination.
struct Open;
#[async_trait]
impl NetworkPolicy for Open {
    async fn check_destination(&self, _host: &str, _port: u16) -> nexo_domain::Result<()> {
        Ok(())
    }
    async fn resolve_destination(
        &self,
        _host: &str,
        _port: u16,
    ) -> nexo_domain::Result<Vec<SocketAddr>> {
        Ok(Vec::new())
    }
}

/// Gives `t1` and, once the server refused it, asks to sign in.
struct Tokens;
#[async_trait]
impl IdentityTokens for Tokens {
    async fn identity_token(
        &self,
        request: IdentityTokenRequest,
    ) -> nexo_domain::Result<IdentityToken> {
        if request.client_id.as_deref() == Some("broken") {
            return Err(nexo_domain::Error::Validation(text!(
                "The provider is down"
            )));
        }
        Ok(match request.refused {
            Some(_) => IdentityToken::SignIn(IdentitySignIn {
                issuer: request.issuer,
                token_name: "MONGODB-OIDC https://idp.test".into(),
                ..IdentitySignIn::default()
            }),
            None => IdentityToken::Token {
                id: "t1".into(),
                value: "jwt-value".into(),
            },
        })
    }
}

fn host(identity: Option<Arc<dyn IdentityTokens>>) -> Answers {
    let connections = Arc::new(Connections::default());
    connections
        .open(
            "c",
            Connection {
                module: "mongodb".into(),
                generation: 1,
                secret_hosts: Vec::new(),
                last_used: Instant::now(),
                destinations: Vec::new(),
                held: false,
                route: ConnectionRoute::default(),
                forwards: Vec::new(),
                idle: None,
                keep_alive: None,
                pinged: Instant::now(),
            },
        )
        .unwrap();
    Answers {
        module: "mongodb".into(),
        network: Arc::new(Open),
        connections,
        secrets: Arc::default(),
        log: Arc::new(|_, _, _| {}),
        identity,
    }
}

#[tokio::test]
async fn gives_a_token_only_to_a_connection_it_opened_and_keeps_it_out_of_the_log() {
    let answers = host(Some(Arc::new(Tokens)));
    let ask = |params: Value| answers.request(methods::AUTH_TOKEN, params);
    let token = ask(json!({"connection": "c", "issuer": "https://idp.test"}))
        .await
        .unwrap();
    assert_eq!(token, json!({"id": "t1", "token": "jwt-value"}));
    assert_eq!(
        answers.secrets.text("Bearer jwt-value"),
        "Bearer [REDACTED]"
    );

    let unknown = ask(json!({"connection": "other", "issuer": "i"}))
        .await
        .unwrap_err();
    assert_eq!(unknown.code, ErrorCode::Invalid);
    let malformed = ask(json!({"connection": "c"})).await.unwrap_err();
    assert_eq!(malformed.code, ErrorCode::Invalid);
    let failing = ask(json!({"connection": "c", "issuer": "i", "clientId": "broken"}))
        .await
        .unwrap_err();
    assert_eq!(failing.message, "The provider is down");
}

#[tokio::test]
async fn says_where_to_sign_in_when_there_is_no_token_to_give() {
    let answers = host(Some(Arc::new(Tokens)));
    let refused = answers
        .request(
            methods::AUTH_TOKEN,
            json!({"connection": "c", "issuer": "https://idp.test", "refused": "t1"}),
        )
        .await
        .unwrap_err();
    assert_eq!(refused.code, ErrorCode::Auth);
    assert_eq!(
        refused.message,
        "Sign in with https://idp.test to use this connection"
    );
    let detail = refused.detail.unwrap();
    assert_eq!(detail["oidc"]["issuer"], "https://idp.test");
    assert_eq!(detail["oidc"]["tokenName"], "MONGODB-OIDC https://idp.test");

    let without = host(None)
        .request(
            methods::AUTH_TOKEN,
            json!({"connection": "c", "issuer": "https://idp.test"}),
        )
        .await
        .unwrap_err();
    assert_eq!(without.code, ErrorCode::Unsupported);
}
