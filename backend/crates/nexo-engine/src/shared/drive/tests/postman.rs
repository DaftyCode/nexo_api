//! A collection of Postman in Drive: listed with the shared collections of its folder, read
//! as importing reads it, with its name and folder; and a folder Drive does not let Nexo add
//! files to, which the person picks.
use super::*;

const POSTMAN: &str = "postmanCCCCCCCC";
const NOTES: &str = "notesDDDDDDDDDD";

fn exported() -> Vec<u8> {
    let collection = json!({"info": {"name": "Europha", "_postman_id": "p-1",
        "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
        "item": [{"name": "List", "request": {"method": "GET", "url": "https://api.test/list"}}]});
    serde_json::to_vec(&collection).unwrap()
}

#[tokio::test]
async fn a_collection_of_postman_is_listed_and_read_with_its_name_and_folder() {
    let (engine, _data, drive) = signed_in(3_600_000).await;
    {
        let mut drive = drive.lock().unwrap();
        drive.put(FILE, "Team.nexo-collection", FOLDER, &plain("/a"));
        drive.put(
            POSTMAN,
            "Europha.postman_collection.json",
            FOLDER,
            &exported(),
        );
        drive.put(NOTES, "notes.json", FOLDER, b"{\"notes\": []}");
    }
    let folder =
        json!({"location": {"kind": "drive", "folder": FOLDER}, "resolvedClient": client()});
    let listed = engine.drive_list(&folder).await.unwrap();
    let names: Vec<&str> = listed["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["Team.nexo-collection", "Europha.postman_collection.json"]
    );
    let read = engine.drive_read(&at(POSTMAN)).await.unwrap();
    assert_eq!(
        (read["converted"].clone(), read["encrypted"].clone()),
        (json!(true), json!(false))
    );
    assert_eq!(read["content"]["collection"]["info"]["name"], "Europha");
    assert_eq!(read["content"]["environments"], json!([]));
    assert_eq!(read["name"], "Europha.postman_collection.json");
    assert_eq!(read["parent"], FOLDER);
    // A shared collection comes as before, without asking where it is.
    let shared = engine.drive_read(&at(FILE)).await.unwrap();
    assert!(shared["converted"].is_null() && shared["parent"].is_null());
    // A file that is not a collection says so.
    let refused = engine.drive_read(&at(NOTES)).await.unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("not a collection that Nexo can bring in"),
        "{refused}"
    );
}

#[tokio::test]
async fn a_folder_drive_does_not_let_nexo_add_files_to_is_picked_first() {
    let (engine, _data, drive) = signed_in(3_600_000).await;
    drive.lock().unwrap().closed.push(FOLDER.into());
    let content =
        json!({"collection": {"info": {"name": "Europha"}, "item": []}, "environments": []});
    let payload = json!({"location": {"kind": "drive", "folder": FOLDER, "name": "Europha.nexo-collection"},
                         "resolvedClient": client(), "content": content});
    let refused = engine.drive_write(&payload).await.unwrap_err();
    assert!(matches!(refused, Error::SignIn(_)), "{refused:?}");
    assert!(refused.to_string().contains("pick the folder"), "{refused}");
}
