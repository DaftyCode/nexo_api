use super::*;

fn nexo() -> Client {
    Client {
        id: "nexo.apps.googleusercontent.com".into(),
        secret: "s".into(),
        own: false,
    }
}

#[test]
fn nexos_client_signs_in_with_the_picker_on_the_link_and_only_its_files() {
    let ids = vec!["folder-1".to_owned()];
    let settings = sign_in_settings(
        &nexo(),
        &Pick {
            ids: &ids,
            folder: true,
        },
    );
    assert_eq!(settings["scope"], SCOPE_FILES);
    assert_eq!(settings["redirect_uri"], "http://127.0.0.1:0/");
    assert_eq!(
        settings["tokenName"],
        "Google Drive nexo.apps.googleusercontent.com"
    );
    let rows: Vec<(String, String)> = settings["authRequestParams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["key"].as_str().unwrap().into(),
                row["value"].as_str().unwrap().into(),
            )
        })
        .collect();
    for wanted in [
        ("trigger_onepick", "true"),
        ("prompt", "consent"),
        ("access_type", "offline"),
        ("allow_folder_selection", "true"),
        ("file_ids", "folder-1"),
    ] {
        assert!(
            rows.contains(&(wanted.0.into(), wanted.1.into())),
            "{wanted:?}"
        );
    }
}

#[test]
fn an_own_client_asks_for_every_file_without_the_picker() {
    let own = Client {
        own: true,
        ..nexo()
    };
    let settings = sign_in_settings(
        &own,
        &Pick {
            ids: &[],
            folder: false,
        },
    );
    assert_eq!(settings["scope"], SCOPE_ALL);
    assert!(
        !settings["authRequestParams"]
            .to_string()
            .contains("trigger_onepick")
    );
    assert!(!format!("{own:?}").contains("\"s\""));
    let given = json!({"resolvedClient": {"id": " mine ", "secret": "x"}});
    assert_eq!(Client::of(&given).unwrap().id, "mine");
    assert!(Client::of(&given).unwrap().own);
}

#[test]
fn each_refusal_says_what_to_do() {
    let body = |reason: &str| json!({"error": {"errors": [{"reason": reason}]}}).to_string();
    assert!(matches!(refused(401, ""), Error::SignIn(_)));
    assert!(matches!(
        refused(403, &body("appNotAuthorizedToFile")),
        Error::SignIn(_)
    ));
    assert!(matches!(
        refused(403, &body("insufficientFilePermissions")),
        Error::Validation(_)
    ));
    for busy in [
        refused(429, ""),
        refused(503, ""),
        refused(403, &body("rateLimitExceeded")),
    ] {
        assert!(matches!(busy, Error::Unavailable(_)));
    }
    assert!(refused(400, "not json").to_string().contains("HTTP 400"));
}

#[test]
fn a_search_value_and_a_new_files_body_are_written_safely() {
    assert_eq!(quoted(r"Ana's \ API"), r"'Ana\'s \\ API'");
    let body = multipart("b", &json!({"name": "x"}), b"{}");
    let text = String::from_utf8(body).unwrap();
    assert!(text.starts_with("--b\r\n"));
    assert!(text.contains("{\"name\":\"x\"}\r\n--b\r\n"));
    assert!(text.ends_with("{}\r\n--b--\r\n"));
}
