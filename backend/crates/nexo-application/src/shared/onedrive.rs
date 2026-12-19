//! Shared collections in OneDrive and SharePoint (C-02). The link a person pastes is asked
//! to Graph once (`shared.list` of the engine), which says whether it is a file or a folder
//! and gives its ids; the location keeps those ids and the address Graph gives, so the same
//! file is the same collection whatever link named it. A folder brings each `.nexo-collection`
//! in it and is followed, like a folder of Google Drive; sharing in a folder creates the file
//! there. The person's own Microsoft client (registered in their organization) is kept in the
//! location: a public client has no secret.
use super::text;
use crate::{Application, operations::Operation};
use nexo_domain::{Error, Result, shared};
use serde_json::{Map, Value, json};

pub(super) fn is_onedrive(location: &Value) -> bool {
    location["kind"] == "onedrive"
}

/// A folder of OneDrive, not one of its files.
pub(super) fn is_folder(location: &Value) -> bool {
    is_onedrive(location) && location["file"].is_null() && location["folder"].is_string()
}

/// The location of the link of OneDrive a payload gives (asked to Graph before it is used),
/// with the person's own client.
pub(super) fn location(payload: &Map<String, Value>) -> Result<Option<Value>> {
    let given = text(payload, "onedrive");
    if given.is_empty() {
        return Ok(None);
    }
    let link = shared::parse_onedrive_link(&given)?;
    let mut location = json!({"kind": "onedrive", "link": link.url});
    let client = payload.get("client").unwrap_or(&Value::Null);
    if let Some(id) = client["id"]
        .as_str()
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        let tenant = client["tenant"].as_str().map(str::trim).unwrap_or_default();
        location["client"] = json!({"id": id, "tenant": tenant});
    }
    Ok(Some(location))
}

/// The address of a location of OneDrive, as the person opens it.
pub(super) fn address(location: &Value) -> Option<String> {
    if !is_onedrive(location) {
        return None;
    }
    location["address"]
        .as_str()
        .or(location["link"].as_str())
        .map(String::from)
}

/// The person's own client of a location, or `null` for Nexo's own.
pub(super) fn client(location: &Value) -> Value {
    match location["client"]["id"].as_str() {
        Some(id) if !id.is_empty() => json!({"id": id, "tenant": location["client"]["tenant"]}),
        _ => Value::Null,
    }
}

/// Where a collection shared in OneDrive goes: a new file `name` in the folder of the link.
pub(super) fn new_file(mut location: Value, name: String) -> Result<Value> {
    if !is_onedrive(&location) {
        return Ok(location);
    }
    if !is_folder(&location) {
        return Err(Error::Validation(text!(
            "Share in a folder of OneDrive: paste the link of the folder"
        )));
    }
    location["name"] = json!(name);
    Ok(location)
}

/// The file Graph created for a shared collection, which its location names from then on.
pub(super) fn created(location: &mut Value, written: &Value) {
    if let (true, Some(file)) = (is_onedrive(location), written["file"].as_str()) {
        location["file"] = json!(file);
        location["address"] = written["address"].clone();
        if let Some(fields) = location.as_object_mut() {
            fields.remove("name");
        }
    }
}

/// Why nothing was found at a location of OneDrive.
pub(super) fn not_found() -> Error {
    Error::Validation(text!(
        "There is no shared collection at that link of OneDrive, or your Microsoft account may not open it"
    ))
}

/// A file of OneDrive that is no longer there.
pub(super) fn gone() -> Error {
    Error::Validation(text!(
        "The shared collection is no longer in OneDrive: it was deleted or moved to the recycle bin"
    ))
}

/// The location of a file found in a followed folder of OneDrive.
pub(super) fn in_folder(folder: &Value, file: &Value) -> Value {
    json!({"kind": "onedrive", "drive": file["drive"], "file": file["id"],
           "folder": folder["folder"], "address": file["address"], "client": folder["client"]})
}

impl Application {
    /// What a pasted link of OneDrive names, asked to Graph: the location of that file or
    /// folder by its ids. Any other location is already what it names.
    pub(super) async fn resolve_cloud(&self, mut location: Value) -> Result<Value> {
        if !is_onedrive(&location) || location["link"].is_null() {
            return Ok(location);
        }
        let listed = self
            .executor
            .execute(
                Operation::SharedList,
                json!({"location": location, "resolvedClient": client(&location)}),
            )
            .await?;
        let item = &listed["item"];
        let field = if item["folder"] == true {
            "folder"
        } else {
            "file"
        };
        location[field] = item["id"].clone();
        location["drive"] = item["drive"].clone();
        location["address"] = item["address"].clone();
        if let Some(fields) = location.as_object_mut() {
            fields.remove("link");
        }
        Ok(location)
    }

    /// `shared.signin` for OneDrive: the sign-in for a link, or for a collection already
    /// shared there.
    pub(super) async fn sign_in_onedrive(
        &self,
        location: &Value,
        payload: &Map<String, Value>,
    ) -> Result<Value> {
        self.executor
            .execute(
                Operation::SharedDriveSignIn,
                json!({"resolvedClient": client(location), "pick": [], "provider": "onedrive",
                       "openBrowser": payload.get("openBrowser") != Some(&json!(false))}),
            )
            .await
    }
}
