//! Google's side of a shared collection in Drive: where its API and its sign-in are, the
//! OAuth client Nexo signs in with, the settings of that sign-in (with Google's file picker
//! for Nexo's own client) and what each refusal of Drive means to the person.
use nexo_domain::{Error, Result, text};
use serde_json::{Map, Value, json};

/// Where the Drive API is.
const API: &str = "https://www.googleapis.com";
/// Where Google signs people in and gives tokens.
const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
/// Only the files the person picks or Nexo creates (Nexo's own client).
pub const SCOPE_FILES: &str = "https://www.googleapis.com/auth/drive.file";
/// Every file of the person (their own client), so a folder brings its files by itself.
pub const SCOPE_ALL: &str = "https://www.googleapis.com/auth/drive";

#[cfg(test)]
thread_local! {
    /// The Drive played by a unit test, on the thread that runs it.
    pub static TEST_API: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// `NEXO_GOOGLE_API_URL` puts the API, the sign-in and the tokens on one server: only the
/// tests set it.
fn test_base() -> Option<String> {
    #[cfg(test)]
    if let Some(base) = TEST_API.with(|base| base.borrow().clone()) {
        return Some(base);
    }
    std::env::var("NEXO_GOOGLE_API_URL")
        .ok()
        .map(|base| base.trim_end_matches('/').to_owned())
        .filter(|base| !base.is_empty())
}
pub fn api() -> String {
    test_base().unwrap_or_else(|| API.into())
}
fn auth_url() -> String {
    test_base().map_or_else(|| AUTH_URL.into(), |base| format!("{base}/auth"))
}
pub fn token_url() -> String {
    test_base().map_or_else(|| TOKEN_URL.into(), |base| format!("{base}/token"))
}

/// The OAuth client Nexo signs in to Google with.
#[derive(Clone, PartialEq, Eq)]
pub struct Client {
    pub id: String,
    pub secret: String,
    /// The person's own client: it may ask for every file.
    pub own: bool,
}
impl std::fmt::Debug for Client {
    /// Never shows the secret.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Client")
            .field("id", &self.id)
            .field("own", &self.own)
            .finish()
    }
}
impl Client {
    /// The client of a payload (`resolvedClient`, the person's own), or the one this Nexo was
    /// built with.
    pub fn of(payload: &Value) -> Result<Self> {
        let given = &payload["resolvedClient"];
        let text = |name: &str| given[name].as_str().unwrap_or_default().trim().to_owned();
        if !text("id").is_empty() {
            return Ok(Self {
                id: text("id"),
                secret: text("secret"),
                own: true,
            });
        }
        let id = option_env!("NEXO_GOOGLE_CLIENT_ID").unwrap_or_default();
        let secret = option_env!("NEXO_GOOGLE_CLIENT_SECRET").unwrap_or_default();
        if id.trim().is_empty() {
            return Err(Error::Validation(text!(
                "This Nexo has no Google client of its own: add yours under Your own Google client"
            )));
        }
        Ok(Self {
            id: id.trim().into(),
            secret: secret.trim().into(),
            own: false,
        })
    }
    /// The name the token is kept under, with the OAuth 2.0 tokens ("Manage Tokens").
    pub fn token_name(&self) -> String {
        format!("Google Drive {}", self.id)
    }
    /// The settings that renew a token.
    pub fn refresh_settings(&self) -> Map<String, Value> {
        let mut settings = Map::new();
        settings.insert("accessTokenUrl".into(), json!(token_url()));
        settings.insert("clientId".into(), json!(self.id));
        settings.insert("clientSecret".into(), json!(self.secret));
        settings.insert("client_authentication".into(), json!("body"));
        settings
    }
}

/// What the person picks in Google's file picker: the file or the folder of the link.
pub struct Pick<'a> {
    pub ids: &'a [String],
    pub folder: bool,
}

/// The sign-in, as an OAuth 2.0 authorization code with PKCE that comes back to any free port
/// of this computer. Nexo's own client shows Google's file picker on the file or folder of
/// the link, and Drive lets Nexo open what the person picks there.
pub fn sign_in_settings(client: &Client, pick: &Pick) -> Map<String, Value> {
    let row = |key: &str, value: &str| json!({"key": key, "value": value, "enabled": true});
    let mut rows = vec![row("access_type", "offline"), row("prompt", "consent")];
    if !client.own {
        rows.push(row("trigger_onepick", "true"));
        rows.push(row("allow_multiple", "true"));
        if pick.folder {
            rows.push(row("allow_folder_selection", "true"));
        }
        if !pick.ids.is_empty() {
            rows.push(row("file_ids", &pick.ids.join(",")));
        }
    }
    let mut settings = client.refresh_settings();
    for (key, value) in [
        ("grant_type", "authorization_code_with_pkce"),
        ("authUrl", auth_url().as_str()),
        ("scope", if client.own { SCOPE_ALL } else { SCOPE_FILES }),
        ("redirect_uri", "http://127.0.0.1:0/"),
        ("challengeAlgorithm", "S256"),
    ] {
        settings.insert(key.into(), json!(value));
    }
    settings.insert("tokenName".into(), json!(client.token_name()));
    settings.insert("authRequestParams".into(), Value::Array(rows));
    settings
}

/// What asks the person to sign in again.
pub fn sign_in_again() -> Error {
    Error::SignIn(text!(
        "Sign in to Google Drive to reach the shared collection"
    ))
}

/// The reason Drive gives for a refusal (`error.errors[0].reason`).
fn reason(body: &str) -> String {
    let body: Value = serde_json::from_str(body).unwrap_or_default();
    body["error"]["errors"][0]["reason"]
        .as_str()
        .or(body["error"]["status"].as_str())
        .unwrap_or_default()
        .to_owned()
}

/// What a refusal of Drive means. `404` is answered by each call: a file that is not there,
/// or that Nexo may not see yet.
pub fn refused(status: u16, body: &str) -> Error {
    let busy = || {
        Error::Unavailable(text!(
            "Google Drive asks Nexo to wait: try again in a moment"
        ))
    };
    match (status, reason(body).as_str()) {
        (401, _) => sign_in_again(),
        (403, "appNotAuthorizedToFile" | "appNotAuthorizedToChild") => Error::SignIn(text!(
            "Google Drive does not let Nexo open this file yet: sign in and pick it"
        )),
        (403, "insufficientFilePermissions" | "cannotModifyViewersCanCopyContent") => {
            Error::Validation(text!(
                "Your Google account may only view this shared collection: ask its owner to let you edit it"
            ))
        }
        (403, "domainPolicy") => Error::Validation(text!(
            "Your organization's Google Workspace does not let Nexo reach Drive"
        )),
        (403, "userRateLimitExceeded" | "rateLimitExceeded") | (429, _) | (500..=599, _) => busy(),
        (status, _) => Error::Validation(text!(
            "Google Drive refused the request (HTTP {status})",
            status
        )),
    }
}

/// Why Drive refused a new file in a folder: with Nexo's own client, Drive does not let Nexo
/// see the folder until the person picks it.
pub fn refused_in_folder(status: u16, body: &str) -> Error {
    match (status, reason(body).as_str()) {
        (404, _) | (403, "appNotAuthorizedToFile" | "appNotAuthorizedToChild") => {
            Error::SignIn(text!(
                "Google Drive does not let Nexo add files to this folder yet: sign in and pick the folder"
            ))
        }
        _ => refused(status, body),
    }
}

/// A file that is no longer where the link says.
pub fn gone() -> Error {
    Error::Validation(text!(
        "The shared collection is no longer in Google Drive: it was deleted or moved to the trash"
    ))
}

/// A value of a Drive search, between single quotes.
pub fn quoted(value: &str) -> String {
    format!("'{}'", value.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// The body of an upload of a new file: its name and folder, then its bytes.
pub fn multipart(boundary: &str, metadata: &Value, bytes: &[u8]) -> Vec<u8> {
    let mut body = format!(
        "--{boundary}\r\ncontent-type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n--{boundary}\r\ncontent-type: application/json\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

/// The words of a Drive answer that is not what Nexo expected.
pub fn unreadable() -> Error {
    Error::Infrastructure(text!("Google Drive gave an unreadable answer"))
}

#[cfg(test)]
mod tests;
