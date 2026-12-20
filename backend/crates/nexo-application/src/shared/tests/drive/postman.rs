//! Collections of Postman where the team keeps its shared collections: each one comes in and
//! is shared as a `.nexo-collection` next to it (credentials masked, sealed with the team
//! key), once; with Nexo's own client, after the folder is picked to let Nexo add it.
use super::*;

const POSTMAN: &str = "postAAAAAAAA";

/// The export of a collection of Postman, with a token of its own.
fn postman(name: &str) -> Value {
    json!({"postman": {"info": {"name": name, "_postman_id": "p-1",
        "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
        "item": [{"name": "List", "request": {"method": "GET", "url": "/list",
            "auth": {"type": "bearer", "bearer": [{"key": "token", "value": "postman-token"}]}}}]}})
}

/// The files of the folder: their ids and names.
fn in_folder(fake: &Fake) -> Vec<(String, String)> {
    fake.shared.lock().unwrap().folders[FOLDER].clone()
}

fn own_client(fake: &Fake) -> Value {
    fake.stored.lock().unwrap().insert(
        crate::shared::drive::CLIENT_SECRET.into(),
        "own-secret".into(),
    );
    json!({"id": "own.apps.googleusercontent.com", "secretName": crate::shared::drive::CLIENT_SECRET})
}

#[tokio::test]
async fn a_collection_of_postman_in_a_folder_is_shared_next_to_it_once() {
    let (application, fake) = shop();
    let client = own_client(&fake);
    fake.drive_file(
        FOLDER,
        "fileAAAAAAAA",
        "Pay.nexo-collection",
        content("Pay", "p1", "/p"),
    );
    let name = "AQLARA - IMPORTS.postman_collection.json";
    fake.drive_file(FOLDER, POSTMAN, name, postman("AQLARA - IMPORTS"));
    let link = json!({"workspace": "local", "drive": folder_link(), "client": client});
    let linked = run(&application, Operation::SharedLink, link)
        .await
        .unwrap();
    assert_eq!(linked["collections"].as_array().unwrap().len(), 2);
    assert_eq!(linked["converted"], 1);
    // A new team key seals it, shown once to give it to the team.
    let key = linked["key"].as_str().unwrap().to_owned();
    assert!(key.starts_with("nexo-team-key-"));
    // The collection keeps its token here; its shared file has it masked, and ids.
    let imported = named(&fake, "AQLARA - IMPORTS");
    assert_eq!(
        imported.value["item"][0]["request"]["auth"]["bearer"][0]["value"],
        "postman-token"
    );
    let files = in_folder(&fake);
    let (id, _) = files
        .iter()
        .find(|(_, each)| each == "AQLARA - IMPORTS.nexo-collection")
        .unwrap();
    let (shared, sealed, _) = fake.shared_file(&format!("drive:{id}")).unwrap();
    assert_eq!(sealed.as_deref(), Some(key.as_str()));
    assert!(!shared.to_string().contains("postman-token"), "{shared}");
    assert!(shared["collection"]["item"][0]["id"].is_string());
    // The file of Postman stays as it was.
    let (original, _, _) = fake.shared_file(&format!("drive:{POSTMAN}")).unwrap();
    assert_eq!(original, postman("AQLARA - IMPORTS"));
    // Its link names the new file; the folder keeps the key for those added later.
    let links: Vec<Document> = fake
        .documents
        .lock()
        .unwrap()
        .iter()
        .filter(|d| d.kind == DocumentKind::SharedLink)
        .cloned()
        .collect();
    let converted = links
        .iter()
        .find(|d| d.value["collection"] == imported.id.as_str())
        .unwrap();
    assert_eq!(converted.value["location"]["file"], id.as_str());
    let folder = links
        .iter()
        .find(|d| d.value["folder"].is_object())
        .unwrap();
    assert!(folder.value["keyName"].is_string());
    // Opening the workspace does not convert it again: its shared collection is there.
    run(
        &application,
        Operation::SharedPoll,
        json!({"workspace": "local", "opening": true}),
    )
    .await
    .unwrap();
    assert_eq!(in_folder(&fake).len(), 3);
    let collections = fake
        .documents
        .lock()
        .unwrap()
        .iter()
        .filter(|d| d.kind == DocumentKind::Collection)
        .count();
    assert_eq!(collections, 3);
}

#[tokio::test]
async fn with_nexos_client_the_folder_is_picked_to_add_the_shared_collection_to_it() {
    let (application, fake) = shop();
    fake.drive_file(
        FOLDER,
        POSTMAN,
        "Europha.postman_collection.json",
        postman("Europha"),
    );
    fake.shared.lock().unwrap().closed.push(FOLDER.into());
    let key = format!("nexo-team-key-{}", "cd".repeat(32));
    let mut link = json!({"workspace": "local", "drive": folder_link(), "key": key});
    link["picked"] = json!([POSTMAN]);
    let refused = run(&application, Operation::SharedLink, link.clone()).await;
    assert!(matches!(refused, Err(Error::SignIn(_))), "{refused:?}");
    // Nothing stays behind to try again.
    assert!(
        fake.documents
            .lock()
            .unwrap()
            .iter()
            .all(|d| d.name != "Europha")
    );
    assert!(
        fake.stored
            .lock()
            .unwrap()
            .keys()
            .all(|name| !name.starts_with("team: Europha"))
    );
    link["picked"] = json!([POSTMAN, FOLDER]);
    let linked = run(&application, Operation::SharedLink, link)
        .await
        .unwrap();
    assert_eq!(linked["converted"], 1);
    // Sealed with the team key given: no new one to show.
    assert!(linked["key"].is_null());
    let files = in_folder(&fake);
    let (id, _) = files
        .iter()
        .find(|(_, each)| each == "Europha.nexo-collection")
        .unwrap();
    let (_, sealed, _) = fake.shared_file(&format!("drive:{id}")).unwrap();
    assert_eq!(sealed.as_deref(), Some(key.as_str()));
}

#[tokio::test]
async fn the_link_of_one_collection_of_postman_shares_it_in_its_folder_and_not_twice() {
    let (application, fake) = shop();
    let client = own_client(&fake);
    fake.drive_file(
        FOLDER,
        FILE,
        "Aqlara - SAC.postman_collection.json",
        postman("Aqlara - SAC"),
    );
    let link = json!({"workspace": "local", "drive": file_link(), "client": client});
    let linked = run(&application, Operation::SharedLink, link.clone())
        .await
        .unwrap();
    assert_eq!(linked["converted"], 1);
    assert!(
        in_folder(&fake)
            .iter()
            .any(|(_, name)| name == "Aqlara - SAC.nexo-collection")
    );
    let again = run(&application, Operation::SharedLink, link).await;
    let Err(Error::Validation(message)) = again else {
        panic!("{again:?}");
    };
    assert!(
        message.to_string().contains("Aqlara - SAC.nexo-collection"),
        "{message}"
    );
}

#[tokio::test]
async fn the_link_of_one_collection_of_postman_asks_for_its_folder_to_add_the_file() {
    let (application, fake) = shop();
    fake.drive_file(FOLDER, FILE, "SAC.postman_collection.json", postman("SAC"));
    fake.shared.lock().unwrap().closed.push(FOLDER.into());
    let mut link = json!({"workspace": "local", "drive": file_link()});
    link["picked"] = json!([FILE]);
    let refused = run(&application, Operation::SharedLink, link).await;
    let Err(Error::Validation(message)) = refused else {
        panic!("{refused:?}");
    };
    assert!(
        message.to_string().contains("link of its folder"),
        "{message}"
    );
}
