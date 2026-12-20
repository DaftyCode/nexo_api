//! Collections shared in Google Drive (C-02): a link of a file, picked first with Nexo's own
//! client; sharing in a folder; a folder whose collections all come in and those added later
//! too; the person's own client from the vault; the sign-in asked for; a teammate's write
//! that Drive took just before this Nexo's, joined; and a file no longer there.
use super::*;

mod folder;
mod postman;

const FILE: &str = "1ELSk6NQsZOe9nYCytcpLYhnL5MxAr2qD";
const FOLDER: &str = "138LlbKjus1nS5Yw2pgRG3av5XHhwXq7l";

fn file_link() -> String {
    format!("https://drive.google.com/file/d/{FILE}/view?usp=drive_link")
}
fn folder_link() -> String {
    format!("https://drive.google.com/drive/folders/{FOLDER}?usp=sharing")
}
fn content(name: &str, id: &str, url: &str) -> Value {
    json!({"collection": {"info": {"name": name}, "item": [request(id, url)]}, "environments": []})
}
fn executed(fake: &Fake, operation: &str) -> Vec<Value> {
    fake.executed
        .lock()
        .unwrap()
        .iter()
        .filter(|(each, _)| each == operation)
        .map(|(_, payload)| payload.clone())
        .collect()
}
fn named(fake: &Fake, name: &str) -> Document {
    fake.documents
        .lock()
        .unwrap()
        .iter()
        .find(|d| d.kind == DocumentKind::Collection && d.name == name)
        .unwrap()
        .clone()
}

#[tokio::test]
async fn a_file_of_drive_is_picked_first_then_kept_in_step_like_one_on_a_server() {
    let (application, fake) = shop();
    fake.drive_file(
        FOLDER,
        FILE,
        "Team.nexo-collection",
        content("Team", "t1", "/t"),
    );
    fake.shared.lock().unwrap().hidden.push(FILE.into());
    let link = json!({"workspace": "local", "drive": file_link()});
    let refused = run(&application, Operation::SharedLink, link.clone()).await;
    assert!(matches!(refused, Err(Error::SignIn(_))), "{refused:?}");
    // The sign-in shows Google's picker on the file of the link.
    let started = run(&application, Operation::SharedSignIn, link.clone())
        .await
        .unwrap();
    assert_eq!(
        (started["pick"].clone(), started["folder"].clone()),
        (json!([FILE]), json!(false))
    );
    assert_eq!(started["picker"], true);
    fake.shared.lock().unwrap().hidden.clear();
    let mut picked = link.clone();
    picked["picked"] = json!([FILE]);
    let linked = run(&application, Operation::SharedLink, picked)
        .await
        .unwrap();
    assert!(linked["collection"].is_string());
    let status = run(
        &application,
        Operation::SharedStatus,
        json!({"workspace": "local"}),
    )
    .await
    .unwrap();
    assert_eq!(status["links"][0]["kind"], "drive");
    assert_eq!(
        status["links"][0]["path"],
        format!("https://drive.google.com/file/d/{FILE}/view")
    );
    assert!(
        run(&application, Operation::SharedLink, link)
            .await
            .is_err()
    );
    // The look every few seconds does not ask Drive; opening the workspace does.
    let before = executed(&fake, "shared.read").len();
    run(
        &application,
        Operation::SharedPoll,
        json!({"workspace": "local"}),
    )
    .await
    .unwrap();
    assert_eq!(executed(&fake, "shared.read").len(), before);
    run(
        &application,
        Operation::SharedPoll,
        json!({"workspace": "local", "opening": true}),
    )
    .await
    .unwrap();
    assert_eq!(executed(&fake, "shared.read").len(), before + 1);
}

#[tokio::test]
async fn sharing_in_drive_creates_the_file_in_the_folder_of_the_link() {
    let (application, fake) = shop();
    let file =
        json!({"workspace": "local", "collection": "c1", "drive": file_link(), "encrypt": false});
    assert!(
        run(&application, Operation::SharedShare, file)
            .await
            .is_err()
    );
    let folder =
        json!({"workspace": "local", "collection": "c1", "drive": folder_link(), "encrypt": false});
    run(&application, Operation::SharedShare, folder)
        .await
        .unwrap();
    let written = executed(&fake, "shared.write");
    assert_eq!(written[0]["location"]["name"], "Shop.nexo-collection");
    assert_eq!(written[0]["location"]["folder"], FOLDER);
    let link = fake
        .documents
        .lock()
        .unwrap()
        .iter()
        .find(|d| d.kind == DocumentKind::SharedLink)
        .unwrap()
        .clone();
    let created = link.value["location"]["file"].as_str().unwrap().to_owned();
    assert!(link.value["location"].get("name").is_none());
    let (content, _, _) = fake.shared_file(&format!("drive:{created}")).unwrap();
    assert_eq!(content["collection"]["info"]["name"], "Shop");
}

#[tokio::test]
async fn a_teammates_write_drive_took_just_before_this_one_is_joined() {
    let (application, fake) = shop();
    fake.drive_file(
        FOLDER,
        FILE,
        "Team.nexo-collection",
        content("Team", "t1", "/t"),
    );
    let linked = run(
        &application,
        Operation::SharedLink,
        json!({"workspace": "local", "drive": file_link()}),
    )
    .await
    .unwrap();
    let id = linked["collection"].as_str().unwrap().to_owned();
    let mut lost = content("Team", "t1", "/t");
    lost["collection"]["item"]
        .as_array_mut()
        .unwrap()
        .push(request("t2", "/theirs"));
    fake.shared.lock().unwrap().lost = Some(lost);
    let mut mine = named(&fake, "Team");
    mine.value["item"][0]["request"]["url"] = json!("/mine");
    application.save_document(mine).await.unwrap();
    let (file, _, _) = fake.shared_file(&format!("drive:{FILE}")).unwrap();
    let urls: Vec<&str> = file["collection"]["item"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["request"]["url"].as_str().unwrap())
        .collect();
    assert_eq!(urls, ["/mine", "/theirs"]);
    let here = fake
        .documents
        .lock()
        .unwrap()
        .iter()
        .find(|d| d.id.as_str() == id)
        .unwrap()
        .clone();
    assert_eq!(here.value["item"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn a_sign_in_or_a_file_no_longer_there_is_said_on_the_collection() {
    let (application, fake) = shop();
    fake.drive_file(
        FOLDER,
        FILE,
        "Team.nexo-collection",
        content("Team", "t1", "/t"),
    );
    let linked = run(
        &application,
        Operation::SharedLink,
        json!({"workspace": "local", "drive": file_link()}),
    )
    .await
    .unwrap();
    let collection = linked["collection"].as_str().unwrap().to_owned();
    fake.shared.lock().unwrap().sign_in = true;
    let polled = run(
        &application,
        Operation::SharedPoll,
        json!({"workspace": "local", "opening": true}),
    )
    .await
    .unwrap();
    assert_eq!(polled["links"][0]["signIn"], true);
    let started = run(
        &application,
        Operation::SharedSignIn,
        json!({"workspace": "local", "collection": collection}),
    )
    .await
    .unwrap();
    assert_eq!(started["pick"], json!([FILE]));
    fake.shared.lock().unwrap().sign_in = false;
    fake.shared
        .lock()
        .unwrap()
        .files
        .remove(&format!("drive:{FILE}"));
    let gone = run(
        &application,
        Operation::SharedSync,
        json!({"workspace": "local", "collection": collection}),
    )
    .await
    .unwrap_err();
    assert!(
        gone.to_string().contains("no longer in Google Drive"),
        "{gone}"
    );
    let status = run(
        &application,
        Operation::SharedStatus,
        json!({"workspace": "local"}),
    )
    .await
    .unwrap();
    assert_eq!(status["links"][0]["signIn"], false);
}
