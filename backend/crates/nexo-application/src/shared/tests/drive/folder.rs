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
    // The picker opens on the folder to pick its collections; the folder itself only to
    // share in it, since picking it gives none of its files.
    let started = run(&application, Operation::SharedSignIn, link.clone())
        .await
        .unwrap();
    assert_eq!(
        (started["pick"].clone(), started["folder"].clone()),
        (json!([FOLDER]), json!(false))
    );
    let mut sharing = link.clone();
    sharing["sharing"] = json!(true);
    let started = run(&application, Operation::SharedSignIn, sharing)
        .await
        .unwrap();
    assert_eq!(started["folder"], true);
    let mut picked = link;
    picked["picked"] = json!(["fileAAAAAAAA", FOLDER]);
    let linked = run(&application, Operation::SharedLink, picked)
        .await
        .unwrap();
    assert_eq!(linked["collections"].as_array().unwrap().len(), 1);
    assert_eq!(named(&fake, "Pay").value["item"][0]["request"]["url"], "/p");
    let listed = executed(&fake, "shared.list");
    assert_eq!(listed[0]["picked"], json!(["fileAAAAAAAA", FOLDER]));
}

#[tokio::test]
async fn what_was_picked_and_did_not_come_in_says_its_name_and_why_and_nothing_is_followed() {
    let (application, fake) = shop();
    fake.drive_file(
        FOLDER,
        "fileAAAAAAAA",
        "Pay.nexo-collection",
        content("Pay", "p1", "/p"),
    );
    {
        let mut shared = fake.shared.lock().unwrap();
        shared.hidden.push("fileAAAAAAAA".into());
        // Sealed with a team key the person did not paste.
        shared.files.get_mut("drive:fileAAAAAAAA").unwrap().1 = Some("their-key".into());
    }
    let mut picked = json!({"workspace": "local", "drive": folder_link()});
    picked["picked"] = json!(["fileAAAAAAAA", "goneCCCCCCCC"]);
    let linked = run(&application, Operation::SharedLink, picked)
        .await
        .unwrap();
    assert_eq!(linked["collections"], json!([]));
    let skipped = linked["skipped"].as_array().unwrap();
    assert_eq!(skipped[0]["name"], "Pay.nexo-collection");
    assert!(
        skipped[0]["error"].as_str().unwrap().contains("team key"),
        "{skipped:?}"
    );
    assert!(skipped[0]["errorText"]["template"].is_string());
    // One Drive does not let Nexo see goes without a name, never with its id.
    assert_eq!(skipped[1]["name"], "");
    assert!(skipped[1]["error"].is_string());
    // Nothing came in: the folder is not followed.
    assert!(
        fake.documents
            .lock()
            .unwrap()
            .iter()
            .all(|d| d.kind != DocumentKind::SharedLink)
    );
}
