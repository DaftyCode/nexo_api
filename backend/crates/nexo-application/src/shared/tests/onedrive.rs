//! Collections shared in OneDrive and SharePoint (C-02): the link asked to Graph once and
//! kept by its ids and address; sharing only in a folder; a folder whose collections all come
//! in, and those added later; the person's own Microsoft client; and a file no longer there.
use super::*;

const FILE_LINK: &str = "https://1drv.ms/u/s!AmFile";
const FOLDER_LINK: &str = "https://contoso-my.sharepoint.com/:f:/g/personal/ana/EaFolder";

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
fn links(fake: &Fake, link: &str, id: &str, folder: bool) {
    fake.shared
        .lock()
        .unwrap()
        .links
        .insert(link.into(), (id.into(), folder));
}
async fn status(application: &Application) -> Value {
    run(
        application,
        Operation::SharedStatus,
        json!({"workspace": "local"}),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn a_link_of_a_file_is_asked_once_and_the_file_kept_by_its_ids() {
    let (application, fake) = shop();
    fake.cloud_file(
        "onedrive",
        "folder-1",
        "file-1",
        "Team.nexo-collection",
        content("Team", "t1", "/t"),
    );
    links(&fake, FILE_LINK, "file-1", false);
    let link = json!({"workspace": "local", "onedrive": FILE_LINK,
                      "client": {"id": "mine", "tenant": "contoso.com"}});
    let linked = run(&application, Operation::SharedLink, link.clone())
        .await
        .unwrap();
    assert!(linked["collection"].is_string());
    let listed = executed(&fake, "shared.list");
    assert_eq!(listed.len(), 1);
    assert_eq!(
        listed[0]["resolvedClient"],
        json!({"id": "mine", "tenant": "contoso.com"})
    );
    let read = executed(&fake, "shared.read");
    assert_eq!(
        read[0]["location"],
        json!({"kind": "onedrive", "file": "file-1", "drive": "d1",
               "address": "https://onedrive.test/file-1",
               "client": {"id": "mine", "tenant": "contoso.com"}})
    );
    let shown = status(&application).await;
    assert_eq!(shown["links"][0]["kind"], "onedrive");
    assert_eq!(shown["links"][0]["path"], "https://onedrive.test/file-1");
    // Another link of the same file is the same collection.
    let refused = run(&application, Operation::SharedLink, link).await;
    assert!(refused.is_err());
    // The look every few seconds does not ask OneDrive; opening the workspace does.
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
    // Signing in again goes to Microsoft with the person's own client.
    let collection = linked["collection"].as_str().unwrap();
    let started = run(
        &application,
        Operation::SharedSignIn,
        json!({"workspace": "local", "collection": collection}),
    )
    .await
    .unwrap();
    assert_eq!(started["provider"], "onedrive");
    assert_eq!(started["client"]["tenant"], "contoso.com");
    let unknown = json!({"workspace": "local", "onedrive": "https://1drv.ms/u/s!Unknown"});
    assert!(
        run(&application, Operation::SharedLink, unknown)
            .await
            .is_err()
    );
    let wrong = json!({"workspace": "local", "onedrive": "https://example.com/u/s!A"});
    assert!(
        run(&application, Operation::SharedLink, wrong)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn sharing_in_onedrive_creates_the_file_in_the_folder_of_the_link() {
    let (application, fake) = shop();
    links(&fake, FILE_LINK, "file-1", false);
    links(&fake, FOLDER_LINK, "folder-1", true);
    fake.cloud_file(
        "onedrive",
        "folder-1",
        "file-1",
        "Team.nexo-collection",
        content("Team", "t1", "/t"),
    );
    let file =
        json!({"workspace": "local", "collection": "c1", "onedrive": FILE_LINK, "encrypt": false});
    let refused = run(&application, Operation::SharedShare, file)
        .await
        .unwrap_err();
    assert!(
        refused.to_string().contains("folder of OneDrive"),
        "{refused}"
    );
    let folder = json!({"workspace": "local", "collection": "c1", "onedrive": FOLDER_LINK, "encrypt": false});
    run(&application, Operation::SharedShare, folder)
        .await
        .unwrap();
    let written = executed(&fake, "shared.write");
    assert_eq!(written[0]["location"]["name"], "Shop.nexo-collection");
    assert_eq!(written[0]["location"]["folder"], "folder-1");
    assert_eq!(written[0]["location"]["drive"], "d1");
    let shown = status(&application).await;
    let created = shown["links"][0]["path"].as_str().unwrap();
    assert!(
        created.starts_with("https://onedrive.test/new"),
        "{created}"
    );
}

#[tokio::test]
async fn a_folder_brings_each_collection_and_those_added_later() {
    let (application, fake) = shop();
    links(&fake, FOLDER_LINK, "folder-1", true);
    fake.cloud_file(
        "onedrive",
        "folder-1",
        "file-1",
        "Team.nexo-collection",
        content("Team", "t1", "/t"),
    );
    fake.cloud_file(
        "onedrive",
        "folder-1",
        "file-2",
        "Pay.nexo-collection",
        content("Pay", "p1", "/p"),
    );
    let linked = run(
        &application,
        Operation::SharedLink,
        json!({"workspace": "local", "onedrive": FOLDER_LINK}),
    )
    .await
    .unwrap();
    assert_eq!(linked["collections"].as_array().unwrap().len(), 2);
    let again = run(
        &application,
        Operation::SharedLink,
        json!({"workspace": "local", "onedrive": FOLDER_LINK}),
    )
    .await
    .unwrap_err();
    assert!(again.to_string().contains("folder of OneDrive"), "{again}");
    // A teammate shares one more in the folder: it comes in when the workspace opens.
    fake.cloud_file(
        "onedrive",
        "folder-1",
        "file-3",
        "Orders.nexo-collection",
        content("Orders", "o1", "/o"),
    );
    run(
        &application,
        Operation::SharedPoll,
        json!({"workspace": "local", "opening": true}),
    )
    .await
    .unwrap();
    let shown = status(&application).await;
    assert_eq!(shown["links"].as_array().unwrap().len(), 3);
    let followed: Vec<Document> = fake
        .documents
        .lock()
        .unwrap()
        .iter()
        .filter(|d| d.kind == DocumentKind::SharedLink && d.value["folder"].is_object())
        .cloned()
        .collect();
    assert_eq!(followed.len(), 1);
    assert_eq!(followed[0].name, "OneDrive folder");
    assert_eq!(followed[0].value["folder"]["kind"], "onedrive");
}

#[tokio::test]
async fn a_file_no_longer_in_onedrive_is_not_written_again() {
    let (application, fake) = shop();
    links(&fake, FILE_LINK, "file-1", false);
    fake.cloud_file(
        "onedrive",
        "folder-1",
        "file-1",
        "Team.nexo-collection",
        content("Team", "t1", "/t"),
    );
    let linked = run(
        &application,
        Operation::SharedLink,
        json!({"workspace": "local", "onedrive": FILE_LINK}),
    )
    .await
    .unwrap();
    fake.shared.lock().unwrap().files.remove("onedrive:file-1");
    let collection = linked["collection"].as_str().unwrap();
    let refused = run(
        &application,
        Operation::SharedSync,
        json!({"workspace": "local", "collection": collection}),
    )
    .await
    .unwrap_err();
    assert!(
        refused.to_string().contains("no longer in OneDrive"),
        "{refused}"
    );
    assert!(executed(&fake, "shared.write").is_empty());
}

#[tokio::test]
async fn a_collection_of_postman_in_a_folder_is_shared_next_to_it() {
    let (application, fake) = shop();
    links(&fake, FOLDER_LINK, "folder-1", true);
    let postman = json!({"postman": {"info": {"name": "Europha"}, "item": [request("e1", "/e")]}});
    let name = "Europha.postman_collection.json";
    fake.cloud_file("onedrive", "folder-1", "file-1", name, postman);
    let link = json!({"workspace": "local", "onedrive": FOLDER_LINK});
    let linked = run(&application, Operation::SharedLink, link)
        .await
        .unwrap();
    assert_eq!(linked["converted"], 1);
    let shared = fake.shared.lock().unwrap();
    let files = &shared.folders["folder-1"];
    let (id, _) = files
        .iter()
        .find(|(_, name)| name == "Europha.nexo-collection")
        .unwrap();
    assert!(shared.files.contains_key(&format!("onedrive:{id}")));
}
