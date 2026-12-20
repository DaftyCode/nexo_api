//! A shared collection in Google Drive (C-02), read and written through the Drive API with
//! the person's token (token.rs), through the egress policy, TLS with aws-lc-rs and without
//! redirects. Its version is the file's `headRevisionId`, which only its content changes:
//! asked with the version Nexo knows, nothing comes down when it is the same. Drive has no
//! conditional write, so the version is checked just before writing and the revision before
//! the one written just after: a teammate's change written in between comes back
//! (`overwritten`) for the application to join, and is never lost. A folder lists its
//! `.nexo-collection` files and the collections of Postman (and those picked in it,
//! picked.rs), and sharing in one creates a file there. A collection of another client comes
//! with its name and folder, where the application shares it.
mod files;
mod google;
mod picked;
mod token;

use crate::{Engine, oauth2_flow};
use google::{Client, Pick};
use nexo_domain::{Error, Result, shared, text};
use serde_json::{Value, json};

/// Bytes of a shared collection read at most.
const MAX_FILE: usize = 64 << 20;
/// Bytes of an answer about files read at most.
const MAX_ANSWER: usize = 4 << 20;

/// Whether a payload's file is in Google Drive.
pub fn is_drive(payload: &Value) -> bool {
    payload["location"]["kind"] == "drive"
}

fn text_of<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_default().trim()
}

/// The id a location names, checked: of its `file` or of its `folder`.
fn id_of<'a>(location: &'a Value, name: &str) -> Result<&'a str> {
    let id = text_of(location, name);
    if shared::is_drive_id(id) {
        Ok(id)
    } else {
        Err(Error::Validation(text!(
            "Paste the link of a file or a folder of Google Drive (Share → Copy link)"
        )))
    }
}

impl Engine {
    /// `shared.read` of a file in Drive, or of the file `name` in a `folder`.
    pub async fn drive_read(&self, payload: &Value) -> Result<Value> {
        let client = Client::of(payload)?;
        let location = &payload["location"];
        let file = match text_of(location, "file") {
            "" => {
                let folder = id_of(location, "folder")?;
                match self
                    .drive_find(&client, folder, text_of(location, "name"))
                    .await?
                {
                    Some(found) => found,
                    None => return Ok(json!({"found": false})),
                }
            }
            _ => id_of(location, "file")?.to_owned(),
        };
        let key = location["resourceKey"].as_str();
        let Some(version) = self.drive_version(&client, &file, key).await? else {
            return Ok(json!({"found": false}));
        };
        let known = payload["known"].as_str().filter(|known| !known.is_empty());
        if known == Some(version.as_str()) {
            return Ok(json!({"found": true, "unchanged": true, "version": version}));
        }
        let bytes = self.drive_media(&client, &file, None, key).await?;
        let mut answer = super::decode(&bytes, payload)?;
        answer["version"] = json!(version);
        answer["file"] = json!(file);
        if answer["converted"] == true {
            let (name, parent) = self.drive_origin(&client, &file, key).await?;
            answer["name"] = json!(name);
            answer["parent"] = json!(parent);
        }
        Ok(answer)
    }

    /// The name of a file and its folder, when Drive tells Nexo: where the shared collection
    /// made from a collection of another client goes.
    async fn drive_origin(
        &self,
        client: &Client,
        file: &str,
        key: Option<&str>,
    ) -> Result<(String, Option<String>)> {
        let url = files::address(
            &format!("/drive/v3/files/{file}"),
            &[("fields", "name,parents")],
        )?;
        let response = self
            .cloud_call(client, &url, |http, _| {
                files::with_key(http.get(url.clone()), file, key)
            })
            .await?;
        let item = files::json_of(response).await?;
        let parent = item["parents"][0].as_str().map(String::from);
        Ok((item["name"].as_str().unwrap_or_default().to_owned(), parent))
    }

    /// `shared.write` in Drive: over the `file` still at version `expected`, or as a new file
    /// `name` in a `folder`.
    pub async fn drive_write(&self, payload: &Value) -> Result<Value> {
        let client = Client::of(payload)?;
        let location = &payload["location"];
        let bytes = super::encode(payload)?;
        let Some(expected) = payload["expected"].as_str() else {
            if !text_of(location, "file").is_empty() {
                return Err(google::gone());
            }
            let folder = id_of(location, "folder")?;
            let name = text_of(location, "name");
            if !shared::is_shared_file(name) {
                return Err(Error::Validation(text!(
                    "A shared collection is a file ending in {value}",
                    value = shared::EXTENSION
                )));
            }
            let (file, version) = self.drive_create(&client, folder, name, bytes).await?;
            return Ok(json!({"version": version, "file": file}));
        };
        let file = id_of(location, "file")?;
        let key = location["resourceKey"].as_str();
        match self.drive_version(&client, file, key).await? {
            None => return Err(google::gone()),
            Some(version) if version != expected => return Err(Error::Conflict),
            Some(_) => {}
        }
        let version = self.drive_update(&client, file, key, bytes).await?;
        let mut answer = json!({"version": version});
        if let Some(between) = self.drive_before(&client, file, &version, key).await?
            && between != expected
        {
            let lost = self.drive_media(&client, file, Some(&between), key).await?;
            answer["overwritten"] = super::decode(&lost, payload)?["content"].clone();
        }
        Ok(answer)
    }

    /// `shared.list`: the shared collections of a folder of Drive, with their versions, and
    /// the files `picked` in it in Google's file picker.
    pub async fn drive_list(&self, payload: &Value) -> Result<Value> {
        let client = Client::of(payload)?;
        let folder = id_of(&payload["location"], "folder")?;
        let mut files = self.drive_files(&client, folder, None).await?;
        self.drive_picked(&client, payload, folder, &mut files)
            .await?;
        Ok(json!({"files": files}))
    }

    /// `shared.drive.signin`: starts the sign-in in the system browser (Google refuses one
    /// in a window of an app). Nexo's own client shows the picker on `pick`.
    pub async fn drive_sign_in(&self, payload: &Value) -> Result<Value> {
        let client = Client::of(payload)?;
        let ids: Vec<String> = payload["pick"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|id| shared::is_drive_id(id))
            .map(String::from)
            .collect();
        let pick = Pick {
            ids: &ids,
            folder: payload["folder"] == true,
        };
        let settings = google::sign_in_settings(&client, &pick);
        let started = self.oauth2_flows.start(settings, "").await?;
        let opened = payload["openBrowser"] != false
            && oauth2_flow::open_browser(started.authorization_url.as_str());
        Ok(json!({
            "session": started.id,
            "authorizationUrl": started.authorization_url.as_str(),
            "mode": started.mode,
            "redirectUri": started.redirect_uri,
            "opened": opened,
            "systemBrowser": true,
            "picker": !client.own,
            "provider": "drive",
        }))
    }
}

#[cfg(test)]
mod tests;
