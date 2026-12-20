//! Sharing a collection: a new file (in a folder, on a server or in a folder of Google
//! Drive), sealed with a new team key unless the person turns it off.
use super::{drive, location, new_id, onedrive, text};
use crate::{Application, operations::Operation};
use nexo_domain::{Document, DocumentId, DocumentKind, Error, Result, WorkspaceId, shared};
use serde_json::{Map, Value, json};

/// The credential a payload gives to reach a server, as the engine uses it.
pub(super) fn given_auth(payload: &Map<String, Value>) -> Option<Value> {
    let credential = payload.get("credential")?.as_object()?;
    let text = |name: &str| {
        credential
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    match text("scheme") {
        "basic" => {
            Some(json!({"scheme": "basic", "user": text("user"), "password": text("secret")}))
        }
        "bearer" => Some(json!({"scheme": "bearer", "token": text("secret")})),
        _ => None,
    }
}

/// What tells a later look that nothing changed: the stamp of a file in a folder, the
/// version of one on a server.
pub(super) fn stamp(answer: &Value) -> Value {
    match &answer["stamp"] {
        Value::Null => answer["version"].clone(),
        stamp => stamp.clone(),
    }
}

impl Application {
    /// Keeps the credential of a server in the vault; the location keeps only its name.
    pub(super) async fn keep_credential(
        &self,
        location: &mut Value,
        payload: &Map<String, Value>,
        name: &str,
        id: &DocumentId,
    ) -> Result<()> {
        let Some(auth) = given_auth(payload).filter(|_| location["kind"] == "url") else {
            return Ok(());
        };
        let short: String = id.as_str().chars().take(4).collect();
        let secret = format!("shared: {} ({short})", name.replace(['{', '}'], ""));
        let value = auth["password"]
            .as_str()
            .or(auth["token"].as_str())
            .unwrap_or_default();
        self.secrets.put(&secret, Some(value), None).await?;
        location["auth"] =
            json!({"scheme": auth["scheme"], "user": auth["user"], "secretName": secret});
        Ok(())
    }

    /// Keeps the team key in the vault under a name that says what it opens.
    pub(super) async fn keep_team_key(
        &self,
        name: &str,
        id: &DocumentId,
        key: &str,
    ) -> Result<String> {
        let short: String = id.as_str().chars().take(4).collect();
        let secret = format!("team: {} ({short})", name.replace(['{', '}'], ""));
        self.secrets.put(&secret, Some(key), None).await?;
        Ok(secret)
    }

    pub(super) async fn save_link(
        &self,
        workspace: &WorkspaceId,
        name: &str,
        state: Value,
    ) -> Result<()> {
        let link = Document {
            id: new_id()?,
            workspace_id: workspace.clone(),
            kind: DocumentKind::SharedLink,
            name: name.into(),
            revision: 0,
            updated_at: 0,
            value: state,
        };
        self.workspaces.save(link).await.map(|_| ())
    }

    /// `shared.share`: writes a collection, and the environments chosen, to a new file.
    pub(super) async fn share_collection(
        &self,
        workspace: &WorkspaceId,
        payload: &Map<String, Value>,
    ) -> Result<Value> {
        let id = DocumentId::parse(text(payload, "collection"))?;
        let mut collection = self.workspaces.document(&id).await?;
        if &collection.workspace_id != workspace || collection.kind != DocumentKind::Collection {
            return Err(Error::NotFound);
        }
        if self.link_of(workspace, id.as_str()).await.is_ok() {
            return Err(Error::Validation(nexo_domain::text!(
                "This collection is already shared"
            )));
        }
        let where_to = self.resolve_cloud(location(payload)?).await?;
        let where_to = drive::new_file(where_to, &collection.name)?;
        let mut where_to = onedrive::new_file(where_to, drive::file_name(&collection.name))?;
        let given = given_auth(payload);
        let client = self.resolved_client(&where_to).await?;
        if self
            .executor
            .execute(
                Operation::SharedRead,
                json!({"location": where_to, "resolvedAuth": given, "resolvedClient": client}),
            )
            .await?["found"]
            == true
        {
            return Err(Error::Validation(nexo_domain::text!(
                "A shared collection is already there: bring it in with Import → From a shared location"
            )));
        }
        if shared::ensure_ids(&mut collection.value, || uuid::Uuid::new_v4().to_string()) {
            collection = self.workspaces.save(collection).await?;
        }
        let mut environments = Map::new();
        for env in payload
            .get("environments")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let document = self.workspaces.document(&DocumentId::parse(env)?).await?;
            if &document.workspace_id == workspace && document.kind == DocumentKind::Environment {
                environments.insert(env.into(), json!(env));
            }
        }
        let key = match payload.get("encrypt") {
            Some(Value::Bool(false)) => None,
            _ => Some(
                self.executor
                    .execute(Operation::SharedKeyNew, json!({}))
                    .await?["key"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            ),
        };
        let key_name = match &key {
            Some(key) => Some(self.keep_team_key(&collection.name, &id, key).await?),
            None => None,
        };
        self.keep_credential(&mut where_to, payload, &collection.name, &id)
            .await?;
        let state = json!({"collection": id.as_str(), "location": where_to, "keyName": key_name, "environments": environments, "conflicts": [], "error": null});
        self.publish(workspace, &collection, state, &key).await?;
        Ok(json!({"collection": id.as_str(), "key": key}))
    }

    /// Writes the collection of a new link (`state`) to a new file, sealed with `key`, and
    /// keeps the link with what was written, from which later changes are joined.
    pub(super) async fn publish(
        &self,
        workspace: &WorkspaceId,
        collection: &Document,
        mut state: Value,
        key: &Option<String>,
    ) -> Result<()> {
        let content = self.shared_content(&state, collection).await?;
        let written = self.write_shared(&state, &content, key, None).await?;
        drive::created(&mut state["location"], &written);
        onedrive::created(&mut state["location"], &written);
        state["version"] = written["version"].clone();
        state["stamp"] = stamp(&written);
        state["base"] = content;
        self.save_link(workspace, &collection.name, state).await
    }
}
