use super::*;

#[test]
fn a_link_of_drive_is_a_location_with_its_file_or_folder_and_own_client() {
    let mut payload = Map::new();
    payload.insert(
        "drive".into(),
        json!("https://drive.google.com/drive/folders/138LlbKjus1nS5Yw2pgRG3av5XHhwXq7l"),
    );
    payload.insert("client".into(), json!({"id": "mine", "secretName": "g"}));
    let folder = location(&payload).unwrap().unwrap();
    assert!(is_folder(&folder));
    assert_eq!(folder["client"]["id"], "mine");
    assert!(address(&folder).unwrap().contains("/drive/folders/"));
    let file = new_file(folder, "Shop: v2").unwrap();
    assert_eq!(file["name"], "Shop v2.nexo-collection");
    assert_eq!(
        new_file(json!({"kind": "drive", "folder": "f"}), " ").unwrap()["name"],
        "Collection.nexo-collection"
    );
    let mut written = file.clone();
    created(&mut written, &json!({"file": "f2", "version": "r1"}));
    assert_eq!(
        (written["file"].as_str(), written.get("name")),
        (Some("f2"), None)
    );
    assert!(new_file(json!({"kind": "drive", "file": "f"}), "x").is_err());
    assert_eq!(location(&Map::new()).unwrap(), None);
}

#[test]
fn with_nexos_client_a_file_not_picked_asks_to_pick_it() {
    let drive = json!({"kind": "drive", "file": "1ELSk6NQsZOe9nYCytcpLYhnL5MxAr2qD"});
    assert!(matches!(not_found(&drive, &Map::new()), Error::SignIn(_)));
    let mut payload = Map::new();
    payload.insert(
        "picked".into(),
        json!(["1ELSk6NQsZOe9nYCytcpLYhnL5MxAr2qD"]),
    );
    assert!(matches!(not_found(&drive, &payload), Error::Validation(_)));
    assert_eq!(picked(&payload).len(), 1);
    let folder = json!({"kind": "folder", "path": "x"});
    assert!(matches!(
        not_found(&folder, &Map::new()),
        Error::Validation(_)
    ));
}
