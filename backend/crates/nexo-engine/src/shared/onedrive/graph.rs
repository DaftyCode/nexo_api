//! Microsoft's side of a shared collection in OneDrive or SharePoint: where Graph and the
//! sign-in are, the OAuth client Nexo signs in with (a public client with PKCE: no secret),
//! the settings of that sign-in and what each refusal of Graph means to the person.
use base64::Engine as _;
use nexo_domain::{Error, Result, text};
use serde_json::{Map, Value, json};

/// Where Microsoft Graph is.
const API: &str = "https://graph.microsoft.com/v1.0";
/// Where Microsoft signs people in and gives tokens, before the tenant.
const LOGIN: &str = "https://login.microsoftonline.com";
/// The files the person may open or change, also those others shared with them, and the
/// refresh token that keeps Nexo signed in.
pub const SCOPE: &str = "https://graph.microsoft.com/Files.ReadWrite.All offline_access";

#[cfg(test)]
thread_local! {
    /// The Graph played by a unit test, on the thread that runs it.
    pub static TEST_API: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// `NEXO_MICROSOFT_API_URL` puts Graph, the sign-in and the tokens on one server: only the
/// tests set it.
fn test_base() -> Option<String> {
    #[cfg(test)]
    if let Some(base) = TEST_API.with(|base| base.borrow().clone()) {
        return Some(base);
    }
    std::env::var("NEXO_MICROSOFT_API_URL")
        .ok()
        .map(|base| base.trim_end_matches('/').to_owned())
        .filter(|base| !base.is_empty())
}
pub fn api() -> String {
    test_base().unwrap_or_else(|| API.into())
}
fn auth_url(tenant: &str) -> String {
    test_base().map_or_else(
        || format!("{LOGIN}/{tenant}/oauth2/v2.0/authorize"),
        |base| format!("{base}/auth"),
    )
}
fn token_url(tenant: &str) -> String {
    test_base().map_or_else(
        || format!("{LOGIN}/{tenant}/oauth2/v2.0/token"),
        |base| format!("{base}/token"),
    )
}

/// Whether `tenant` is one Microsoft's sign-in takes: `common`, `organizations`,
/// `consumers`, a directory id or a domain.
fn is_tenant(tenant: &str) -> bool {
    (1..=100).contains(&tenant.len())
        && tenant
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'.')
        && !tenant.starts_with('.')
        && !tenant.contains("..")
}

/// The OAuth client Nexo signs in to Microsoft with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    pub id: String,
    /// The directory people sign in to: `common` takes every account.
    pub tenant: String,
}
impl Client {
    /// The client of a payload (`resolvedClient`, the person's own, registered in their
    /// organization), or the one this Nexo was built with.
    pub fn of(payload: &Value) -> Result<Self> {
        let given = &payload["resolvedClient"];
        let text = |name: &str| given[name].as_str().unwrap_or_default().trim().to_owned();
        let id = match text("id") {
            id if !id.is_empty() => id,
            _ => option_env!("NEXO_MICROSOFT_CLIENT_ID")
                .unwrap_or_default()
                .trim()
                .to_owned(),
        };
        if id.is_empty() {
            return Err(Error::Validation(text!(
                "This Nexo has no Microsoft client of its own: add yours under Your own Microsoft client"
            )));
        }
        let tenant = match text("tenant") {
            tenant if tenant.is_empty() => "common".to_owned(),
            tenant if is_tenant(&tenant) => tenant,
            _ => {
                return Err(Error::Validation(text!(
                    "The directory of your own Microsoft client is a directory id or a domain"
                )));
            }
        };
        Ok(Self { id, tenant })
    }
    /// The name the token is kept under, with the OAuth 2.0 tokens ("Manage Tokens").
    pub fn token_name(&self) -> String {
        format!("OneDrive {}", self.id)
    }
    /// The settings that renew a token: a public client sends no secret.
    pub fn refresh_settings(&self) -> Map<String, Value> {
        let mut settings = Map::new();
        settings.insert("accessTokenUrl".into(), json!(token_url(&self.tenant)));
        settings.insert("clientId".into(), json!(self.id));
        settings.insert("clientSecret".into(), json!(""));
        settings.insert("client_authentication".into(), json!("body"));
        settings.insert("scope".into(), json!(SCOPE));
        settings
    }
}

/// The sign-in, as an OAuth 2.0 authorization code with PKCE that comes back to any free port
/// of this computer (`localhost`, which Microsoft takes with any port).
pub fn sign_in_settings(client: &Client) -> Map<String, Value> {
    let mut settings = client.refresh_settings();
    for (key, value) in [
        ("grant_type", "authorization_code_with_pkce"),
        ("authUrl", auth_url(&client.tenant).as_str()),
        ("redirect_uri", "http://localhost:0/"),
        ("challengeAlgorithm", "S256"),
    ] {
        settings.insert(key.into(), json!(value));
    }
    settings.insert("tokenName".into(), json!(client.token_name()));
    let row = |key: &str, value: &str| json!({"key": key, "value": value, "enabled": true});
    settings.insert(
        "authRequestParams".into(),
        json!([row("prompt", "select_account")]),
    );
    settings
}

/// The id Graph's `/shares` takes for a link: `u!` and the link in unpadded base64url.
pub fn share_id(link: &str) -> String {
    format!(
        "u!{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(link)
    )
}

/// What asks the person to sign in again.
pub fn sign_in_again() -> Error {
    Error::SignIn(text!("Sign in to OneDrive to reach the shared collection"))
}

/// What a refusal of Graph means. `404` is answered by each call: an item that is not there,
/// or that the person may not see.
pub fn refused(status: u16) -> Error {
    match status {
        401 => sign_in_again(),
        403 => Error::Validation(text!(
            "Your Microsoft account may not open or change this shared collection: ask its owner to let you edit it"
        )),
        409 => Error::Validation(text!(
            "A file with that name is already in that folder of OneDrive"
        )),
        412 => Error::Conflict,
        423 => Error::Unavailable(text!(
            "OneDrive has the shared collection locked: try again in a moment"
        )),
        429 | 500..=599 => {
            Error::Unavailable(text!("OneDrive asks Nexo to wait: try again in a moment"))
        }
        status => Error::Validation(text!(
            "OneDrive refused the request (HTTP {status})",
            status
        )),
    }
}

/// An item that is no longer where its location says.
pub fn gone() -> Error {
    Error::Validation(text!(
        "The shared collection is no longer in OneDrive: it was deleted or moved to the recycle bin"
    ))
}

/// The words of a Graph answer that is not what Nexo expected.
pub fn unreadable() -> Error {
    Error::Infrastructure(text!("OneDrive gave an unreadable answer"))
}
