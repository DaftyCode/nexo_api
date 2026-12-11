//! Tokens of an identity provider a server signs people in with (MongoDB's MONGODB-OIDC). The
//! driver asks the host for one with `auth.token` when its server needs it; the host keeps
//! the tokens in its vault, renews them and has the person sign in in the browser. A driver
//! never signs in itself, and keeps a token only as long as its connection uses it.
//!
//! When the host has no token it can give, it answers with an `auth` error whose detail is
//! `{"oidc": …}`: what the interface needs to have the person sign in.
use serde::{Deserialize, Serialize};

/// What `auth.token` asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TokenParams {
    /// The connection that needs it: only one the driver was asked to open.
    pub connection: String,
    /// The identity provider the server named.
    pub issuer: String,
    /// The client the server says to sign in as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    /// The scopes the server asks for, besides `openid` and `offline_access`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scopes: Vec<String>,
    /// The ID token instead of the access token, for the servers configured that way.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub id_token: bool,
    /// The id of the token the server no longer accepts: the host renews it, or has the
    /// person sign in again, instead of giving it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

/// The host's answer: a token, and the id that names it without showing it.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Token {
    pub id: String,
    pub token: String,
}
impl std::fmt::Debug for Token {
    /// Never shows the token.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Token")
            .field("id", &self.id)
            .field("token", &"[redacted]")
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn travels_in_camel_case_without_empty_fields_and_never_shows_the_token() {
        let params = TokenParams {
            connection: "c".into(),
            issuer: "https://idp.test".into(),
            ..TokenParams::default()
        };
        assert_eq!(
            serde_json::to_value(&params).unwrap(),
            json!({"connection": "c", "issuer": "https://idp.test"})
        );
        let full: TokenParams = serde_json::from_value(json!({
            "connection": "c", "issuer": "i", "clientId": "app", "scopes": ["read"],
            "idToken": true, "refused": "t1"
        }))
        .unwrap();
        assert_eq!(full.client_id.as_deref(), Some("app"));
        assert!(full.id_token);
        assert_eq!(full.refused.as_deref(), Some("t1"));
        assert!(
            serde_json::from_value::<TokenParams>(
                json!({"connection": "c", "issuer": "i", "x": 1})
            )
            .is_err()
        );
        let token = Token {
            id: "t1".into(),
            token: "secret-jwt".into(),
        };
        assert!(!format!("{token:?}").contains("secret-jwt"));
    }

    /// A host that gives `t1` and, once the server refused it, asks to sign in again.
    struct Host;
    #[async_trait::async_trait]
    impl crate::Handler for Host {
        async fn request(
            &self,
            method: &str,
            params: serde_json::Value,
        ) -> crate::Result<serde_json::Value> {
            assert_eq!(method, crate::methods::AUTH_TOKEN);
            if params["refused"] == "t1" {
                return Err(crate::DriverError::auth(crate::text!("Sign in again"))
                    .with_detail(json!({"oidc": {"issuer": params["issuer"]}})));
            }
            Ok(json!({"id": "t1", "token": "jwt"}))
        }
        async fn notification(&self, _method: &str, _params: serde_json::Value) {}
    }

    #[tokio::test]
    async fn the_driver_asks_the_host_and_learns_where_to_sign_in() {
        let (driver_out, host_in) = tokio::io::duplex(1024);
        let (host_out, driver_in) = tokio::io::duplex(1024);
        let (_host, _) = crate::Peer::start(host_in, host_out, |_| Host);
        let (driver, _) = crate::Peer::start(driver_in, driver_out, |_| Host);
        let link = crate::HostLink::new(driver);
        let mut params = TokenParams {
            connection: "c".into(),
            issuer: "https://idp.test".into(),
            ..TokenParams::default()
        };
        let token = link.token(&params).await.unwrap();
        assert_eq!((token.id.as_str(), token.token.as_str()), ("t1", "jwt"));
        params.refused = Some(token.id);
        let error = link.token(&params).await.unwrap_err();
        assert_eq!(error.code, crate::ErrorCode::Auth);
        assert_eq!(
            error.detail.as_deref(),
            Some(&json!({"oidc": {"issuer": "https://idp.test"}}))
        );
    }
}
