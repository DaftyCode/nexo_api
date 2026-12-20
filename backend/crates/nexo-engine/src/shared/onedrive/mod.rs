//! A shared collection in OneDrive or SharePoint (C-02), read and written through Microsoft
//! Graph with the person's token (shared/cloud.rs), through the egress policy, TLS with
//! aws-lc-rs and without redirects. The link a person pastes is asked to Graph once
//! (`shared.list`), which says whether it is a file or a folder and gives its ids; from then
//! on the item is reached by them. Its version is its `cTag`, which only its content changes:
//! asked with the version Nexo knows, nothing comes down when it is the same. A write goes
//! only over the `eTag` read just before (`If-Match`), so a teammate's change written in
//! between is a conflict the application joins, never lost. A folder lists its
//! `.nexo-collection` files and the collections of Postman, and sharing in one creates a file
//! there. A collection of another client comes with its name and folder, where the
//! application shares it.
mod graph;
mod items;

use super::cloud::CloudClient;
use crate::{Engine, oauth2_flow};
use graph::Client;
use items::{Item, Place};
use nexo_domain::{Error, Result, shared, text};
use serde_json::{Map, Value, json};

/// Bytes of a shared collection read at most.
const MAX_FILE: usize = 64 << 20;
/// Bytes of an answer about items read at most.
const MAX_ANSWER: usize = 4 << 20;

/// Whether a payload's file is in OneDrive or SharePoint.
pub fn is_onedrive(payload: &Value) -> bool {
    payload["location"]["kind"] == "onedrive"
}

impl CloudClient for Client {
    fn token_name(&self) -> String {
        Client::token_name(self)
    }
    fn refresh_settings(&self) -> Map<String, Value> {
        Client::refresh_settings(self)
    }
    fn sign_in_again(&self) -> Error {
        graph::sign_in_again()
    }
}

fn text_of<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_default().trim()
}

/// An id a location names, checked.
fn id_of<'a>(location: &'a Value, name: &str) -> Result<&'a str> {
    let id = text_of(location, name);
    if shared::is_onedrive_id(id) {
        Ok(id)
    } else {
        Err(Error::Validation(text!(
            "Paste the link of a file or a folder of OneDrive or SharePoint (Share → Copy link)"
        )))
    }
}

impl Engine {
    /// The item a location names: its `link`, or its `drive` and `file` or `folder`.
    async fn onedrive_at(&self, client: &Client, location: &Value) -> Result<Option<Item>> {
        let link = text_of(location, "link");
        if !link.is_empty() {
            let link = shared::parse_onedrive_link(link)?;
            return self.onedrive_item(client, &Place::Link(&link.url)).await;
        }
        let field = if text_of(location, "file").is_empty() {
            "folder"
        } else {
            "file"
        };
        let (drive, id) = (id_of(location, "drive")?, id_of(location, field)?);
        self.onedrive_item(client, &Place::Item { drive, id }).await
    }

    /// The file a location names, or the file `name` of its folder.
    async fn onedrive_file(&self, client: &Client, location: &Value) -> Result<Option<Item>> {
        let Some(item) = self.onedrive_at(client, location).await? else {
            return Ok(None);
        };
        if !item.folder {
            return Ok(Some(item));
        }
        let name = text_of(location, "name");
        Ok(self
            .onedrive_children(client, &item)
            .await?
            .into_iter()
            .find(|child| child.name == name))
    }

    /// `shared.read` of a file in OneDrive, or of the file `name` in a `folder`.
    pub async fn onedrive_read(&self, payload: &Value) -> Result<Value> {
        let client = Client::of(payload)?;
        let Some(item) = self.onedrive_file(&client, &payload["location"]).await? else {
            return Ok(json!({"found": false}));
        };
        let known = payload["known"].as_str().filter(|known| !known.is_empty());
        if known == Some(item.version.as_str()) {
            return Ok(json!({"found": true, "unchanged": true, "version": item.version}));
        }
        let bytes = self.onedrive_content(&client, &item).await?;
        let mut answer = super::decode(&bytes, payload)?;
        answer["version"] = json!(item.version);
        answer["file"] = json!(item.id);
        answer["drive"] = json!(item.drive);
        // A collection of another client is shared next to it.
        if answer["converted"] == true {
            answer["name"] = json!(item.name);
            answer["parent"] = json!(item.parent);
        }
        Ok(answer)
    }

    /// `shared.write` in OneDrive: over the `file` still at version `expected`, or as a new
    /// file `name` in a `folder`.
    pub async fn onedrive_write(&self, payload: &Value) -> Result<Value> {
        let client = Client::of(payload)?;
        let location = &payload["location"];
        let bytes = super::encode(payload)?;
        let Some(expected) = payload["expected"].as_str() else {
            if !text_of(location, "file").is_empty() {
                return Err(graph::gone());
            }
            let name = text_of(location, "name");
            if !shared::is_shared_file(name) {
                return Err(Error::Validation(text!(
                    "A shared collection is a file ending in {value}",
                    value = shared::EXTENSION
                )));
            }
            let drive = id_of(location, "drive")?;
            let folder = id_of(location, "folder")?;
            let item = self
                .onedrive_create(&client, (drive, folder), name, bytes)
                .await?;
            return Ok(
                json!({"version": item.version, "file": item.id, "drive": item.drive,
                             "address": item.address}),
            );
        };
        let Some(item) = self.onedrive_at(&client, location).await? else {
            return Err(graph::gone());
        };
        if item.version != expected {
            return Err(Error::Conflict);
        }
        let written = self.onedrive_replace(&client, &item, bytes).await?;
        Ok(json!({"version": written.version}))
    }

    /// `shared.list`: what a pasted `link` names (a file, or a folder with its shared
    /// collections), or the shared collections of a folder already known.
    pub async fn onedrive_list(&self, payload: &Value) -> Result<Value> {
        let client = Client::of(payload)?;
        let Some(item) = self.onedrive_at(&client, &payload["location"]).await? else {
            return Err(Error::Validation(text!(
                "There is no file or folder at that link of OneDrive, or your Microsoft account may not open it"
            )));
        };
        let mut answer = json!({"item": item.answer()});
        if item.folder {
            let files: Vec<Value> = self
                .onedrive_children(&client, &item)
                .await?
                .iter()
                .map(Item::answer)
                .collect();
            answer["files"] = json!(files);
        }
        Ok(answer)
    }

    /// `shared.drive.signin` for OneDrive: starts the sign-in in the system browser.
    pub async fn onedrive_sign_in(&self, payload: &Value) -> Result<Value> {
        let client = Client::of(payload)?;
        let started = self
            .oauth2_flows
            .start(graph::sign_in_settings(&client), "")
            .await?;
        let opened = payload["openBrowser"] != false
            && oauth2_flow::open_browser(started.authorization_url.as_str());
        Ok(json!({
            "session": started.id,
            "authorizationUrl": started.authorization_url.as_str(),
            "mode": started.mode,
            "redirectUri": started.redirect_uri,
            "opened": opened,
            "systemBrowser": true,
            "picker": false,
            "provider": "onedrive",
        }))
    }
}

#[cfg(test)]
mod tests;
