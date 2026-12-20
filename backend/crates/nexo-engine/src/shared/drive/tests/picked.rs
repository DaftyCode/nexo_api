//! The files picked in a folder that its listing leaves out come with their names: a
//! shortcut as the file it points to, a folder not at all, and one Nexo may not see without
//! a name.
use super::*;
use fake::File;

const UNLISTED: &str = "unlistedDDDDDD";
const SHORTCUT: &str = "shortcutEEEEEE";
const TARGET: &str = "targetFFFFFFFF";
const INNER: &str = "innerGGGGGGGGG";

#[tokio::test]
async fn the_files_picked_in_a_folder_come_with_their_names_even_when_it_does_not_list_them() {
    let (engine, _data, drive) = signed_in(3_600_000).await;
    {
        let mut drive = drive.lock().unwrap();
        drive.put(FILE, "Pay.nexo-collection", FOLDER, &plain("/p"));
        drive.put(UNLISTED, "Users.nexo-collection", FOLDER, &plain("/u"));
        drive.put(
            TARGET,
            "Orders.nexo-collection",
            "elsewhereHHHHH",
            &plain("/o"),
        );
        drive.unlisted.push(UNLISTED.into());
        drive.files.insert(
            SHORTCUT.into(),
            File {
                name: "Orders".into(),
                parent: FOLDER.into(),
                mime: Some("application/vnd.google-apps.shortcut".into()),
                target: Some(TARGET.into()),
                ..File::default()
            },
        );
        drive.files.insert(
            INNER.into(),
            File {
                name: "Old".into(),
                parent: FOLDER.into(),
                mime: Some("application/vnd.google-apps.folder".into()),
                ..File::default()
            },
        );
        drive.unlisted.extend([SHORTCUT.into(), INNER.into()]);
    }
    let picked = [
        FILE,
        UNLISTED,
        SHORTCUT,
        INNER,
        FOLDER,
        "missingIIIIIII",
        "bad id",
    ];
    let listed = engine
        .drive_list(&json!({"location": {"kind": "drive", "folder": FOLDER},
                            "resolvedClient": client(), "picked": picked}))
        .await
        .unwrap();
    assert_eq!(
        listed["files"],
        json!([
            {"id": FILE, "name": "Pay.nexo-collection", "version": "rev1"},
            {"id": UNLISTED, "name": "Users.nexo-collection", "version": "rev2"},
            {"id": TARGET, "name": "Orders.nexo-collection", "version": "rev3"},
            {"id": "missingIIIIIII", "name": ""},
        ])
    );
    // Only those left out are asked for, each once; a listed file and the folder are not.
    let asked = drive.lock().unwrap().asked.clone();
    let gets: Vec<&String> = asked.iter().filter(|a| a.starts_with("GET ")).collect();
    assert_eq!(gets.len(), 5, "{gets:?}");
    assert!(!gets.iter().any(|a| a.contains(FILE) || a.contains(FOLDER)));
}
