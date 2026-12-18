//! A folder of Drive followed by a workspace: each shared collection in it is brought, and
//! those added later when the workspace opens or one of them is reloaded. A collection that
//! stops being shared is not brought again; the folder stops being followed with the last.
use super::{super::link::given_key, super::place, picked, text};
use crate::{Application, operations::Operation};
use nexo_domain::{Document, DocumentKind, Error, Result, WorkspaceId};
use serde_json::{Map, Value, json};

impl Application {
    /// The followed folders of Drive of a workspace.
    pub(in crate::shared) async fn drive_folders(
        &self,
        workspace: &WorkspaceId,
    ) -> Result<Vec<Document>> {
        Ok(self
            .workspaces
            .documents(workspace, Some(DocumentKind::SharedLink))
            .await?
            .into_iter()
            .filter(|document| document.value["folder"].is_object())
            .collect())
    }

    /// `shared.link` of a folder of Drive: brings each shared collection in it (those
    /// picked too, with Nexo's own client) and follows the folder.
    pub(in crate::shared) async fn link_drive_folder(
        &self,
        workspace: &WorkspaceId,
        payload: &Map<String, Value>,
        folder: Value,
    ) -> Result<Value> {
        let own = !folder["client"].is_null();
        let picked = picked(payload);
        if !own && picked.is_empty() {
            return Err(Error::SignIn(text!(
                "Pick the shared collections of the folder in Google Drive (select them all) to let Nexo open them"
            )));
        }
        let key = given_key(payload)?;
        let id = folder["folder"].as_str().unwrap_or_default().to_owned();
        // A folder already followed keeps what it ignores; its client is the one given now.
        let mut followed = match self
            .drive_folders(workspace)
            .await?
            .into_iter()
            .find(|document| document.value["folder"]["folder"] == id.as_str())
        {
            Some(followed) => followed,
            None => Document {
                id: super::super::new_id()?,
                workspace_id: workspace.clone(),
                kind: DocumentKind::SharedLink,
                name: "Google Drive folder".into(),
                revision: 0,
                updated_at: 0,
                value: json!({"keyName": null, "ignored": []}),
            },
        };
        followed.value["folder"] = folder;
        let team_key = match &key {
            Some(key) => Some(key.clone()),
            None => self.team_key(&followed.value).await?,
        };
        let (brought, skipped, listed) = self
            .bring_folder(workspace, &followed, payload, &picked, &team_key)
            .await?;
        if brought.is_empty() && skipped.is_empty() {
            return Err(Error::Validation(if listed == 0 {
                text!("There are no shared collections in that folder of Google Drive")
            } else {
                text!(
                    "The shared collections of that folder of Google Drive are already in this workspace"
                )
            }));
        }
        // Followed from now on, with the team key of those added later.
        if let Some(key) = &key {
            followed.value["keyName"] = json!(
                self.keep_team_key("Google Drive", &followed.id, key)
                    .await?
            );
        }
        self.workspaces.save(followed).await?;
        Ok(json!({"collection": brought.first(), "collections": brought, "skipped": skipped}))
    }

    /// Brings the shared collections of a followed folder that are not in the workspace yet,
    /// opened with its team `key`: those brought, those that could not be (with why), and how
    /// many the folder has.
    pub(in crate::shared) async fn bring_folder(
        &self,
        workspace: &WorkspaceId,
        followed: &Document,
        payload: &Map<String, Value>,
        picked: &[String],
        key: &Option<String>,
    ) -> Result<(Vec<String>, Vec<Value>, usize)> {
        let folder = &followed.value["folder"];
        let listed = self
            .executor
            .execute(
                Operation::SharedList,
                json!({"location": folder, "resolvedClient": self.resolved_client(folder).await?}),
            )
            .await?;
        let mut files: Vec<(String, String)> = listed["files"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|file| (text_of(file, "id"), text_of(file, "name")))
            .collect();
        for id in picked.iter().filter(|id| **id != text_of(folder, "folder")) {
            if !files.iter().any(|(known, _)| known == id) {
                files.push((id.clone(), String::new()));
            }
        }
        let ignored = &followed.value["ignored"];
        let known: Vec<String> = self
            .links(workspace)
            .await?
            .iter()
            .map(|link| place(&link.value["location"]))
            .collect();
        let (mut brought, mut skipped, listed) = (Vec::new(), Vec::new(), files.len());
        for (file, name) in files {
            let mut location = json!({"kind": "drive", "file": file, "folder": folder["folder"]});
            location["client"] = folder["client"].clone();
            let in_ignored = ignored
                .as_array()
                .is_some_and(|ids| ids.contains(&json!(file)));
            if in_ignored || known.contains(&place(&location)) {
                continue;
            }
            match self.link_one(workspace, payload, location, key).await {
                Ok(collection) => brought.push(collection),
                Err(error) => {
                    let mut why = json!({"name": if name.is_empty() { file } else { name }});
                    error.text().put(&mut why, "error");
                    skipped.push(why);
                }
            }
        }
        Ok((brought, skipped, listed))
    }

    /// Opening the workspace and reloading: what was added to each followed folder. A
    /// folder that cannot be read now is tried again next time.
    pub(in crate::shared) async fn follow_folders(&self, workspace: &WorkspaceId) -> Vec<String> {
        let mut brought = Vec::new();
        for followed in self.drive_folders(workspace).await.unwrap_or_default() {
            let Ok(key) = self.team_key(&followed.value).await else {
                continue;
            };
            if let Ok((new, _, _)) = self
                .bring_folder(workspace, &followed, &Map::new(), &[], &key)
                .await
            {
                brought.extend(new);
            }
        }
        brought
    }

    /// A collection of a followed folder that stops being shared is not brought again; a
    /// folder none of whose collections is shared any more stops being followed.
    pub(in crate::shared) async fn forget_in_folder(&self, link: &Document) -> Result<()> {
        let Some(folder) = link.value["location"]["folder"].as_str() else {
            return Ok(());
        };
        let workspace = &link.workspace_id;
        let Some(mut followed) = self
            .drive_folders(workspace)
            .await?
            .into_iter()
            .find(|document| document.value["folder"]["folder"] == folder)
        else {
            return Ok(());
        };
        let others = self
            .links(workspace)
            .await?
            .into_iter()
            .any(|other| other.id != link.id && other.value["location"]["folder"] == folder);
        if !others {
            return self
                .workspaces
                .delete(&followed.id, followed.revision)
                .await;
        }
        let file = link.value["location"]["file"].clone();
        if let Some(ignored) = followed.value["ignored"].as_array_mut() {
            ignored.push(file);
        } else {
            followed.value["ignored"] = json!([file]);
        }
        self.workspaces.save(followed).await.map(|_| ())
    }
}

fn text_of(value: &Value, name: &str) -> String {
    value[name].as_str().unwrap_or_default().to_owned()
}
