//! The engine's shared files, kept in memory: each path with its content, the team key it
//! was sealed with and its version, as `shared.read`, `shared.write` and `shared.stat` see
//! them. A test plays a teammate by writing a file itself (`Fake::teammate_writes`). Google
//! Drive (C-02) keeps its files as `drive:<id>`, in folders, some not visible to Nexo's own
//! client until picked (`hidden`, and folders it may not write in: `closed`), and may lose a
//! write to a teammate's (`lost`). A collection of Postman is kept as `{"postman": …}`.
//! OneDrive keeps them as `onedrive:<id>`, in the same folders, with the links that name them.
use super::*;
use nexo_domain::text;
use std::collections::HashMap;

/// A file: its content, the key it was sealed with and its version.
pub(crate) type SharedFile = (Value, Option<String>, u64);

#[derive(Default)]
pub(crate) struct SharedFiles {
    pub(crate) files: HashMap<String, SharedFile>,
    next: u64,
    /// The files of each folder of Drive: their ids and names.
    pub(crate) folders: HashMap<String, Vec<(String, String)>>,
    /// Files of Drive Nexo's own client may not see yet.
    pub(crate) hidden: Vec<String>,
    /// Folders of Drive Nexo's own client may not add files to until they are picked.
    pub(crate) closed: Vec<String>,
    /// Drive asks the person to sign in.
    pub(crate) sign_in: bool,
    /// A teammate's content Drive took just before the next write, which wrote over it.
    pub(crate) lost: Option<Value>,
    /// The links of OneDrive: the file or folder each names, and whether it is a folder.
    pub(crate) links: HashMap<String, (String, bool)>,
}

/// Whether a location is in a cloud: Google Drive or OneDrive.
fn in_cloud(location: &Value) -> bool {
    location["kind"] == "drive" || location["kind"] == "onedrive"
}

/// What OneDrive answers of a file or a folder.
fn onedrive_item(id: &str, name: &str, folder: bool) -> Value {
    json!({"id": id, "drive": "d1", "name": name, "folder": folder,
           "address": format!("https://onedrive.test/{id}")})
}

/// Where a file is, as the fake keeps it: its path, URL or file of Drive.
fn place(shared: &SharedFiles, location: &Value) -> String {
    if in_cloud(location) {
        let file = location["file"].as_str().map(String::from).or_else(|| {
            let folder = location["folder"].as_str().unwrap_or_default();
            shared.folders.get(folder).and_then(|files| {
                files
                    .iter()
                    .find(|(_, name)| location["name"].as_str() == Some(name.as_str()))
                    .map(|(id, _)| id.clone())
            })
        });
        let kind = location["kind"].as_str().unwrap_or_default();
        return format!("{kind}:{}", file.unwrap_or_default());
    }
    location["path"]
        .as_str()
        .or(location["url"].as_str())
        .unwrap_or_default()
        .to_owned()
}

impl SharedFiles {
    fn put(&mut self, path: &str, content: Value, key: Option<String>) -> u64 {
        self.next += 1;
        self.files.insert(path.into(), (content, key, self.next));
        self.next
    }
}

fn answer(version: u64) -> Value {
    json!({"version": format!("v{version}"), "stamp": format!("s{version}")})
}

impl Fake {
    /// A teammate's Nexo writes the file: its version changes.
    pub(crate) fn teammate_writes(&self, path: &str, content: Value) {
        let mut shared = self.shared.lock().unwrap();
        let key = shared.files.get(path).and_then(|file| file.1.clone());
        shared.put(path, content, key);
    }

    /// A file of Drive in a folder, written by a teammate.
    pub(crate) fn drive_file(&self, folder: &str, id: &str, name: &str, content: Value) {
        self.cloud_file("drive", folder, id, name, content);
    }

    /// A file of Drive or OneDrive (`kind`) in a folder, written by a teammate.
    pub(crate) fn cloud_file(
        &self,
        kind: &str,
        folder: &str,
        id: &str,
        name: &str,
        content: Value,
    ) {
        let mut shared = self.shared.lock().unwrap();
        shared.put(&format!("{kind}:{id}"), content, None);
        shared
            .folders
            .entry(folder.into())
            .or_default()
            .push((id.into(), name.into()));
    }

    /// The content of a file now.
    pub(crate) fn shared_file(&self, path: &str) -> Option<SharedFile> {
        self.shared.lock().unwrap().files.get(path).cloned()
    }

    pub(super) fn shared_answer(&self, operation: Operation, payload: &Value) -> Result<Value> {
        let mut shared = self.shared.lock().unwrap();
        let location = &payload["location"];
        let path = place(&shared, location);
        let key = payload["resolvedKey"].as_str().map(String::from);
        let drive = in_cloud(location);
        if drive && shared.sign_in {
            return Err(Error::SignIn(text!(
                "Sign in to Google Drive to reach the shared collection"
            )));
        }
        let hidden = drive
            && payload["resolvedClient"].is_null()
            && shared.hidden.iter().any(|id| path == format!("drive:{id}"));
        match operation {
            Operation::SharedRead => {
                let file = shared.files.get(&path).cloned().filter(|_| !hidden);
                let Some((content, sealed, version)) = file else {
                    return Ok(json!({"found": false}));
                };
                let mut read = answer(version);
                read["found"] = json!(true);
                // A server asked with the version it has sends nothing.
                if location["kind"] != "folder" {
                    read["stamp"] = Value::Null;
                    if payload["known"] == read["version"] {
                        return Ok(
                            json!({"found": true, "unchanged": true, "version": read["version"]}),
                        );
                    }
                }
                read["encrypted"] = json!(sealed.is_some());
                if let Some(postman) = content.get("postman") {
                    let id = path.split(':').nth(1).unwrap_or_default();
                    let (folder, name) = shared
                        .folders
                        .iter()
                        .find_map(|(folder, files)| {
                            let found = files.iter().find(|(each, _)| each == id)?;
                            Some((folder.clone(), found.1.clone()))
                        })
                        .unwrap_or_default();
                    read["converted"] = json!(true);
                    read["content"] = json!({"collection": postman, "environments": []});
                    (read["name"], read["parent"]) = (json!(name), json!(folder));
                    return Ok(read);
                }
                match (sealed, key) {
                    (Some(_), None) => read["locked"] = json!(true),
                    (Some(sealed), Some(key)) if sealed != key => {
                        return Err(Error::Validation(text!(
                            "The team key does not open this shared collection"
                        )));
                    }
                    _ => read["content"] = content,
                }
                Ok(read)
            }
            Operation::SharedWrite => {
                let current = shared.files.get(&path).map(|file| format!("v{}", file.2));
                if current.is_some() && current.as_deref() != payload["expected"].as_str() {
                    return Err(Error::Conflict);
                }
                let mut created = None;
                let mut path = path;
                if drive && current.is_none() {
                    let id = format!("new{}", shared.next + 1);
                    let folder = location["folder"].as_str().unwrap_or_default().to_owned();
                    if payload["resolvedClient"].is_null() && shared.closed.contains(&folder) {
                        return Err(Error::SignIn(text!(
                            "Google Drive does not let Nexo add files to this folder yet: sign in and pick the folder"
                        )));
                    }
                    let name = location["name"].as_str().unwrap_or_default().to_owned();
                    shared
                        .folders
                        .entry(folder)
                        .or_default()
                        .push((id.clone(), name));
                    path = format!("{}:{id}", location["kind"].as_str().unwrap_or_default());
                    created = Some(id);
                }
                let version = shared.put(&path, payload["content"].clone(), key);
                let mut written = answer(version);
                if location["kind"] != "folder" {
                    written["stamp"] = Value::Null;
                }
                if let Some(id) = created {
                    if location["kind"] == "onedrive" {
                        written["drive"] = json!("d1");
                        written["address"] = json!(format!("https://onedrive.test/{id}"));
                    }
                    written["file"] = json!(id);
                }
                if let Some(lost) = shared.lost.take().filter(|_| drive) {
                    written["overwritten"] = lost;
                }
                Ok(written)
            }
            Operation::SharedList if location["link"].is_string() => {
                let link = location["link"].as_str().unwrap_or_default();
                let Some((id, folder)) = shared.links.get(link).cloned() else {
                    return Err(Error::Validation(text!(
                        "There is no file or folder at that link of OneDrive, or your Microsoft account may not open it"
                    )));
                };
                let mut listed = json!({"item": onedrive_item(&id, &id, folder)});
                if folder {
                    let files: Vec<Value> = shared
                        .folders
                        .get(&id)
                        .into_iter()
                        .flatten()
                        .map(|(file, name)| onedrive_item(file, name, false))
                        .collect();
                    listed["files"] = json!(files);
                }
                Ok(listed)
            }
            Operation::SharedList => {
                let folder = location["folder"].as_str().unwrap_or_default();
                let visible = |id: &String| {
                    !payload["resolvedClient"].is_null() || !shared.hidden.contains(id)
                };
                let mut files: Vec<Value> = shared
                    .folders
                    .get(folder)
                    .into_iter()
                    .flatten()
                    .filter(|(id, _)| visible(id))
                    .map(|(id, name)| match location["kind"].as_str() {
                        Some("onedrive") => onedrive_item(id, name, false),
                        _ => json!({"id": id, "name": name}),
                    })
                    .collect();
                // Picking lets Nexo open a file, which then comes with its name, or add files
                // to the folder.
                for id in payload["picked"].as_array().into_iter().flatten() {
                    let id = id.as_str().unwrap_or_default().to_owned();
                    shared.closed.retain(|closed| *closed != id);
                    if id == folder || files.iter().any(|file| file["id"] == id.as_str()) {
                        continue;
                    }
                    shared.hidden.retain(|hidden| *hidden != id);
                    let name = shared
                        .folders
                        .values()
                        .flatten()
                        .find(|(each, _)| *each == id);
                    let name = name.map(|(_, name)| name.clone()).unwrap_or_default();
                    files.push(json!({"id": id, "name": name}));
                }
                Ok(json!({"files": files}))
            }
            Operation::SharedDriveSignIn => Ok(
                json!({"session": "g1", "systemBrowser": true, "pick": payload["pick"],
                          "folder": payload["folder"], "provider": payload["provider"],
                          "client": payload["resolvedClient"],
                          "picker": payload["resolvedClient"].is_null()}),
            ),
            Operation::SharedStat => {
                let stamps: serde_json::Map<String, Value> = payload["paths"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|path| {
                        let stamp = shared
                            .files
                            .get(path)
                            .map(|file| json!(format!("s{}", file.2)));
                        (path.to_owned(), stamp.unwrap_or(Value::Null))
                    })
                    .collect();
                Ok(json!({"stamps": stamps}))
            }
            _ => Ok(json!({"key": format!("nexo-team-key-{}", "ab".repeat(32))})),
        }
    }
}
