//! ZIP files of documents, written as Postman and other tools write them: compressed.
use super::super::import;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;

/// A ZIP of these files, compressed, in base64; a path that ends in `/` is a folder.
fn archive(files: &[(&str, &str)]) -> String {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (path, content) in files {
        if path.ends_with('/') {
            zip.add_directory(*path, options).unwrap();
        } else {
            zip.start_file(*path, options).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
    }
    STANDARD.encode(zip.finish().unwrap().into_inner())
}

fn imported(files: &[(&str, &str)]) -> Value {
    import(&json!({"content": "", "archive": archive(files)})).unwrap()
}

fn refused(archive: String) -> String {
    import(&json!({"content": "", "archive": archive}))
        .unwrap_err()
        .to_string()
}

const SHOP: &str = r#"{
  "info": {"name": "Shop", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
  "item": [
    {"name": "Orders", "item": [{"name": "List", "request": {"method": "GET", "url": "{{host}}/orders"}}]},
    {"name": "Health", "request": {"method": "GET", "url": "{{host}}/health"}}
  ]
}"#;

#[test]
fn a_workspace_export_brings_every_document_back_in_its_order() {
    let result = imported(&[
        ("collections/", ""),
        ("collections/Shop.postman_collection.json", SHOP),
        (
            "environments/Local.postman_environment.json",
            r#"{"name": "Local", "values": [{"key": "host", "value": "http://a.test"}], "_postman_variable_scope": "environment"}"#,
        ),
        (
            "globals.postman_globals.json",
            r#"{"name": "Globals", "values": [{"key": "g", "value": "1"}], "_postman_variable_scope": "globals"}"#,
        ),
        ("broken.json", "{"),
        ("readme.txt", "not a document"),
        (
            "__MACOSX/collections/._Shop.postman_collection.json",
            "\u{0}",
        ),
        (".git/config.json", "{}"),
    ]);
    assert_eq!(result["kind"], "collection");
    assert_eq!(result["name"], "Shop");
    assert_eq!(result["value"]["item"][1]["name"], "Health");
    let more: Vec<(&str, &str)> = result["more"]
        .as_array()
        .unwrap()
        .iter()
        .map(|document| {
            (
                document["kind"].as_str().unwrap(),
                document["name"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(more, [("environment", "Local"), ("globals", "Globals")]);
    assert_eq!(
        result["report"],
        json!({
            "source": "archive",
            "requests": 2,
            "folders": 1,
            "environments": 1,
            "notes": [{"code": "unsupported", "item": "broken.json"}],
        })
    );
}

#[test]
fn the_exports_of_other_tools_in_an_archive_keep_their_notes() {
    let bruno = include_str!("../tools/fixtures/bruno-export.json");
    let result = imported(&[("bruno.json", bruno)]);
    assert_eq!(result["report"]["source"], "archive");
    let notes = result["report"]["notes"].as_array().unwrap();
    assert!(
        notes
            .iter()
            .any(|note| note["code"] == "unsupported" && note["item"] == "Stream pets")
    );
    assert!(result["report"]["environments"].as_u64().unwrap() >= 1);
}

#[test]
fn archives_are_read_within_their_limits() {
    assert!(refused("not base64!".into()).contains("could not be read"));
    assert!(refused(STANDARD.encode("not a zip")).contains("could not be read"));
    assert!(refused(archive(&[("readme.txt", "")])).contains("nothing to import"));
    let folders: Vec<String> = (0..=5000).map(|n| format!("f{n}/")).collect();
    let folders: Vec<(&str, &str)> = folders.iter().map(|path| (path.as_str(), "")).collect();
    assert!(refused(archive(&folders)).contains("at most 5000 files"));
    let large = "a".repeat((16 << 20) + 1);
    assert!(refused(archive(&[("large.json", &large)])).contains("16 MB each"));
}
