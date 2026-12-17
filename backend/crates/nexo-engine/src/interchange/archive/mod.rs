//! A ZIP of documents, such as the export of a workspace (Nexo's or Postman's): each JSON
//! or YAML file in it is imported as if it had been chosen alone, in the order of the
//! archive. Its sizes are only what it says, so it is read within limits: so many files,
//! each one so large and all of them together.
use super::import;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use nexo_domain::{Error, Result, text};
use serde_json::{Value, json};
use std::io::{Cursor, Read};

/// Files of an archive, at most.
const MAX_FILES: usize = 5000;
/// Size of a file read, at most, once uncompressed.
const MAX_FILE: u64 = 16 << 20;
/// Size of every file read, at most, together.
const MAX_TOTAL: u64 = 128 << 20;

fn unreadable() -> Error {
    Error::Validation(text!("The ZIP file could not be read"))
}

/// Whether a file of the archive is a document: JSON or YAML, outside hidden folders and
/// the one macOS adds.
fn document(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    !path
        .split('/')
        .any(|part| part.starts_with('.') || part == "__MACOSX")
        && [".json", ".yaml", ".yml"]
            .iter()
            .any(|extension| lower.ends_with(extension))
}

/// The documents of the archive, by their path inside it.
fn read(archive: &str) -> Result<Vec<(String, Vec<u8>)>> {
    let bytes = STANDARD.decode(archive.trim()).map_err(|_| unreadable())?;
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| unreadable())?;
    if zip.len() > MAX_FILES {
        return Err(Error::Validation(text!(
            "A ZIP file can have at most {max_files} files",
            max_files = MAX_FILES
        )));
    }
    let mut files = Vec::new();
    let mut total = 0;
    for index in 0..zip.len() {
        let mut file = zip.by_index(index).map_err(|_| unreadable())?;
        let path = file.name().map_err(|_| unreadable())?.replace('\\', "/");
        if file.is_dir() || !document(&path) {
            continue;
        }
        let mut content = Vec::new();
        file.by_ref()
            .take(MAX_FILE + 1)
            .read_to_end(&mut content)
            .map_err(|_| unreadable())?;
        total += content.len() as u64;
        if content.len() as u64 > MAX_FILE || total > MAX_TOTAL {
            return Err(Error::Validation(text!(
                "The files of a ZIP can take at most {max_file} MB each and {max_total} MB together",
                max_file = MAX_FILE >> 20,
                max_total = MAX_TOTAL >> 20
            )));
        }
        files.push((path, content));
    }
    Ok(files)
}

/// Requests and folders of the items of a collection or folder.
fn count(items: &Value, requests: &mut usize, folders: &mut usize) {
    for item in items.as_array().into_iter().flatten() {
        if item["item"].is_array() {
            *folders += 1;
            count(&item["item"], requests, folders);
        } else if item.get("request").is_some() {
            *requests += 1;
        }
    }
}

/// The import of every document of a ZIP in base64: the first as `kind`, `name` and
/// `value`, the rest in `more`, and the report, which names the files that are not
/// documents Nexo imports.
pub(super) fn import_archive(archive: &str) -> Result<Value> {
    let mut documents = Vec::new();
    let mut notes = Vec::new();
    for (path, content) in read(archive)? {
        let imported = String::from_utf8(content)
            .ok()
            .and_then(|text| import(&json!({"content": text})).ok());
        let Some(mut result) = imported else {
            notes.push(json!({"code": "unsupported", "item": path}));
            continue;
        };
        let more = result.get_mut("more").map(Value::take).unwrap_or_default();
        let report = result
            .get_mut("report")
            .map(Value::take)
            .unwrap_or_default();
        notes.extend(report["notes"].as_array().into_iter().flatten().cloned());
        documents.push(
            json!({"kind": result["kind"], "name": result["name"], "value": result["value"]}),
        );
        documents.extend(more.as_array().into_iter().flatten().cloned());
    }
    let (mut requests, mut folders, mut environments) = (0, 0, 0);
    for document in &documents {
        match document["kind"].as_str() {
            Some("collection") => count(&document["value"]["item"], &mut requests, &mut folders),
            Some("environment") => environments += 1,
            _ => {}
        }
    }
    let mut documents = documents.into_iter();
    let mut first = documents
        .next()
        .ok_or_else(|| Error::Validation(text!("There is nothing to import in this file")))?;
    first["more"] = Value::Array(documents.collect());
    first["report"] = json!({
        "source": "archive",
        "requests": requests,
        "folders": folders,
        "environments": environments,
        "notes": notes,
    });
    Ok(first)
}

#[cfg(test)]
mod tests;
