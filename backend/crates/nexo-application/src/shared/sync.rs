//! Keeping a shared collection and its file in step (C-01). What this Nexo shares is the
//! collection as a Git export shares it (credentials masked, settings of this computer left
//! out) and the environments chosen without their secret values. When nobody else wrote
//! since the last sync, this Nexo's changes are written; when someone did, both are joined
//! element by element (`shared::merge`), this Nexo keeps the joined collection with its own
//! credentials, and the file gets it, written only if it is still the version read.
use super::{
    content::{locked, now, shared_rows},
    drive, onedrive,
};
use crate::{Application, mcp, operations::Operation};
use nexo_domain::{Document, DocumentId, Error, Result, text};
use serde_json::{Value, json};

impl Application {
    /// What this Nexo shares of a link: the collection and the environments chosen.
    pub(super) async fn shared_content(
        &self,
        link: &Value,
        collection: &Document,
    ) -> Result<Value> {
        let mut environments = Vec::new();
        for (file_id, local) in link["environments"].as_object().into_iter().flatten() {
            let Ok(id) = DocumentId::parse(local.as_str().unwrap_or_default()) else {
                continue;
            };
            if let Ok(env) = self.workspaces.document(&id).await {
                environments.push(json!({"id": file_id, "name": env.name, "values": shared_rows(&env.value["values"])}));
            }
        }
        Ok(json!({"collection": mcp::shareable(&collection.value), "environments": environments}))
    }

    /// The team key of a link, from the vault.
    pub(super) async fn team_key(&self, link: &Value) -> Result<Option<String>> {
        let Some(name) = link["keyName"].as_str() else {
            return Ok(None);
        };
        self.secrets.resolve(name).await.map(Some).map_err(|_| {
            Error::Validation(text!("The team key {name} is not in the vault: bring the collection in again with its key", name))
        })
    }

    /// The credential of a server, from the vault, as the engine uses it.
    pub(super) async fn resolved_auth(&self, location: &Value) -> Result<Option<Value>> {
        let auth = &location["auth"];
        let Some(name) = auth["secretName"].as_str() else {
            return Ok(None);
        };
        let secret = self.secrets.resolve(name).await.map_err(|_| {
            Error::Validation(text!(
                "The credential {name} of the shared collection is not in the vault",
                name
            ))
        })?;
        Ok(Some(match auth["scheme"].as_str() {
            Some("bearer") => json!({"scheme": "bearer", "token": secret}),
            _ => json!({"scheme": "basic", "user": auth["user"], "password": secret}),
        }))
    }

    pub(super) async fn write_shared(
        &self,
        link: &Value,
        content: &Value,
        key: &Option<String>,
        expected: Option<&str>,
    ) -> Result<Value> {
        let auth = self.resolved_auth(&link["location"]).await?;
        let client = self.resolved_client(&link["location"]).await?;
        let mut payload = json!({"location": link["location"], "content": content,
                                 "resolvedAuth": auth, "resolvedClient": client});
        if let Some(key) = key {
            payload["resolvedKey"] = json!(key);
        }
        if let Some(expected) = expected {
            payload["expected"] = json!(expected);
        }
        self.executor.execute(Operation::SharedWrite, payload).await
    }

    /// Brings the file and this Nexo's collection in step, once more when someone wrote in
    /// between; says whether this Nexo's collection or environments changed. With `join`
    /// off (after a save) only this Nexo's change is written: a file someone else changed
    /// waits for the next poll, which joins both and tells the interface, so that what it
    /// shows moves along with what the collection has.
    pub(super) async fn sync_link(&self, link: &Document, join: bool) -> Result<bool> {
        let _one_at_a_time = self.shared_sync.lock().await;
        match self.sync_once(link, join).await {
            Err(Error::Conflict) => {
                self.sync_once(&self.workspaces.document(&link.id).await?, join)
                    .await
            }
            other => other,
        }
    }

    async fn sync_once(&self, link: &Document, join: bool) -> Result<bool> {
        let mut state = link.value.clone();
        let id = DocumentId::parse(state["collection"].as_str().unwrap_or_default())?;
        let collection = self.workspaces.document(&id).await?;
        let key = self.team_key(&state).await?;
        // A server or Drive is asked with the version this Nexo knows: unchanged, it sends
        // nothing.
        let auth = self.resolved_auth(&state["location"]).await?;
        let client = self.resolved_client(&state["location"]).await?;
        let read = self
            .executor
            .execute(
                Operation::SharedRead,
                json!({"location": state["location"], "resolvedKey": key, "resolvedAuth": auth,
                       "resolvedClient": client, "known": state["version"]}),
            )
            .await?;
        if read["locked"] == true {
            return Err(locked());
        }
        // A file of Drive or OneDrive is not made again where it was: its link would no
        // longer name it.
        if read["found"] != true && drive::is_drive(&state["location"]) {
            return Err(drive::gone());
        }
        if read["found"] != true && onedrive::is_onedrive(&state["location"]) {
            return Err(onedrive::gone());
        }
        if !join && read["found"] == true && read["version"] != state["version"] {
            // Someone else wrote: the next poll joins both.
            state["stamp"] = Value::Null;
            self.workspaces
                .save(Document {
                    value: state,
                    ..link.clone()
                })
                .await?;
            return Ok(false);
        }
        let ours = self.shared_content(&state, &collection).await?;
        let mut changed = false;
        let mut written = read.clone();
        // What the file had when this Nexo wrote over it.
        let mut written_over = state["base"].clone();
        if read["found"] != true || read["version"] == state["version"] {
            if read["found"] != true || ours != state["base"] {
                written = self
                    .write_shared(&state, &ours, &key, read["version"].as_str())
                    .await?;
                state["base"] = ours;
            }
        } else {
            let theirs = &read["content"];
            let base = state["base"].clone();
            let (moved, joined) = self.join(&mut state, &id, &base, &ours, theirs).await?;
            changed |= moved;
            if joined != *theirs {
                written = self
                    .write_shared(&state, &joined, &key, read["version"].as_str())
                    .await?;
            }
            written_over = theirs.clone();
            state["base"] = joined;
        }
        // Drive writes without a condition: a teammate's version written just before this
        // one comes back, and is joined and written too.
        for _ in 0..3 {
            let Some(lost) = written
                .get("overwritten")
                .filter(|lost| lost.is_object())
                .cloned()
            else {
                break;
            };
            let ours = state["base"].clone();
            let (moved, joined) = self
                .join(&mut state, &id, &written_over, &ours, &lost)
                .await?;
            changed |= moved;
            let version = written["version"].clone();
            written = if joined == ours {
                json!({"version": version})
            } else {
                self.write_shared(&state, &joined, &key, version.as_str())
                    .await?
            };
            written_over = ours;
            state["base"] = joined;
        }
        state["version"] = written["version"].clone();
        state["stamp"] = super::share::stamp(&written);
        state["error"] = Value::Null;
        state["errorText"] = Value::Null;
        state["signIn"] = Value::Null;
        state["synced"] = json!(now());
        self.workspaces
            .save(Document {
                value: state,
                ..link.clone()
            })
            .await?;
        Ok(changed)
    }
}
