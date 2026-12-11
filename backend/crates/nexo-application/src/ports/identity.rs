//! Tokens of the identity providers database servers sign people in with (MongoDB's
//! MONGODB-OIDC). The engine keeps them with the OAuth 2.0 tokens and renews them; a database
//! driver asks for one through its host when its server needs it.
use async_trait::async_trait;
use nexo_domain::Result;
use serde::Serialize;

/// What a driver asks for: the provider and client its server named and the scopes it asks
/// for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IdentityTokenRequest {
    pub issuer: String,
    pub client_id: Option<String>,
    pub scopes: Vec<String>,
    /// The ID token instead of the access token.
    pub id_token: bool,
    /// The id of the token the server no longer accepts: it is renewed, or the person signs
    /// in again, instead of giving it back.
    pub refused: Option<String>,
}

/// What the person signs in to, in the browser, when no token can be given: the interface
/// signs in with it as an OAuth 2.0 authorization code with PKCE and keeps the token under
/// `token_name`, where the engine finds it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentitySignIn {
    pub issuer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    pub scopes: Vec<String>,
    pub token_name: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
}

/// A token, or the sign-in it needs first.
#[derive(Clone, PartialEq, Eq)]
pub enum IdentityToken {
    Token { id: String, value: String },
    SignIn(IdentitySignIn),
}
impl std::fmt::Debug for IdentityToken {
    /// Never shows the token.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Token { id, .. } => formatter
                .debug_struct("Token")
                .field("id", id)
                .field("value", &"[redacted]")
                .finish(),
            Self::SignIn(sign_in) => formatter.debug_tuple("SignIn").field(sign_in).finish(),
        }
    }
}

#[async_trait]
pub trait IdentityTokens: Send + Sync {
    async fn identity_token(&self, request: IdentityTokenRequest) -> Result<IdentityToken>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_never_shown_and_a_sign_in_travels_in_camel_case() {
        let token = IdentityToken::Token {
            id: "t1".into(),
            value: "secret-jwt".into(),
        };
        assert!(!format!("{token:?}").contains("secret-jwt"));
        let sign_in = IdentitySignIn {
            issuer: "https://idp.test".into(),
            token_name: "n".into(),
            ..IdentitySignIn::default()
        };
        let value = serde_json::to_value(&sign_in).unwrap();
        assert_eq!(value["tokenName"], "n");
        assert!(value.get("clientId").is_none());
        assert!(format!("{:?}", IdentityToken::SignIn(sign_in)).contains("idp.test"));
    }
}
