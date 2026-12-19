//! The names and values an export tells apart: the credentials of authorizations and
//! headers, the variables that hold secrets, the personal vault secrets, and the values that
//! are only templates.

/// Authorization types whose rows may hold credentials.
pub const AUTH_TYPES: [&str; 13] = [
    "basic", "bearer", "apikey", "oauth2", "digest", "oauth1", "awsv4", "hawk", "ntlm", "jwt",
    "asap", "edgegrid", "wsse",
];
/// Rows of those types that are credentials.
pub const SECRET_AUTH_KEYS: [&str; 17] = [
    "token",
    "password",
    "value",
    "accessToken",
    "clientSecret",
    "refreshToken",
    "code_verifier",
    "consumerSecret",
    "tokenSecret",
    "privateKey",
    "accessTokenSecret",
    "secretKey",
    "secretAccessKey",
    "sessionToken",
    "authKey",
    "secret",
    "idToken",
];
/// Headers that carry credentials.
pub const SENSITIVE_HEADERS: [&str; 9] = [
    "authorization",
    "proxy-authorization",
    "cookie",
    "set-cookie",
    "x-api-key",
    "api-key",
    "x-auth-token",
    "private-token",
    "x-access-token",
];
/// Vault secrets that belong to this person and computer: tokens, sign-ins, team keys,
/// keys of AI providers, and the secrets of connections, proxies and SSH profiles.
const PERSONAL: [&str; 13] = [
    "nexo-oauth2",
    "nexo-masking",
    "team: ",
    "shared: ",
    "Google Drive client secret",
    "ai:",
    "db-password:",
    "db-key:",
    "db-proxy:",
    "mongo-password:",
    "mongo-key:",
    "proxy-",
    "ssh-",
];

/// Whether a value is a reference and nothing else: `{{name}}`.
pub fn is_reference(text: &str) -> bool {
    let text = text.trim();
    text.starts_with("{{") && text.ends_with("}}") && !text[2..text.len() - 2].contains(['{', '}'])
}
/// Variable names that hold credentials, as the interface marks them.
pub fn sensitive_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["password", "secret", "token", "authorization", "credential"]
        .iter()
        .chain(&[
            "apikey",
            "api_key",
            "api-key",
            "privatekey",
            "private_key",
            "private-key",
        ])
        .any(|word| name.contains(word))
}
/// Whether a vault secret is personal: it never leaves with an export.
pub fn is_personal_secret(name: &str) -> bool {
    PERSONAL.iter().any(|prefix| name.starts_with(prefix))
}
/// What a value holds once its `{{references}}` are taken out: nothing, or only the word of
/// a scheme (`Bearer {{token}}`), says it is a template that holds no secret.
pub(super) fn holds_value(text: &str) -> bool {
    let mut rest = String::new();
    let mut referenced = false;
    let mut remaining = text;
    while let Some(start) = remaining.find("{{") {
        match remaining[start..].find("}}") {
            Some(end) => {
                rest.push_str(&remaining[..start]);
                remaining = &remaining[start + end + 2..];
                referenced = true;
            }
            None => break,
        }
    }
    rest.push_str(remaining);
    let rest = rest.trim().to_ascii_lowercase();
    !rest.is_empty() && !(referenced && SCHEMES.contains(&rest.as_str()))
}
/// Fields with the source of scripts, whose `{{vault:…}}` are never resolved.
pub(super) const SCRIPT_FIELDS: [&str; 5] = ["event", "prerequest", "tests", "script", "exec"];
/// The words of the schemes of an `Authorization` header, before its credential.
const SCHEMES: [&str; 8] = [
    "bearer", "basic", "token", "digest", "jwt", "apikey", "key", "oauth",
];
