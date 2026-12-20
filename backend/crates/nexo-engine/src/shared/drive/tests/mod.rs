//! A shared collection in a Google Drive played on loopback (fake.rs): read with its version
//! and nothing downloaded when it did not change, written only over the version expected,
//! a teammate's write Drive took just before this one given back, a new file in a folder and
//! the collections of a folder page by page, the token renewed, and the sign-in with Google's
//! file picker that comes back to a free port with the files picked.
use super::*;
use crate::{egress, now_ms, oauth2_tokens};
use fake::Drive;
use std::sync::{Arc, Mutex};

mod fake;
mod picked;
mod postman;

struct Data(std::path::PathBuf);
impl Drop for Data {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const FILE: &str = "fileAAAAAAAAAA";
const FOLDER: &str = "folderBBBBBBBB";

/// An engine signed in to a Drive played here, with a token that expires in `expires_in` ms.
async fn signed_in(expires_in: i64) -> (Engine, Data, Arc<Mutex<Drive>>) {
    let drive = Arc::new(Mutex::new(Drive::default()));
    let base = fake::start(drive.clone()).await;
    google::TEST_API.with(|api| *api.borrow_mut() = Some(base));
    let data = std::env::temp_dir().join(format!("nexo-drive-{}", uuid::Uuid::new_v4().simple()));
    let engine = Engine::unshared(&data, Some("07".repeat(32)), egress::Policy::AllowAll).unwrap();
    let token = json!({"accessToken": "access-1", "refreshToken": "refresh-1", "obtainedAt": now_ms(),
                       "expiresAt": (now_ms() as i64 + expires_in) as u64});
    oauth2_tokens::store(&engine.vault, "Google Drive own-client", &token)
        .await
        .unwrap();
    drive.lock().unwrap().valid.push("access-1".into());
    (engine, Data(data), drive)
}

fn client() -> Value {
    json!({"id": "own-client", "secret": "own-secret"})
}
fn plain(url: &str) -> Vec<u8> {
    let content = json!({"collection": {"info": {"name": "Team"}, "item": [{"id": "r1", "request": {"url": url}}]},
                         "environments": []});
    serde_json::to_vec(&shared::plain(&content)).unwrap()
}
fn at(file: &str) -> Value {
    json!({"location": {"kind": "drive", "file": file}, "resolvedClient": client()})
}

#[tokio::test]
async fn a_file_is_read_with_its_version_and_nothing_comes_down_when_it_did_not_change() {
    let (engine, _data, drive) = signed_in(3_600_000).await;
    drive
        .lock()
        .unwrap()
        .put(FILE, "Team.nexo-collection", FOLDER, &plain("/a"));
    let read = engine.drive_read(&at(FILE)).await.unwrap();
    assert_eq!(
        read["content"]["collection"]["item"][0]["request"]["url"],
        "/a"
    );
    assert_eq!(read["version"], "rev1");
    let mut again = at(FILE);
    again["known"] = json!("rev1");
    let unchanged = engine.drive_read(&again).await.unwrap();
    assert_eq!(
        unchanged,
        json!({"found": true, "unchanged": true, "version": "rev1"})
    );
    let media = drive
        .lock()
        .unwrap()
        .asked
        .iter()
        .filter(|asked| asked.contains("media"))
        .count();
    assert_eq!(media, 1);
    // A link with a resource key sends it; a file in the trash or not there is not found.
    let mut keyed = at(FILE);
    keyed["location"]["resourceKey"] = json!("0-key");
    engine.drive_read(&keyed).await.unwrap();
    assert!(
        drive
            .lock()
            .unwrap()
            .asked
            .iter()
            .any(|asked| asked.ends_with(&format!("{FILE}/0-key")))
    );
    assert_eq!(
        engine.drive_read(&at("missingCCCCCC")).await.unwrap()["found"],
        false
    );
    drive.lock().unwrap().files.get_mut(FILE).unwrap().trashed = true;
    assert_eq!(engine.drive_read(&at(FILE)).await.unwrap()["found"], false);
}

#[tokio::test]
async fn a_write_goes_only_over_the_version_expected_and_gives_back_a_lost_one() {
    let (engine, _data, drive) = signed_in(3_600_000).await;
    drive
        .lock()
        .unwrap()
        .put(FILE, "Team.nexo-collection", FOLDER, &plain("/a"));
    let content = json!({"collection": {"info": {"name": "Team"}, "item": []}});
    let mut write = at(FILE);
    write["content"] = content.clone();
    write["expected"] = json!("rev0");
    assert!(matches!(
        engine.drive_write(&write).await,
        Err(Error::Conflict)
    ));
    write["expected"] = json!("rev1");
    let written = engine.drive_write(&write).await.unwrap();
    assert_eq!(written, json!({"version": "rev2"}));
    // A teammate's write lands between the check and this one: it comes back to be joined.
    drive.lock().unwrap().between = Some(plain("/theirs"));
    write["expected"] = json!("rev2");
    let written = engine.drive_write(&write).await.unwrap();
    assert_eq!(written["version"], "rev4");
    assert_eq!(
        written["overwritten"]["collection"]["item"][0]["request"]["url"],
        "/theirs"
    );
    let mut gone = at("missingCCCCCC");
    gone["content"] = content;
    gone["expected"] = json!("rev1");
    assert!(
        engine
            .drive_write(&gone)
            .await
            .unwrap_err()
            .to_string()
            .contains("no longer in Google Drive")
    );
}

#[tokio::test]
async fn a_folder_gets_a_new_file_and_lists_its_collections_page_by_page() {
    let (engine, _data, drive) = signed_in(3_600_000).await;
    {
        let mut drive = drive.lock().unwrap();
        drive.page = 1;
        drive.put("aaaaaaaaaaaa", "Pay.nexo-collection", FOLDER, &plain("/p"));
        drive.put("bbbbbbbbbbbb", "notes.txt", FOLDER, b"notes");
    }
    let location = json!({"kind": "drive", "folder": FOLDER, "name": "Shop.nexo-collection"});
    let read = json!({"location": location, "resolvedClient": client()});
    assert_eq!(engine.drive_read(&read).await.unwrap()["found"], false);
    let mut write = read.clone();
    write["content"] = json!({"collection": {"info": {"name": "Shop"}, "item": []}});
    let created = engine.drive_write(&write).await.unwrap();
    let file = created["file"].as_str().unwrap().to_owned();
    assert_eq!(
        drive.lock().unwrap().files[&file].name,
        "Shop.nexo-collection"
    );
    assert_eq!(
        engine.drive_read(&read).await.unwrap()["content"]["collection"]["info"]["name"],
        "Shop"
    );
    let listed = engine
        .drive_list(
            &json!({"location": {"kind": "drive", "folder": FOLDER}, "resolvedClient": client()}),
        )
        .await
        .unwrap();
    let names: Vec<&str> = listed["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Pay.nexo-collection", "Shop.nexo-collection"]);
    let mut wrong = write;
    wrong["location"]["name"] = json!("Shop.json");
    assert!(engine.drive_write(&wrong).await.is_err());
}

#[tokio::test]
async fn an_expired_or_refused_token_is_renewed_and_otherwise_a_sign_in_is_asked() {
    let (engine, _data, drive) = signed_in(-1).await;
    drive
        .lock()
        .unwrap()
        .put(FILE, "Team.nexo-collection", FOLDER, &plain("/a"));
    drive.lock().unwrap().renews = true;
    engine.drive_read(&at(FILE)).await.unwrap();
    let asked = drive.lock().unwrap().asked.clone();
    assert!(asked[0].starts_with("TOKEN ") && asked[0].contains("refresh_token=refresh-1"));
    assert!(asked[0].contains("client_secret=own-secret"));
    assert!(asked[1].contains("access-2"));
    // Drive stops taking the token: renewed once more; the renewal refused asks a sign-in.
    drive.lock().unwrap().valid.clear();
    drive.lock().unwrap().renews = false;
    let refused = engine.drive_read(&at(FILE)).await;
    assert!(matches!(refused, Err(Error::SignIn(_))), "{refused:?}");
    let without =
        json!({"location": {"kind": "drive", "file": FILE}, "resolvedClient": {"id": "other"}});
    assert!(matches!(
        engine.drive_read(&without).await,
        Err(Error::SignIn(_))
    ));
}

#[tokio::test]
async fn the_sign_in_shows_the_picker_and_comes_back_to_a_free_port_with_what_was_picked() {
    let (engine, _data, drive) = signed_in(3_600_000).await;
    drive.lock().unwrap().renews = true;
    let started = engine
        .drive_sign_in(&json!({"resolvedClient": client(), "pick": [FOLDER], "folder": true, "openBrowser": false}))
        .await
        .unwrap();
    assert_eq!(
        (started["systemBrowser"].clone(), started["picker"].clone()),
        (json!(true), json!(false))
    );
    let address = url::Url::parse(started["authorizationUrl"].as_str().unwrap()).unwrap();
    let query: std::collections::HashMap<String, String> =
        address.query_pairs().into_owned().collect();
    assert_eq!(query["scope"], google::SCOPE_ALL);
    let redirect = started["redirectUri"].as_str().unwrap().to_owned();
    assert!(!redirect.contains(":0/"), "{redirect}");
    let back = format!(
        "{redirect}?code=c1&state={}&picked_file_ids={FILE},bad%20id",
        query["state"]
    );
    let page = reqwest::get(&back).await.unwrap();
    assert!(page.status().is_success());
    let session = started["session"].as_str().unwrap();
    let done = engine.oauth2_progress(session).await.unwrap();
    assert_eq!(done["state"], "done", "{done}");
    assert_eq!(done["picked"], json!([FILE]));
    assert_eq!(done["token"]["name"], "Google Drive own-client");
    // Nexo's own client shows the picker on the link, with only the files picked.
    let nexo = Client {
        id: "nexo".into(),
        secret: String::new(),
        own: false,
    };
    let settings = google::sign_in_settings(
        &nexo,
        &Pick {
            ids: &[FILE.into()],
            folder: false,
        },
    );
    assert_eq!(settings["scope"], google::SCOPE_FILES);
}
