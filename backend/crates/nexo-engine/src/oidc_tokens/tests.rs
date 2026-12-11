//! MONGODB-OIDC tokens against an identity provider played on loopback: the kept token,
//! its renewal when it expires or the server refuses it, and the sign-in asked for when
//! nothing can be given.
use super::*;
use std::sync::Mutex;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

/// The request a provider reads: its head and the body it announces.
async fn read_request(socket: &mut TcpStream) -> String {
    let mut request = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        let read = socket.read(&mut buffer).await.unwrap_or(0);
        request.extend_from_slice(&buffer[..read]);
        let text = String::from_utf8_lossy(&request).to_string();
        if let Some(end) = text.find("\r\n\r\n") {
            let length = text
                .lines()
                .find_map(|line| {
                    let line = line.to_ascii_lowercase();
                    line.strip_prefix("content-length:")
                        .map(|n| n.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            if request.len() >= end + 4 + length {
                return text;
            }
        }
        if read == 0 {
            return text;
        }
    }
}

/// A provider that publishes its configuration and renews tokens with `renewal` (an HTTP
/// status); its issuer and the requests it read.
async fn identity_provider(renewal: u16) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let issuer = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (base, requests) = (issuer.clone(), seen.clone());
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let request = read_request(&mut socket).await;
            requests.lock().unwrap().push(request.clone());
            let (status, body) = if request.starts_with("GET /.well-known/openid-configuration") {
                let configuration = json!({
                    "issuer": base,
                    "authorization_endpoint": format!("{base}/authorize"),
                    "token_endpoint": format!("{base}/token"),
                });
                (200, configuration.to_string())
            } else if renewal == 200 {
                let token = json!({"access_token": "access-2", "id_token": "id-2",
                                   "token_type": "Bearer", "expires_in": 3600});
                (200, token.to_string())
            } else {
                (renewal, json!({"error": "invalid_grant"}).to_string())
            };
            let answer = format!(
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(answer.as_bytes()).await;
        }
    });
    (issuer, seen)
}

/// The data folder of a test engine, removed with it.
struct Data(std::path::PathBuf);
impl Drop for Data {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn engine() -> (Engine, Data) {
    let data = std::env::temp_dir().join(format!("nexo-oidc-{}", uuid::Uuid::new_v4().simple()));
    let engine = Engine::unshared(&data, Some("07".repeat(32)), egress::Policy::AllowAll).unwrap();
    (engine, Data(data))
}

fn request(issuer: &str) -> IdentityTokenRequest {
    IdentityTokenRequest {
        issuer: issuer.into(),
        client_id: Some("app".into()),
        scopes: vec!["read".into()],
        ..IdentityTokenRequest::default()
    }
}

/// Keeps a token of the provider, expiring in `expires_in` ms, with a refresh token or not.
async fn keep(engine: &Engine, issuer: &str, expires_in: i64, refresh: bool) -> String {
    let expires_at = (now_ms() as i64 + expires_in) as u64;
    let mut token = json!({"accessToken": "access-1", "idToken": "id-1",
                           "expiresAt": expires_at, "obtainedAt": now_ms()});
    if refresh {
        token["refreshToken"] = json!("r1");
    }
    let name = token_name(issuer, Some("app"));
    let kept = oauth2_tokens::store(&engine.vault, &name, &token)
        .await
        .unwrap();
    kept["id"].as_str().unwrap().to_string()
}

fn given(answer: IdentityToken) -> (String, String) {
    match answer {
        IdentityToken::Token { id, value } => (id, value),
        other => panic!("a token, not {other:?}"),
    }
}

#[test]
fn names_scopes_and_reads_a_provider_configuration() {
    assert_eq!(
        token_name("https://idp.test", Some(" app ")),
        "MONGODB-OIDC https://idp.test app"
    );
    assert_eq!(
        token_name("https://idp.test", Some("")),
        "MONGODB-OIDC https://idp.test"
    );
    assert_eq!(
        scopes(&["read".into(), "openid".into(), " ".into(), "read".into()]),
        ["openid", "offline_access", "read"]
    );
    assert_eq!(
        discovery_url("https://idp.test/tenant/").unwrap().as_str(),
        "https://idp.test/tenant/.well-known/openid-configuration"
    );
    assert!(discovery_url("ldap://idp.test").is_err());
    let document = json!({"issuer": "https://idp.test/", "authorization_endpoint": "https://idp.test/a",
                          "token_endpoint": "https://idp.test/t"});
    assert_eq!(
        provider("https://idp.test", &document.to_string()).unwrap(),
        Provider {
            authorization_endpoint: "https://idp.test/a".into(),
            token_endpoint: "https://idp.test/t".into(),
        }
    );
    let other = json!({"issuer": "https://evil.test", "authorization_endpoint": "https://idp.test/a",
                       "token_endpoint": "https://idp.test/t"});
    let refused = provider("https://idp.test", &other.to_string()).unwrap_err();
    assert!(
        refused.to_string().contains("names another provider"),
        "{refused}"
    );
    let bad = json!({"issuer": "https://idp.test", "authorization_endpoint": "javascript:x",
                     "token_endpoint": "https://idp.test/t"});
    assert!(provider("https://idp.test", &bad.to_string()).is_err());
    assert!(provider("https://idp.test", "not json").is_err());
}

#[tokio::test]
async fn gives_the_kept_token_and_renews_it_when_the_server_refuses_it() {
    let (issuer, seen) = identity_provider(200).await;
    let (engine, _data) = engine();
    let id = keep(&engine, &issuer, 3_600_000, true).await;
    let answer = engine.identity_token(request(&issuer)).await.unwrap();
    assert_eq!(given(answer), (id.clone(), "access-1".into()));
    let mut identity = request(&issuer);
    identity.id_token = true;
    assert_eq!(
        given(engine.identity_token(identity).await.unwrap()).1,
        "id-1"
    );
    // Nothing was asked of the provider for a token still valid.
    assert!(seen.lock().unwrap().is_empty());

    let mut refused = request(&issuer);
    refused.refused = Some(id.clone());
    let renewed = given(engine.identity_token(refused).await.unwrap());
    assert_eq!(renewed, (id.clone(), "access-2".into()));
    let requests = seen.lock().unwrap().clone();
    let renewal = requests
        .iter()
        .find(|r| r.starts_with("POST /token"))
        .unwrap();
    assert!(renewal.contains("grant_type=refresh_token"), "{renewal}");
    assert!(renewal.contains("refresh_token=r1") && renewal.contains("client_id=app"));
    // Kept under the same token, with its refresh token.
    let details = oauth2_tokens::details(&engine.vault, &id).await.unwrap();
    assert_eq!(details["refreshToken"], "r1");
}

#[tokio::test]
async fn renews_a_token_about_to_expire() {
    let (issuer, _) = identity_provider(200).await;
    let (engine, _data) = engine();
    let id = keep(&engine, &issuer, 10_000, true).await;
    let renewed = given(engine.identity_token(request(&issuer)).await.unwrap());
    assert_eq!(renewed, (id, "access-2".into()));
}

#[tokio::test]
async fn asks_to_sign_in_when_no_token_can_be_given() {
    let (issuer, _) = identity_provider(400).await;
    let (engine, _data) = engine();
    let sign_in = |answer: IdentityToken| match answer {
        IdentityToken::SignIn(sign_in) => sign_in,
        other => panic!("a sign-in, not {other:?}"),
    };
    let first = sign_in(engine.identity_token(request(&issuer)).await.unwrap());
    assert_eq!(
        first,
        IdentitySignIn {
            issuer: issuer.clone(),
            client_id: Some("app".into()),
            scopes: vec!["openid".into(), "offline_access".into(), "read".into()],
            token_name: token_name(&issuer, Some("app")),
            authorization_endpoint: format!("{issuer}/authorize"),
            token_endpoint: format!("{issuer}/token"),
        }
    );
    // Expired without a refresh token, and refused when the provider does not renew it.
    keep(&engine, &issuer, -1_000, false).await;
    sign_in(engine.identity_token(request(&issuer)).await.unwrap());
    let id = keep(&engine, &issuer, 3_600_000, true).await;
    let mut refused = request(&issuer);
    refused.refused = Some(id);
    sign_in(engine.identity_token(refused).await.unwrap());
}

#[tokio::test]
async fn says_so_when_the_provider_cannot_be_read() {
    let (engine, _data) = engine();
    let unreachable = engine
        .identity_token(request("http://127.0.0.1:9"))
        .await
        .unwrap_err();
    assert!(!unreachable.to_string().is_empty());
}
