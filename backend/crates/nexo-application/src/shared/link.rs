//! Bringing a shared collection into a workspace (from a folder, a server, Google Drive or
//! OneDrive, and every collection of a folder of either), and keeping one side of what both
//! people changed.
use super::{
    content::locked, convert::Keys, drive, location, new_id, onedrive, place, share::given_auth,
    text,
};
use crate::{Application, operations::Operation};
use nexo_domain::{Document, DocumentId, DocumentKind, Error, Result, WorkspaceId, shared};
use serde_json::{Map, Value, json};

/// Puts `content` in the element `id` of a collection (the collection itself for `""`),
/// keeping its items.
fn replace(collection: &mut Value, id: &str, content: &Value) -> bool {
    fn put(target: &mut Value, content: &Value) {
        let items = target.get("item").cloned();
        *target = content.clone();
        if let (Some(items), Value::Object(fields)) = (items, target) {
            fields.insert("item".into(), items);
        }
    }
    fn find(items: &mut Value, id: &str, content: &Value) -> bool {
        items.as_array_mut().into_iter().flatten().any(|item| {
            if item["id"].as_str() == Some(id) {
                put(item, content);
                true
            } else {
                find(&mut item["item"], id, content)
            }
        })
    }
    if id.is_empty() {
        put(collection, content);
        return true;
    }
    find(&mut collection["item"], id, content)
}

/// The team key a payload gives, checked.
pub(super) fn given_key(payload: &Map<String, Value>) -> Result<Option<String>> {
    let key = Some(text(payload, "key")).filter(|key| !key.is_empty());
    if let Some(key) = &key {
        shared::parse_key(key)?;
    }
    Ok(key)
}

impl Application {
    /// `shared.link`: brings the shared collection at a path, a URL or a link of Google
    /// Drive or OneDrive into the workspace; every one of a folder of either.
    pub(super) async fn link_shared(
        &self,
        workspace: &WorkspaceId,
        payload: &Map<String, Value>,
    ) -> Result<Value> {
        self.require_workspace(workspace).await?;
        let where_from = self.resolve_cloud(location(payload)?).await?;
        if drive::is_folder(&where_from) || onedrive::is_folder(&where_from) {
            return self.link_drive_folder(workspace, payload, where_from).await;
        }
        let wanted = place(&where_from);
        if self
            .links(workspace)
            .await?
            .iter()
            .any(|link| place(&link.value["location"]) == wanted)
        {
            return Err(Error::Validation(nexo_domain::text!(
                "This shared collection is already in this workspace"
            )));
        }
        let mut keys = Keys::new(given_key(payload)?, true);
        let collection = self
            .link_one(workspace, payload, where_from, &mut keys)
            .await?;
        Ok(json!({"collection": collection, "key": keys.made, "converted": keys.converted}))
    }

    /// Reads the shared collection at `where_from` and keeps it in the workspace, with its
    /// team key and the credential of its server in the vault. A collection of another
    /// client is shared next to it, sealed with `keys`.
    pub(super) async fn link_one(
        &self,
        workspace: &WorkspaceId,
        payload: &Map<String, Value>,
        mut where_from: Value,
        keys: &mut Keys,
    ) -> Result<String> {
        let key = &keys.opens;
        let read = self
            .executor
            .execute(
                Operation::SharedRead,
                json!({"location": where_from, "resolvedKey": key, "resolvedAuth": given_auth(payload),
                       "resolvedClient": self.resolved_client(&where_from).await?}),
            )
            .await?;
        if read["found"] != true {
            return Err(if onedrive::is_onedrive(&where_from) {
                onedrive::not_found()
            } else {
                drive::not_found(&where_from, payload)
            });
        }
        if read["locked"] == true {
            return Err(locked());
        }
        if read["converted"] == true {
            return self.convert(workspace, &where_from, &read, keys).await;
        }
        let key = &keys.opens;
        let content = read["content"].clone();
        let id = new_id()?;
        let name = content["collection"]["info"]["name"]
            .as_str()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or("Shared collection")
            .to_owned();
        let collection = Document {
            id: id.clone(),
            workspace_id: workspace.clone(),
            kind: DocumentKind::Collection,
            name: name.clone(),
            revision: 0,
            updated_at: 0,
            value: content["collection"].clone(),
        };
        self.workspaces.save(collection).await?;
        let key_name = match key {
            Some(key) => Some(self.keep_team_key(&name, &id, key).await?),
            None => None,
        };
        self.keep_credential(&mut where_from, payload, &name, &id)
            .await?;
        let mut state = json!({"collection": id.as_str(), "location": where_from, "keyName": key_name, "environments": {}, "conflicts": [], "error": null,
                               "version": read["version"], "stamp": super::share::stamp(&read), "base": content});
        let mut sync_state = state.clone();
        self.apply_environments(workspace, &mut sync_state, &content["environments"])
            .await?;
        state["environments"] = sync_state["environments"].clone();
        self.save_link(workspace, &name, state).await?;
        Ok(id.as_str().to_owned())
    }

    /// `shared.resolve`: keeps theirs, as the collection already has, or puts back mine.
    pub(super) async fn resolve_shared(
        &self,
        workspace: &WorkspaceId,
        payload: &Map<String, Value>,
    ) -> Result<Value> {
        let mut link = self
            .link_of(workspace, &text(payload, "collection"))
            .await?;
        let id = text(payload, "id");
        let mut conflicts = link.value["conflicts"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let at = conflicts
            .iter()
            .position(|conflict| conflict["id"] == id.as_str())
            .ok_or(Error::NotFound)?;
        let conflict = conflicts.remove(at);
        link.value["conflicts"] = Value::Array(conflicts);
        self.workspaces.save(link.clone()).await?;
        if text(payload, "keep") == "mine" {
            let mut collection = self
                .workspaces
                .document(&DocumentId::parse(
                    link.value["collection"].as_str().unwrap_or_default(),
                )?)
                .await?;
            if replace(&mut collection.value, &id, &conflict["mine"]) {
                self.save_document(collection).await?;
            }
        }
        self.shared_status(workspace).await
    }
}
