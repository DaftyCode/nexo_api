//! Shared collections in Google Drive (C-02). A link of a file brings that collection; a
//! link of a folder brings each `.nexo-collection` in it and the folder is followed, so that
//! opening the workspace or reloading one of its collections brings those added later (all
//! of them with the person's own Google client; with Nexo's, those picked in Google's file
//! picker). Sharing in a folder creates the file there. The person's own client is kept in
//! the location, its secret in the vault; Nexo's comes with Nexo.
mod folder;

use super::text;
use crate::{Application, operations::Operation};
use nexo_domain::{Error, Result, WorkspaceId, shared};
use serde_json::{Map, Value, json};

const REFUSED: &str = "<>:\"/\\|?*";
/// The vault secret of the person's own Google client, as the interface keeps it.
pub(super) const CLIENT_SECRET: &str = "Google Drive client secret";

pub(super) fn is_drive(location: &Value) -> bool {
    location["kind"] == "drive"
}

/// A folder of Drive, not one of its files.
pub(super) fn is_folder(location: &Value) -> bool {
    is_drive(location) && location["file"].is_null() && location["folder"].is_string()
}

/// The location of the link of Drive a payload gives, with the person's own client.
pub(super) fn location(payload: &Map<String, Value>) -> Result<Option<Value>> {
    let given = text(payload, "drive");
    if given.is_empty() {
        return Ok(None);
    }
    let link = shared::parse_drive_link(&given)?;
    let mut location = json!({"kind": "drive"});
    let field = match link.target {
        shared::DriveTarget::File => "file",
        shared::DriveTarget::Folder => "folder",
    };
    location[field] = json!(link.id);
    if let Some(key) = link.resource_key {
        location["resourceKey"] = json!(key);
    }
    let client = payload.get("client").unwrap_or(&Value::Null);
    if let Some(id) = client["id"]
        .as_str()
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        location["client"] = json!({"id": id, "secretName": client["secretName"]});
    }
    Ok(Some(location))
}

/// The link of a location of Drive, as the person reads it.
pub(super) fn address(location: &Value) -> Option<String> {
    if !is_drive(location) {
        return None;
    }
    Some(match location["file"].as_str() {
        Some(file) => shared::drive_address(shared::DriveTarget::File, file),
        None => shared::drive_address(
            shared::DriveTarget::Folder,
            location["folder"].as_str().unwrap_or_default(),
        ),
    })
}

/// The file a collection is shared as: its name, without what file systems refuse.
pub(super) fn file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|character| !REFUSED.contains(*character) && !character.is_control())
        .collect();
    let clean = clean.trim();
    format!(
        "{}{}",
        if clean.is_empty() {
            "Collection"
        } else {
            clean
        },
        shared::EXTENSION
    )
}

/// Where a collection shared in Drive goes: a new file named after it, in the folder of the
/// link.
pub(super) fn new_file(mut location: Value, name: &str) -> Result<Value> {
    if !is_drive(&location) {
        return Ok(location);
    }
    if !is_folder(&location) {
        return Err(Error::Validation(text!(
            "Share in a folder of Google Drive: paste the link of the folder"
        )));
    }
    location["name"] = json!(file_name(name));
    Ok(location)
}

/// The file Drive created for a shared collection, which its location names from then on.
pub(super) fn created(location: &mut Value, written: &Value) {
    if let (true, Some(file)) = (is_drive(location), written["file"].as_str()) {
        location["file"] = json!(file);
        if let Some(fields) = location.as_object_mut() {
            fields.remove("name");
        }
    }
}

/// Why nothing was found at a location. With Nexo's own client, Drive shows Nexo only the
/// files the person picked: they sign in and pick it.
pub(super) fn not_found(location: &Value, payload: &Map<String, Value>) -> Error {
    if !is_drive(location) {
        return Error::Validation(text!("There is no shared collection at that path"));
    }
    let picked = payload
        .get("picked")
        .and_then(Value::as_array)
        .is_some_and(|picked| !picked.is_empty());
    if location["client"].is_null() && !picked {
        return Error::SignIn(text!(
            "Pick the shared collection in Google Drive to let Nexo open it"
        ));
    }
    Error::Validation(text!(
        "There is no shared collection at that link of Google Drive, or your Google account may not open it"
    ))
}

/// A file of Drive that is no longer there.
pub(super) fn gone() -> Error {
    Error::Validation(text!(
        "The shared collection is no longer in Google Drive: it was deleted or moved to the trash"
    ))
}

/// The ids a payload says were picked in Google's file picker.
fn picked(payload: &Map<String, Value>) -> Vec<String> {
    payload
        .get("picked")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|id| shared::is_drive_id(id))
        .map(String::from)
        .collect()
}

impl Application {
    /// The person's own Google client of a location, its secret from the vault; `null` for
    /// Nexo's own. Only the secret kept for it goes to Google, never another of the vault.
    pub(super) async fn resolved_client(&self, location: &Value) -> Result<Value> {
        if super::onedrive::is_onedrive(location) {
            return Ok(super::onedrive::client(location));
        }
        let client = &location["client"];
        let Some(id) = client["id"].as_str().filter(|_| is_drive(location)) else {
            return Ok(Value::Null);
        };
        let missing = || {
            Error::Validation(text!(
                "The secret of your own Google client is not in the vault: enter it again"
            ))
        };
        let secret = match client["secretName"]
            .as_str()
            .filter(|name| !name.is_empty())
        {
            Some(CLIENT_SECRET) => self
                .secrets
                .resolve(CLIENT_SECRET)
                .await
                .map_err(|_| missing())?,
            Some(_) => return Err(missing()),
            None => String::new(),
        };
        Ok(json!({"id": id, "secret": secret}))
    }

    /// `shared.signin`: the sign-in to Google Drive or OneDrive for a link, or for a
    /// collection already shared there; with Nexo's own Google client, Google's file picker
    /// shows its file or folder.
    pub(super) async fn sign_in_shared(
        &self,
        workspace: &WorkspaceId,
        payload: &Map<String, Value>,
    ) -> Result<Value> {
        let collection = text(payload, "collection");
        let location = if collection.is_empty() {
            match location(payload)? {
                Some(location) => location,
                None => super::onedrive::location(payload)?.ok_or_else(|| {
                    Error::Validation(text!(
                        "Paste the link of a file or a folder of Google Drive (Share → Copy link)"
                    ))
                })?,
            }
        } else {
            self.link_of(workspace, &collection).await?.value["location"].clone()
        };
        if super::onedrive::is_onedrive(&location) {
            return self.sign_in_onedrive(&location, payload).await;
        }
        let folder = is_folder(&location);
        let pick = location[if folder { "folder" } else { "file" }].clone();
        // Picking a folder gives Nexo the folder and none of its files: it is picked only to
        // share in it; to bring in, the person opens it and picks its collections.
        let sharing = payload.get("sharing") == Some(&json!(true));
        self.executor
            .execute(
                Operation::SharedDriveSignIn,
                json!({"resolvedClient": self.resolved_client(&location).await?, "pick": [pick],
                       "folder": folder && sharing, "openBrowser": payload.get("openBrowser") != Some(&json!(false))}),
            )
            .await
    }
}

#[cfg(test)]
mod tests;
