//! Joining a teammate's version of a shared collection with this Nexo's: element by element
//! from the version both started from (`shared::merge`), this Nexo's collection and
//! environments taking the joined ones with its own credentials and secret values, and what
//! both changed differently left for the person to choose.
use super::content::{element, merge_environments, restore, restore_rows};
use crate::Application;
use nexo_domain::{Document, DocumentId, DocumentKind, Result, WorkspaceId, shared};
use serde_json::{Value, json};

impl Application {
    /// Joins `theirs` with `ours`, both from `base`, into this Nexo's collection `id` and
    /// its environments; whether they changed, and the joined content.
    pub(super) async fn join(
        &self,
        state: &mut Value,
        id: &DocumentId,
        base: &Value,
        ours: &Value,
        theirs: &Value,
    ) -> Result<(bool, Value)> {
        let collection = self.workspaces.document(id).await?;
        let merged = shared::merge(
            &base["collection"],
            &ours["collection"],
            &theirs["collection"],
        );
        let environments = merge_environments(
            &base["environments"],
            &ours["environments"],
            &theirs["environments"],
        );
        let mut changed = false;
        let local = restore(&merged.value, &collection.value);
        if local != collection.value {
            self.workspaces
                .save(Document {
                    value: local,
                    ..collection.clone()
                })
                .await?;
            changed = true;
        }
        changed |= self
            .apply_environments(&collection.workspace_id, state, &environments)
            .await?;
        let mut conflicts = state["conflicts"].as_array().cloned().unwrap_or_default();
        for conflict in merged.conflicts {
            // What this Nexo had, credentials included, to put back if the person keeps it.
            let mine = element(&collection.value, &conflict.id).unwrap_or(conflict.mine);
            conflicts.retain(|kept| kept["id"] != conflict.id.as_str());
            conflicts.push(json!({"id": conflict.id, "name": conflict.name, "mine": mine, "theirs": conflict.theirs}));
        }
        state["conflicts"] = Value::Array(conflicts);
        Ok((
            changed,
            json!({"collection": merged.value, "environments": environments}),
        ))
    }

    /// The environments of the file in this Nexo: each one's secret values kept, and those a
    /// teammate added created.
    pub(super) async fn apply_environments(
        &self,
        workspace: &WorkspaceId,
        state: &mut Value,
        joined: &Value,
    ) -> Result<bool> {
        let mut changed = false;
        for env in joined.as_array().into_iter().flatten() {
            let file_id = env["id"].as_str().unwrap_or_default().to_owned();
            let local = state["environments"][&file_id]
                .as_str()
                .and_then(|id| DocumentId::parse(id).ok());
            match local {
                Some(id) => {
                    let Ok(mut document) = self.workspaces.document(&id).await else {
                        continue;
                    };
                    let values = restore_rows(&env["values"], &document.value["values"]);
                    if values != document.value["values"] {
                        document.value["values"] = values;
                        self.workspaces.save(document).await?;
                        changed = true;
                    }
                }
                None => {
                    let id = DocumentId::parse(uuid::Uuid::new_v4().to_string())?;
                    let name = env["name"]
                        .as_str()
                        .unwrap_or("Shared environment")
                        .to_owned();
                    let value = json!({"name": name, "values": env["values"]});
                    let document = Document {
                        id: id.clone(),
                        workspace_id: workspace.clone(),
                        kind: DocumentKind::Environment,
                        name,
                        revision: 0,
                        updated_at: 0,
                        value,
                    };
                    self.workspaces.save(document).await?;
                    state["environments"][&file_id] = json!(id.as_str());
                    changed = true;
                }
            }
        }
        Ok(changed)
    }
}
