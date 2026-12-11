//! MONGODB-OIDC: the tokens of the identity providers MongoDB servers sign people in with.
//! They are kept with the OAuth 2.0 tokens ("Manage Tokens", where deleting one signs out),
//! under a name that says the provider and the client, renewed with their refresh token, and
//! given to the MongoDB driver through its host when its server asks. When there is none to
//! give, the answer says what the interface signs in to, in the browser.
use super::*;
use nexo_application::ports::{
    IdentitySignIn, IdentityToken, IdentityTokenRequest, IdentityTokens,
};
use nexo_domain::text;

/// What every sign-in asks for besides the server's scopes: an ID token, and a refresh token
/// to renew it without signing in again (as Compass asks).
const SCOPES: [&str; 2] = ["openid", "offline_access"];
/// A token is renewed this long before it expires.
const MARGIN_MS: u64 = 60_000;

/// One token of a provider is looked up or renewed at a time, so two connections do not
/// spend the same refresh token.
static LOOKING_UP: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The name a provider's token is kept under.
pub fn token_name(issuer: &str, client_id: Option<&str>) -> String {
    match client_id.map(str::trim).filter(|client| !client.is_empty()) {
        Some(client) => format!("MONGODB-OIDC {issuer} {client}"),
        None => format!("MONGODB-OIDC {issuer}"),
    }
}

/// The scopes a sign-in asks for: Nexo's and the server's, each once.
pub fn scopes(requested: &[String]) -> Vec<String> {
    let mut scopes: Vec<String> = SCOPES.iter().map(|scope| scope.to_string()).collect();
    for scope in requested.iter().map(|scope| scope.trim()) {
        if !scope.is_empty() && !scopes.iter().any(|known| known == scope) {
            scopes.push(scope.to_string());
        }
    }
    scopes
}

/// The endpoints of an identity provider.
#[derive(Debug, PartialEq, Eq)]
pub struct Provider {
    pub authorization_endpoint: String,
    pub token_endpoint: String,
}

/// Where a provider publishes its configuration (OpenID Connect Discovery 1.0).
pub fn discovery_url(issuer: &str) -> Result<url::Url> {
    let parsed = url::Url::parse(issuer.trim())
        .ok()
        .filter(|url| ["http", "https"].contains(&url.scheme()))
        .ok_or_else(|| {
            invalid(text!(
                "The server named an identity provider that is not a web address: {issuer}",
                issuer
            ))
        })?;
    let base = parsed.as_str().trim_end_matches('/');
    url::Url::parse(&format!("{base}/.well-known/openid-configuration")).map_err(|_| {
        invalid(text!(
            "The identity provider {issuer} has an invalid address",
            issuer
        ))
    })
}

/// Reads a provider's configuration: it must be the provider asked for, and its endpoints
/// web addresses.
pub fn provider(issuer: &str, document: &str) -> Result<Provider> {
    let unreadable = || {
        invalid(text!(
            "The identity provider {issuer} gave an unreadable configuration",
            issuer
        ))
    };
    let document: Value = serde_json::from_str(document).map_err(|_| unreadable())?;
    let same = |named: &str| named.trim_end_matches('/') == issuer.trim().trim_end_matches('/');
    if !document["issuer"].as_str().is_some_and(same) {
        return Err(invalid(text!(
            "The configuration of the identity provider {issuer} names another provider",
            issuer
        )));
    }
    let endpoint = |field: &str| {
        document[field]
            .as_str()
            .and_then(|address| url::Url::parse(address).ok())
            .filter(|url| ["http", "https"].contains(&url.scheme()))
            .map(String::from)
            .ok_or_else(unreadable)
    };
    Ok(Provider {
        authorization_endpoint: endpoint("authorization_endpoint")?,
        token_endpoint: endpoint("token_endpoint")?,
    })
}

/// The settings of a refresh as a public client: its id in the body, no secret.
fn refresh_settings(provider: &Provider, request: &IdentityTokenRequest) -> Map<String, Value> {
    let mut settings = Map::new();
    settings.insert("accessTokenUrl".into(), json!(provider.token_endpoint));
    settings.insert(
        "clientId".into(),
        json!(request.client_id.clone().unwrap_or_default()),
    );
    settings.insert("client_authentication".into(), json!("body"));
    settings
}

impl Engine {
    /// A provider's endpoints, through the egress policy.
    async fn discover(&self, issuer: &str) -> Result<Provider> {
        let url = discovery_url(issuer)?;
        let client = self.client_for(&url).await?;
        let response = client
            .get(url)
            .header("accept", "application/json")
            .send()
            .await
            .map_err(transport::request_error)?;
        if !response.status().is_success() {
            return Err(invalid(text!(
                "The identity provider {issuer} did not give its configuration (HTTP {status})",
                issuer,
                status = response.status().as_u16()
            )));
        }
        provider(issuer, &read_limited(response, 256 * 1024).await?)
    }
    /// The access token kept under `id`, or its ID token.
    async fn kept(&self, id: &str, id_token: bool) -> Result<Option<String>> {
        let details = oauth2_tokens::details(&self.vault, id).await?;
        let field = if id_token { "idToken" } else { "accessToken" };
        Ok(details[field]
            .as_str()
            .filter(|token| !token.is_empty())
            .map(String::from))
    }
    /// Renews a token with its refresh token; `None` when it has none.
    async fn renew(&self, id: &str, request: &IdentityTokenRequest) -> Result<Option<String>> {
        let details = oauth2_tokens::details(&self.vault, id).await?;
        let Some(refresh) = details["refreshToken"].as_str().filter(|t| !t.is_empty()) else {
            return Ok(None);
        };
        let provider = self.discover(&request.issuer).await?;
        let settings = refresh_settings(&provider, request);
        let exchange = oauth2::token_request(&settings, oauth2::Exchange::Refresh(refresh))?;
        let token = self.post_token(exchange, &[]).await?;
        oauth2_tokens::replace(&self.vault, id, &token).await?;
        self.kept(id, request.id_token).await
    }
}

#[async_trait]
impl IdentityTokens for Engine {
    async fn identity_token(&self, request: IdentityTokenRequest) -> Result<IdentityToken> {
        let _looking_up = LOOKING_UP.lock().await;
        let name = token_name(&request.issuer, request.client_id.as_deref());
        let newest = oauth2_tokens::list(&self.vault)
            .await?
            .into_iter()
            .find(|token| token["name"].as_str() == Some(name.as_str()));
        if let Some(token) = newest {
            let id = token["id"].as_str().unwrap_or_default().to_string();
            let refused = request.refused.as_deref() == Some(id.as_str());
            let fresh = token["expiresAt"]
                .as_u64()
                .is_none_or(|at| at > now_ms() + MARGIN_MS);
            if fresh
                && !refused
                && let Some(value) = self.kept(&id, request.id_token).await?
            {
                return Ok(IdentityToken::Token { id, value });
            }
            // A provider that does not renew it now: the person signs in again.
            if let Ok(Some(value)) = self.renew(&id, &request).await {
                return Ok(IdentityToken::Token { id, value });
            }
        }
        let provider = self.discover(&request.issuer).await?;
        Ok(IdentityToken::SignIn(IdentitySignIn {
            issuer: request.issuer.clone(),
            client_id: request.client_id.clone(),
            scopes: scopes(&request.scopes),
            token_name: name,
            authorization_endpoint: provider.authorization_endpoint,
            token_endpoint: provider.token_endpoint,
        }))
    }
}

#[cfg(test)]
mod tests;
