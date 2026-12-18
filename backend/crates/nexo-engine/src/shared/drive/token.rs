//! The token Nexo reaches Drive with: kept with the OAuth 2.0 tokens under the name of its
//! client ("Manage Tokens", where deleting it signs out), renewed with its refresh token a
//! minute before it expires or when Drive refuses it, and asked for again in the browser
//! when it cannot be renewed. Each sign-in through the picker keeps a new token: the older
//! ones of the same client are deleted.
use super::google::{self, Client};
use crate::{Engine, now_ms, oauth2, oauth2_tokens, transport};
use nexo_domain::{Error, Result};
use serde_json::Value;

/// A token is renewed this long before it expires.
const MARGIN_MS: u64 = 60_000;

/// One token is looked up or renewed at a time, so two calls do not spend the same refresh
/// token.
static LOOKING_UP: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

impl Engine {
    /// The access token of `client`; renewed first when `refused` (Drive did not take it).
    pub(super) async fn drive_token(&self, client: &Client, refused: bool) -> Result<String> {
        let _looking_up = LOOKING_UP.lock().await;
        let name = client.token_name();
        let kept: Vec<Value> = oauth2_tokens::list(&self.vault)
            .await?
            .into_iter()
            .filter(|token| token["name"].as_str() == Some(name.as_str()))
            .collect();
        for older in kept.iter().skip(1) {
            oauth2_tokens::delete(&self.vault, older["id"].as_str().unwrap_or_default()).await?;
        }
        let Some(token) = kept.first() else {
            return Err(google::sign_in_again());
        };
        let id = token["id"].as_str().unwrap_or_default();
        let details = oauth2_tokens::details(&self.vault, id).await?;
        let fresh = details["expiresAt"]
            .as_u64()
            .is_none_or(|at| at > now_ms() + MARGIN_MS);
        let access = details["accessToken"].as_str().unwrap_or_default();
        if fresh && !refused && !access.is_empty() {
            return Ok(access.to_owned());
        }
        let Some(refresh) = details["refreshToken"].as_str().filter(|t| !t.is_empty()) else {
            return Err(google::sign_in_again());
        };
        let request = oauth2::token_request(
            &client.refresh_settings(),
            oauth2::Exchange::Refresh(refresh),
        )?;
        // Google refuses a refresh token the person revoked: they sign in again.
        let renewed = self
            .post_token(request, &[])
            .await
            .map_err(|_| google::sign_in_again())?;
        oauth2_tokens::replace(&self.vault, id, &renewed).await?;
        let details = oauth2_tokens::details(&self.vault, id).await?;
        details["accessToken"]
            .as_str()
            .filter(|token| !token.is_empty())
            .map(String::from)
            .ok_or_else(google::sign_in_again)
    }

    /// Sends what `build` makes with the token, through the egress policy; once more with a
    /// renewed token when Drive refuses it.
    pub(super) async fn drive_call(
        &self,
        client: &Client,
        url: &url::Url,
        build: impl Fn(&reqwest::Client, &str) -> reqwest::RequestBuilder,
    ) -> Result<reqwest::Response> {
        let http = self.client_for(url).await?;
        let mut refused = false;
        loop {
            let token = self.drive_token(client, refused).await?;
            let response = build(&http, &token)
                .bearer_auth(&token)
                .send()
                .await
                .map_err(transport::request_error)?;
            if response.status().as_u16() != 401 {
                return Ok(response);
            }
            if refused {
                return Err(google::sign_in_again());
            }
            refused = true;
        }
    }
}

/// The body of a refusal, to tell its reason; empty when it cannot be read.
pub(super) async fn refusal(response: reqwest::Response) -> Error {
    let status = response.status().as_u16();
    let body = transport::read_limited(response, 64 * 1024)
        .await
        .unwrap_or_default();
    google::refused(status, &body)
}
