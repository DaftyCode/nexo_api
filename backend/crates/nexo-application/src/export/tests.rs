//! An export that carries the chosen values and secrets, and an import that brings the vault
//! secrets of a file into the vault.
use crate::testing::*;

fn document(id: &str, workspace: &str, kind: DocumentKind, value: Value) -> Document {
    Document {
        id: DocumentId::parse(id).unwrap(),
        workspace_id: WorkspaceId::parse(workspace).unwrap(),
        kind,
        name: id.into(),
        revision: 1,
        updated_at: 0,
        value,
    }
}

/// A collection with a value, a secret and two vault secrets, one of them not in the vault.
fn api() -> (Application, Arc<Fake>) {
    let (application, fake) = application();
    fake.workspaces.lock().unwrap().push(workspace("other"));
    fake.listed.lock().unwrap().push("signing key".into());
    let collection = json!({"info": {"name": "API"},
        "variable": [{"key": "base", "value": "https://api.test"},
                     {"key": "client_secret", "value": "s3cret"},
                     {"key": "signer", "value": "{{vault:signing key}}"},
                     {"key": "gone", "value": "{{vault:not stored}}"}]});
    fake.documents.lock().unwrap().extend([
        document("c1", "local", DocumentKind::Collection, collection),
        document(
            "c2",
            "other",
            DocumentKind::Collection,
            json!({"info": {"name": "B"}}),
        ),
    ]);
    (application, fake)
}

async fn run(application: &Application, operation: Operation, payload: Value) -> Result<Value> {
    application.execute(operation, payload).await
}

#[tokio::test]
async fn the_plan_lists_what_may_go_without_a_value() {
    let (application, _) = api();
    let plan = run(
        &application,
        Operation::ExportPlan,
        json!({"workspace": "local", "documents": ["c1"]}),
    )
    .await
    .unwrap();
    let ids: Vec<&str> = plan["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "c1#/variable/0/value",
            "c1#/variable/1/value",
            "vault:signing key"
        ]
    );
    let text = plan.to_string();
    assert!(!text.contains("s3cret") && !text.contains("api.test") && !text.contains("secret-of"));

    for documents in [json!(["c2"]), json!([])] {
        let payload = json!({"workspace": "local", "documents": documents});
        assert!(
            run(&application, Operation::ExportPlan, payload)
                .await
                .is_err()
        );
    }
}

#[tokio::test]
async fn a_build_empties_what_was_not_chosen_and_seals_the_chosen_secrets() {
    let (application, fake) = api();
    let chosen = json!([
        "c1#/variable/0/value",
        "c1#/variable/1/value",
        "vault:signing key"
    ]);
    let without = run(
        &application,
        Operation::ExportBuild,
        json!({"workspace": "local", "documents": ["c1"], "include": chosen}),
    )
    .await
    .unwrap_err();
    assert!(without.to_string().contains("Write a password"));

    let built = run(
        &application,
        Operation::ExportBuild,
        json!({"workspace": "local", "documents": ["c1"], "include": chosen, "password": "pw"}),
    )
    .await
    .unwrap();
    let value = &built["documents"][0]["value"];
    assert_eq!(value["variable"][0]["value"], "https://api.test");
    assert_eq!(value["variable"][1]["value"], "");
    assert_eq!(value["variable"][2]["value"], "{{vault:signing key}}");
    let sealed = &value["nexoSecrets"];
    assert_eq!(sealed["password"], "pw");
    assert_eq!(sealed["sealed"]["values"][0]["value"], "s3cret");
    assert_eq!(
        sealed["sealed"]["vault"][0]["value"],
        "secret-of-signing key"
    );
    let stored = fake.documents.lock().unwrap()[0].value.clone();
    assert_eq!(stored["variable"][1]["value"], "s3cret");

    let plain = run(
        &application,
        Operation::ExportBuild,
        json!({"workspace": "local", "documents": ["c1"], "include": ["c1#/variable/0/value"]}),
    )
    .await
    .unwrap();
    let value = &plain["documents"][0]["value"];
    assert!(value.get("nexoSecrets").is_none());
    assert_eq!(value["variable"][1]["value"], "");
    assert!(
        run(
            &application,
            Operation::ExportSeal,
            json!({"password": "pw", "contents": []})
        )
        .await
        .is_err()
    );
}

#[tokio::test]
async fn an_import_brings_new_vault_secrets_and_keeps_the_ones_there() {
    let (application, fake) = api();
    fake.missing.lock().unwrap().push("new key".into());
    fake.stored.lock().unwrap().extend([
        ("same key".to_string(), "same".to_string()),
        ("kept key".to_string(), "mine".to_string()),
    ]);
    let vault = json!([
        {"name": "new key", "value": "n", "allowedHosts": ["api.test"]},
        {"name": "same key", "value": "same", "allowedHosts": []},
        {"name": "kept key", "value": "theirs", "allowedHosts": []},
        {"name": "nexo-oauth2:t1", "value": "token", "allowedHosts": []},
    ]);
    let file = json!({"answer": {"kind": "collection", "value": {}, "vault": vault}});
    let answer = run(
        &application,
        Operation::Import,
        json!({"content": file.to_string()}),
    )
    .await
    .unwrap();
    assert_eq!(answer["secretsAdded"], 1);
    assert_eq!(answer["secretsKept"], json!(["kept key"]));
    assert!(answer.get("vault").is_none());
    let stored = fake.stored.lock().unwrap().clone();
    assert_eq!(stored["new key"], "n");
    assert_eq!(stored["kept key"], "mine");
    assert!(!stored.contains_key("nexo-oauth2:t1"));

    let file = json!({"answer": {"kind": "collection", "value": {}}});
    let plain = run(
        &application,
        Operation::Import,
        json!({"content": file.to_string()}),
    )
    .await
    .unwrap();
    assert!(plain.get("secretsAdded").is_none());
}
