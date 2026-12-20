//! A collection of another client found where the team keeps its shared collections (the
//! export of Postman in a folder of Google Drive or OneDrive, or any file Nexo imports as a
//! collection): it comes into the workspace and is shared as a new `.nexo-collection` next to
//! it, as sharing writes one (credentials masked, secret values left out, sealed with the
//! team key). The team works on that one from then on; the original file stays as it was.
use super::{drive, new_id, onedrive};
use crate::{Application, operations::Operation};
use nexo_domain::{Document, DocumentKind, Error, Result, WorkspaceId, shared, text};
use serde_json::{Value, json};

/// The team keys of bringing collections in: the one that opens them, and the one those
/// Nexo converts are sealed with.
pub(super) struct Keys {
    /// The key that opens the shared collections: given, or kept for their folder.
    pub opens: Option<String>,
    /// Whether a new key may be made for those converted when there is none: when the person
    /// brings them in, to give it to the team.
    may_make: bool,
    /// The new key made, to show once.
    pub made: Option<String>,
    /// How many collections were converted.
    pub converted: usize,
}

impl Keys {
    pub(super) fn new(opens: Option<String>, may_make: bool) -> Self {
        Self {
            opens,
            may_make,
            made: None,
            converted: 0,
        }
    }

    /// The key a converted collection is sealed with: the one that opens the others, or a
    /// new one, the same for all of them; none in the clear.
    async fn sealing(&mut self, application: &Application) -> Result<Option<String>> {
        if self.opens.is_some() {
            return Ok(self.opens.clone());
        }
        if self.made.is_none() && self.may_make {
            let made = application
                .executor
                .execute(Operation::SharedKeyNew, json!({}))
                .await?;
            self.made = made["key"].as_str().map(String::from);
        }
        Ok(self.made.clone())
    }
}

/// The name of the shared collection Nexo makes next to the file `name`.
pub(super) fn converted_name(name: &str) -> String {
    drive::file_name(shared::file_stem(name))
}

/// Where the shared collection made from the file read at `from` goes: next to it.
fn next_to(from: &Value, read: &Value, name: &str) -> Result<Value> {
    let folder = from["folder"]
        .as_str()
        .or(read["parent"].as_str())
        .filter(|folder| !folder.is_empty());
    let name = converted_name(name);
    match folder {
        Some(folder) if drive::is_drive(from) => {
            Ok(json!({"kind": "drive", "folder": folder, "name": name, "client": from["client"]}))
        }
        Some(folder) if onedrive::is_onedrive(from) => Ok(
            json!({"kind": "onedrive", "drive": read["drive"].as_str().or(from["drive"].as_str()),
                   "folder": folder, "name": name, "client": from["client"]}),
        ),
        None if drive::is_drive(from) || onedrive::is_onedrive(from) => Err(Error::Validation(
            text!("Bring this collection in with the link of its folder, where Nexo shares it"),
        )),
        _ => Err(Error::Validation(text!(
            "This file is not a collection shared by Nexo"
        ))),
    }
}

impl Application {
    /// Brings in the collection of another client read at `from` and shares it next to it,
    /// sealed with `keys`; the collection brought.
    pub(super) async fn convert(
        &self,
        workspace: &WorkspaceId,
        from: &Value,
        read: &Value,
        keys: &mut Keys,
    ) -> Result<String> {
        let value = read["content"]["collection"].clone();
        let file = read["name"].as_str().filter(|name| !name.is_empty());
        let name = value["info"]["name"]
            .as_str()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .or(file.map(shared::file_stem))
            .unwrap_or("Shared collection")
            .to_owned();
        let to = next_to(from, read, file.unwrap_or(&name))?;
        let client = self.resolved_client(&to).await?;
        let there = self
            .executor
            .execute(
                Operation::SharedRead,
                json!({"location": to, "resolvedClient": client}),
            )
            .await?;
        if there["found"] == true {
            let file = to["name"].as_str().unwrap_or_default();
            return Err(Error::Validation(text!(
                "This collection is already shared next to it as {file}: bring that file in",
                file
            )));
        }
        let mut collection = Document {
            id: new_id()?,
            workspace_id: workspace.clone(),
            kind: DocumentKind::Collection,
            name,
            revision: 0,
            updated_at: 0,
            value,
        };
        shared::ensure_ids(&mut collection.value, || uuid::Uuid::new_v4().to_string());
        let collection = self.workspaces.save(collection).await?;
        let key = keys.sealing(self).await?;
        let key_name = match &key {
            Some(key) => Some(
                self.keep_team_key(&collection.name, &collection.id, key)
                    .await?,
            ),
            None => None,
        };
        let state = json!({"collection": collection.id.as_str(), "location": to, "keyName": key_name,
                           "environments": {}, "conflicts": [], "error": null});
        // A refusal of the cloud leaves nothing behind, to try again.
        if let Err(error) = self.publish(workspace, &collection, state, &key).await {
            if let Some(name) = &key_name {
                self.secrets.remove(name).await.ok();
            }
            self.workspaces
                .delete(&collection.id, collection.revision)
                .await
                .ok();
            // Only the link of the folder lets the person pick it, for Nexo to add the file.
            return Err(match error {
                Error::SignIn(_) if from["folder"].is_null() => Error::Validation(text!(
                    "Bring this collection in with the link of its folder, where Nexo shares it"
                )),
                error => error,
            });
        }
        keys.converted += 1;
        Ok(collection.id.as_str().to_owned())
    }
}
