//! A shared collection in a OneDrive played on loopback (fake.rs): the link asked once for
//! what it names, a folder listed page by page, a file read with its version and nothing
//! downloaded when it did not change (its bytes asked without the token), written only over
//! the version and the `eTag` read just before, a new file in a folder, the token renewed with
//! the refresh token Microsoft gives back, and the sign-in that comes back to a free port.
use super::*;
use crate::{egress, now_ms, oauth2_tokens};
use fake::{DRIVE, Graph};
use std::sync::{Arc, Mutex};

mod fake;
mod sign_in;

struct Data(std::path::PathBuf);
impl Drop for Data {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const FILE: &str = "file-1";
const FOLDER: &str = "folder-1";
const FILE_LINK: &str = "https://1drv.ms/u/s!AmFile";
const FOLDER_LINK: &str = "https://contoso-my.sharepoint.com/:f:/g/personal/ana/EaFolder";

/// An engine signed in to a Graph played here, with a token that expires in `expires_in` ms.
async fn signed_in(expires_in: i64) -> (Engine, Data, Arc<Mutex<Graph>>) {
    let graph = Arc::new(Mutex::new(Graph::default()));
    let base = fake::start(graph.clone()).await;
    graph::TEST_API.with(|api| *api.borrow_mut() = Some(base));
    let data =
        std::env::temp_dir().join(format!("nexo-onedrive-{}", uuid::Uuid::new_v4().simple()));
    let engine = Engine::unshared(&data, Some("07".repeat(32)), egress::Policy::AllowAll).unwrap();
    let token = json!({"accessToken": "access-1", "refreshToken": "refresh-1", "obtainedAt": now_ms(),
                       "expiresAt": (now_ms() as i64 + expires_in) as u64});
    oauth2_tokens::store(&engine.vault, "OneDrive own-client", &token)
        .await
        .unwrap();
    {
        let mut graph = graph.lock().unwrap();
        graph.valid.push("access-1".into());
        graph.folder(FOLDER);
        graph.links.insert(graph::share_id(FILE_LINK), FILE.into());
        graph
            .links
            .insert(graph::share_id(FOLDER_LINK), FOLDER.into());
    }
    (engine, Data(data), graph)
}

fn client() -> Value {
    json!({"id": "own-client"})
}
fn plain(url: &str) -> Vec<u8> {
    let content = json!({"collection": {"info": {"name": "Team"}, "item": [{"id": "r1", "request": {"url": url}}]},
                         "environments": []});
    serde_json::to_vec(&shared::plain(&content)).unwrap()
}
fn at(file: &str) -> Value {
    json!({"location": {"kind": "onedrive", "drive": DRIVE, "file": file}, "resolvedClient": client()})
}
fn asked(graph: &Arc<Mutex<Graph>>, what: &str) -> Vec<String> {
    let graph = graph.lock().unwrap();
    graph
        .asked
        .iter()
        .filter(|asked| asked.starts_with(what))
        .cloned()
        .collect()
}

#[tokio::test]
async fn a_link_says_once_what_it_names_and_a_folder_lists_its_collections_page_by_page() {
    let (engine, _data, graph) = signed_in(3_600_000).await;
    {
        let mut graph = graph.lock().unwrap();
        graph.page = 1;
        graph.put(FILE, "Team.nexo-collection", FOLDER, &plain("/a"));
        graph.put("file-2", "Pay.nexo-collection", FOLDER, &plain("/p"));
        graph.put("file-3", "notes.txt", FOLDER, b"notes");
    }
    let file =
        json!({"location": {"kind": "onedrive", "link": FILE_LINK}, "resolvedClient": client()});
    let listed = engine.onedrive_list(&file).await.unwrap();
    assert_eq!(listed["item"]["id"], FILE);
    assert_eq!(listed["item"]["drive"], DRIVE);
    assert_eq!(listed["item"]["folder"], false);
    assert!(listed["files"].is_null());
    let folder =
        json!({"location": {"kind": "onedrive", "link": FOLDER_LINK}, "resolvedClient": client()});
    let listed = engine.onedrive_list(&folder).await.unwrap();
    assert_eq!(listed["item"]["folder"], true);
    let names: Vec<&str> = listed["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Team.nexo-collection", "Pay.nexo-collection"]);
    assert_eq!(asked(&graph, "CHILDREN").len(), 3);
    // A link Graph does not know, or one that is not of OneDrive, is refused.
    let mut unknown = file.clone();
    unknown["location"]["link"] = json!("https://1drv.ms/u/s!Unknown");
    assert!(engine.onedrive_list(&unknown).await.is_err());
    unknown["location"]["link"] = json!("https://example.com/u/x");
    assert!(engine.onedrive_list(&unknown).await.is_err());
}

#[tokio::test]
async fn a_file_is_read_with_its_version_and_nothing_comes_down_when_it_did_not_change() {
    let (engine, _data, graph) = signed_in(3_600_000).await;
    graph
        .lock()
        .unwrap()
        .put(FILE, "Team.nexo-collection", FOLDER, &plain("/a"));
    let read = engine.onedrive_read(&at(FILE)).await.unwrap();
    assert_eq!(
        read["content"]["collection"]["item"][0]["request"]["url"],
        "/a"
    );
    let version = read["version"].as_str().unwrap().to_owned();
    assert!(version.starts_with("c:"));
    // Its bytes come from the signed address, asked without the token.
    assert_eq!(asked(&graph, "DOWNLOAD"), [format!("DOWNLOAD {FILE} true")]);
    let mut again = at(FILE);
    again["known"] = json!(version);
    let unchanged = engine.onedrive_read(&again).await.unwrap();
    assert_eq!(
        unchanged,
        json!({"found": true, "unchanged": true, "version": version})
    );
    assert_eq!(asked(&graph, "DOWNLOAD").len(), 1);
    assert_eq!(
        engine.onedrive_read(&at("missing")).await.unwrap()["found"],
        false
    );
    graph.lock().unwrap().items.get_mut(FILE).unwrap().deleted = true;
    assert_eq!(
        engine.onedrive_read(&at(FILE)).await.unwrap()["found"],
        false
    );
    let mut bad = at(FILE);
    bad["location"]["file"] = json!("../x");
    assert!(engine.onedrive_read(&bad).await.is_err());
}

#[tokio::test]
async fn a_write_goes_only_over_the_version_and_the_etag_read_just_before() {
    let (engine, _data, graph) = signed_in(3_600_000).await;
    graph
        .lock()
        .unwrap()
        .put(FILE, "Team.nexo-collection", FOLDER, &plain("/a"));
    let first = engine.onedrive_read(&at(FILE)).await.unwrap()["version"].clone();
    let mut write = at(FILE);
    write["content"] = json!({"collection": {"info": {"name": "Team"}, "item": []}});
    write["expected"] = json!("c:other");
    assert!(matches!(
        engine.onedrive_write(&write).await,
        Err(Error::Conflict)
    ));
    write["expected"] = first;
    let written = engine.onedrive_write(&write).await.unwrap();
    assert_ne!(written["version"], write["expected"]);
    assert_eq!(
        asked(&graph, "PUT"),
        [format!("PUT {FILE} access-1 e:{FILE},1")]
    );
    // A teammate writes after the check and before this write: Graph refuses it (412).
    graph.lock().unwrap().between = Some(plain("/theirs"));
    write["expected"] = written["version"].clone();
    assert!(matches!(
        engine.onedrive_write(&write).await,
        Err(Error::Conflict)
    ));
    let mut gone = at("missing");
    gone["content"] = write["content"].clone();
    gone["expected"] = json!("c:1");
    let error = engine.onedrive_write(&gone).await.unwrap_err().to_string();
    assert!(error.contains("no longer in OneDrive"), "{error}");
}

#[tokio::test]
async fn sharing_in_a_folder_creates_its_file_once() {
    let (engine, _data, graph) = signed_in(3_600_000).await;
    let location = json!({"kind": "onedrive", "drive": DRIVE, "folder": FOLDER, "name": "Shop.nexo-collection"});
    let read = json!({"location": location, "resolvedClient": client()});
    assert_eq!(engine.onedrive_read(&read).await.unwrap()["found"], false);
    let mut write = read.clone();
    write["content"] = json!({"collection": {"info": {"name": "Shop"}, "item": []}});
    let created = engine.onedrive_write(&write).await.unwrap();
    let file = created["file"].as_str().unwrap().to_owned();
    assert_eq!(created["drive"], DRIVE);
    assert_eq!(
        graph.lock().unwrap().items[&file].name,
        "Shop.nexo-collection"
    );
    assert_eq!(
        engine.onedrive_read(&read).await.unwrap()["content"]["collection"]["info"]["name"],
        "Shop"
    );
    assert!(
        engine
            .onedrive_write(&write)
            .await
            .unwrap_err()
            .to_string()
            .contains("already")
    );
    let mut wrong = write;
    wrong["location"]["name"] = json!("Shop.json");
    assert!(engine.onedrive_write(&wrong).await.is_err());
}

#[tokio::test]
async fn a_collection_of_postman_is_listed_and_read_with_its_name_and_folder() {
    let (engine, _data, graph) = signed_in(3_600_000).await;
    let exported = json!({"info": {"name": "Europha",
        "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"}, "item": []});
    {
        let mut graph = graph.lock().unwrap();
        graph.folder(FOLDER);
        graph.put(FILE, "Team.nexo-collection", FOLDER, &plain("/a"));
        let bytes = serde_json::to_vec(&exported).unwrap();
        graph.put("file-2", "Europha.postman_collection.json", FOLDER, &bytes);
    }
    let folder = json!({"location": {"kind": "onedrive", "drive": DRIVE, "folder": FOLDER},
                        "resolvedClient": client()});
    let listed = engine.onedrive_list(&folder).await.unwrap();
    let names: Vec<&str> = listed["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["name"].as_str().unwrap())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names.contains(&"Europha.postman_collection.json"));
    let read = engine.onedrive_read(&at("file-2")).await.unwrap();
    assert_eq!(read["converted"], true);
    assert_eq!(read["content"]["collection"]["info"]["name"], "Europha");
    assert_eq!(read["name"], "Europha.postman_collection.json");
    assert_eq!(
        (read["parent"].clone(), read["drive"].clone()),
        (json!(FOLDER), json!(DRIVE))
    );
}
