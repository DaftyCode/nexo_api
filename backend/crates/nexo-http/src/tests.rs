use super::*;
#[test]
fn links_work_once_and_create_sessions() {
    let sessions = Sessions::default();
    let code = sessions.issue_link();
    let session = sessions.redeem(&code).expect("first use");
    assert!(sessions.redeem(&code).is_none(), "links are single use");
    assert!(sessions.valid(&session));
    assert!(!sessions.valid("forged"));
    sessions.close(&session);
    assert!(!sessions.valid(&session));
}
#[test]
fn parses_cookies_and_compares_tokens() {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::COOKIE,
        HeaderValue::from_static("a=1; nexo_session=abc"),
    );
    assert_eq!(cookie(&headers, SESSION_COOKIE), Some("abc"));
    assert!(constant_time_eq(b"abc", b"abc"));
    assert!(!constant_time_eq(b"abc", b"abd"));
}

#[test]
fn an_error_answers_its_code_its_english_text_and_its_template() {
    let name = "orders";
    let body = error_body("validation", &text!("No table named {name}", name));
    assert_eq!(
        body,
        json!({
            "error": "No table named orders",
            "code": "validation",
            "template": "No table named {name}",
            "params": {"name": "orders"}
        })
    );
    let fixed = error_body("not_found", &Error::NotFound.text());
    assert_eq!(fixed["template"], "Resource not found");
    assert!(fixed.get("params").is_none());
    let server = error_body("database.syntax", &Text::verbatim("syntax error at \"x\""));
    assert_eq!(
        server,
        json!({"error": "syntax error at \"x\"", "code": "database.syntax"})
    );
}

#[tokio::test]
async fn an_internal_failure_hides_its_words() {
    let response = ApiError::from(Error::Infrastructure(text!("disk on fire"))).into_response();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let bytes = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["code"], "internal");
    assert_eq!(body["template"], "An internal operation failed");
}

#[tokio::test]
async fn a_place_that_needs_a_sign_in_says_so_with_its_code() {
    let error = Error::SignIn(text!(
        "Sign in to Google Drive to reach the shared collection"
    ));
    let response = ApiError::from(error).into_response();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let bytes = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["code"], "signin");
    assert_eq!(
        body["template"],
        "Sign in to Google Drive to reach the shared collection"
    );
}
