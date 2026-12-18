//! A folder of Google Drive: every collection in it comes in, and those added later too; with
//! Nexo's own client, what was picked in it.
use super::*;

#[tokio::test]
async fn a_folder_brings_every_collection_in_it_and_those_added_later() {
    let (application, fake) = shop();
    fake.stored.lock().unwrap().insert(
        crate::shared::drive::CLIENT_SECRET.into(),
        "own-secret".into(),
    );
    fake.drive_file(
        FOLDER,
        "fileAAAAAAAA",
        "Pay.nexo-collection",
        content("Pay", "p1", "/p"),
    );
    fake.drive_file(
        FOLDER,
        "fileBBBBBBBB",
        "Users.nexo-collection",
        content("Users", "u1", "/u"),
    );
    // No other secret of the vault goes to Google.
    let other = json!({"id": "own.apps.googleusercontent.com", "secretName": "ai:anthropic"});
    let other = json!({"workspace": "local", "drive": folder_link(), "client": other});
    let refused = run(&application, Operation::SharedLink, other).await;
    assert!(matches!(refused, Err(Error::Validation(_))));
    let client = json!({"id": "own.apps.googleusercontent.com", "secretName": crate::shared::drive::CLIENT_SECRET});
    let link = json!({"workspace": "local", "drive": folder_link(), "client": client});
    let linked = run(&application, Operation::SharedLink, link.clone())
        .await
        .unwrap();
    assert_eq!(linked["collections"].as_array().unwrap().len(), 2);
    let listed = executed(&fake, "shared.list");
    assert_eq!(
        listed[0]["resolvedClient"],
        json!({"id": "own.apps.googleusercontent.com", "secret": "own-secret"})
    );
    assert_eq!(
        named(&fake, "Users").value["item"][0]["request"]["url"],
        "/u"
    );
    // A teammate adds a collection to the folder: it comes when the workspace opens.
    fake.drive_file(
        FOLDER,
        "fileCCCCCCCC",
        "Orders.nexo-collection",
        content("Orders", "o1", "/o"),
    );
    let polled = run(
        &application,
        Operation::SharedPoll,
        json!({"workspace": "local", "opening": true}),
    )
    .await
    .unwrap();
    let orders = named(&fake, "Orders");
    assert!(
        polled["changed"]
            .as_array()
            .unwrap()
            .contains(&json!(orders.id.as_str()))
    );
    // One that stops being shared does not come again.
    let pay = named(&fake, "Pay");
    run(
        &application,
        Operation::SharedUnlink,
        json!({"workspace": "local", "collection": pay.id.as_str()}),
    )
    .await
    .unwrap();
    run(
        &application,
        Operation::SharedPoll,
        json!({"workspace": "local", "opening": true}),
    )
    .await
    .unwrap();
    let pays = fake
        .documents
        .lock()
        .unwrap()
        .iter()
        .filter(|d| d.name == "Pay")
        .count();
    assert_eq!(pays, 1);
    let status = run(
        &application,
        Operation::SharedStatus,
        json!({"workspace": "local"}),
    )
    .await
    .unwrap();
    assert_eq!(status["links"].as_array().unwrap().len(), 2);
    // Brought in again, the folder says its collections are here already.
    let again = run(&application, Operation::SharedLink, link).await;
    assert!(
        again
            .unwrap_err()
            .to_string()
            .contains("already in this workspace")
    );
}

#[tokio::test]
async fn a_folder_with_no_shared_collection_is_not_followed() {
    let (application, fake) = shop();
    fake.stored.lock().unwrap().insert(
        crate::shared::drive::CLIENT_SECRET.into(),
        "own-secret".into(),
    );
    let client = json!({"id": "own.apps.googleusercontent.com", "secretName": crate::shared::drive::CLIENT_SECRET});
    let link = json!({"workspace": "local", "drive": folder_link(), "client": client, "key": format!("nexo-team-key-{}", "cd".repeat(32))});
    let empty = run(&application, Operation::SharedLink, link).await;
    assert!(
        empty
            .unwrap_err()
            .to_string()
            .contains("There are no shared collections")
    );
    // Neither the folder nor its team key stays.
    assert!(
        fake.documents
            .lock()
            .unwrap()
            .iter()
            .all(|d| d.kind != DocumentKind::SharedLink)
    );
    assert!(
        fake.stored
            .lock()
            .unwrap()
            .keys()
            .all(|name| !name.starts_with("team:"))
    );
}

#[tokio::test]
async fn with_nexos_client_a_folder_brings_what_was_picked_in_it() {
    let (application, fake) = shop();
    fake.drive_file(
        FOLDER,
        "fileAAAAAAAA",
        "Pay.nexo-collection",
        content("Pay", "p1", "/p"),
    );
    fake.drive_file(
        FOLDER,
        "fileBBBBBBBB",
        "Users.nexo-collection",
        content("Users", "u1", "/u"),
    );
    fake.shared
        .lock()
        .unwrap()
        .hidden
        .push("fileBBBBBBBB".into());
    let link = json!({"workspace": "local", "drive": folder_link()});
    let refused = run(&application, Operation::SharedLink, link.clone()).await;
    assert!(matches!(refused, Err(Error::SignIn(_))));
    let started = run(&application, Operation::SharedSignIn, link.clone())
        .await
        .unwrap();
    assert_eq!(
        (started["pick"].clone(), started["folder"].clone()),
        (json!([FOLDER]), json!(true))
    );
    let mut picked = link;
    picked["picked"] = json!(["fileAAAAAAAA", FOLDER]);
    let linked = run(&application, Operation::SharedLink, picked)
        .await
        .unwrap();
    assert_eq!(linked["collections"].as_array().unwrap().len(), 1);
    assert_eq!(named(&fake, "Pay").value["item"][0]["request"]["url"], "/p");
}
