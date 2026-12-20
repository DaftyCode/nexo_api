//! A folder of Drive or OneDrive followed by a workspace: each shared collection in it is
//! brought, and those added later when the workspace opens or one of them is reloaded. A
//! collection of Postman in it is shared next to it, and not again once its `.nexo-collection`
//! is there. A collection that stops being shared is not brought again; the folder stops
//! being followed with the last.
use super::super::convert::{Keys, converted_name};
use super::{super::link::given_key, super::onedrive, super::place, picked, text};
use crate::{Application, operations::Operation};
use nexo_domain::{Document, DocumentKind, Error, Result, WorkspaceId, shared};
use serde_json::{Map, Value, json};

impl Application {
    /// The followed folders of Drive and OneDrive of a workspace.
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

    /// `shared.link` of a folder of Drive or OneDrive: brings each shared collection in it
    /// (those picked too, with Nexo's own Google client) and follows the folder.
    pub(in crate::shared) async fn link_drive_folder(
        &self,
        workspace: &WorkspaceId,
        payload: &Map<String, Value>,
        folder: Value,
    ) -> Result<Value> {
        let cloud = Cloud::of(&folder);
        // OneDrive shows Nexo every file the person may open; Nexo's Google client, those
        // picked.
        let own = !folder["client"].is_null() || cloud == Cloud::Microsoft;
        let picked = picked(payload);
        if !own && picked.is_empty() {
            return Err(Error::SignIn(text!(
                "Pick the shared collections of the folder in Google Drive (select them all) to let Nexo open them"
            )));
        }
        let key = given_key(payload)?;
        // A folder already followed keeps what it ignores; its client is the one given now.
        let mut followed = match self
            .drive_folders(workspace)
            .await?
            .into_iter()
            .find(|document| same_folder(&document.value["folder"], &folder))
        {
            Some(followed) => followed,
            None => Document {
                id: super::super::new_id()?,
                workspace_id: workspace.clone(),
                kind: DocumentKind::SharedLink,
                name: format!("{} folder", cloud.name()),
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
        let mut keys = Keys::new(team_key, true);
        let (brought, skipped, listed) = self
            .bring_folder(workspace, &followed, payload, &picked, &mut keys)
            .await?;
        if brought.is_empty() && skipped.is_empty() {
            return Err(Error::Validation(match (listed == 0, cloud) {
                (true, Cloud::Google) => {
                    text!("There are no shared collections in that folder of Google Drive")
                }
                (true, Cloud::Microsoft) => {
                    text!("There are no shared collections in that folder of OneDrive")
                }
                (false, Cloud::Google) => text!(
                    "The shared collections of that folder of Google Drive are already in this workspace"
                ),
                (false, Cloud::Microsoft) => text!(
                    "The shared collections of that folder of OneDrive are already in this workspace"
                ),
            }));
        }
        // Followed from now on, with the team key of those added later (the new one of those
        // converted, when there was none), once one came in.
        if brought.is_empty() {
            return Ok(json!({"collection": null, "collections": [], "skipped": skipped}));
        }
        if let Some(key) = key.as_ref().or(keys.made.as_ref()) {
            followed.value["keyName"] =
                json!(self.keep_team_key(cloud.name(), &followed.id, key).await?);
        }
        self.workspaces.save(followed).await?;
        Ok(
            json!({"collection": brought.first(), "collections": brought, "skipped": skipped,
                  "key": keys.made, "converted": keys.converted}),
        )
    }

    /// Brings the shared collections of a followed folder that are not in the workspace yet
    /// (and the files `picked` in it, with their names), opened with its team key (`keys`,
    /// which seals those converted): those brought, those that could not be (with why), and
    /// how many the folder has. Signing in is asked for all of them at once.
    pub(in crate::shared) async fn bring_folder(
        &self,
        workspace: &WorkspaceId,
        followed: &Document,
        payload: &Map<String, Value>,
        picked: &[String],
        keys: &mut Keys,
    ) -> Result<(Vec<String>, Vec<Value>, usize)> {
        let folder = &followed.value["folder"];
        let listed = self
            .executor
            .execute(
                Operation::SharedList,
                json!({"location": folder, "resolvedClient": self.resolved_client(folder).await?,
                       "picked": picked}),
            )
            .await?;
        let files: Vec<Value> = listed["files"].as_array().cloned().unwrap_or_default();
        let ignored = &followed.value["ignored"];
        let known: Vec<String> = self
            .links(workspace)
            .await?
            .iter()
            .map(|link| place(&link.value["location"]))
            .collect();
        let names: Vec<String> = files.iter().map(|file| text_of(file, "name")).collect();
        let (mut brought, mut skipped, listed) = (Vec::new(), Vec::new(), files.len());
        for listed_file in files {
            let (file, name) = (text_of(&listed_file, "id"), text_of(&listed_file, "name"));
            let location = match Cloud::of(folder) {
                Cloud::Microsoft => onedrive::in_folder(folder, &listed_file),
                Cloud::Google => json!({"kind": "drive", "file": file, "folder": folder["folder"],
                                        "client": folder["client"]}),
            };
            let in_ignored = ignored
                .as_array()
                .is_some_and(|ids| ids.contains(&json!(file)));
            // A collection of Postman whose shared collection is already next to it.
            let converted = !name.is_empty()
                && !shared::is_shared_file(&name)
                && names.contains(&converted_name(&name));
            if in_ignored || converted || known.contains(&place(&location)) {
                continue;
            }
            match self.link_one(workspace, payload, location, keys).await {
                Ok(collection) => brought.push(collection),
                Err(error @ Error::SignIn(_)) => return Err(error),
                Err(error) => {
                    // One Drive does not let Nexo see has no name: the interface says so.
                    let mut why = json!({"name": name});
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
            // Those converted now are sealed with its key, in the clear without one: a new key
            // would reach nobody in the team.
            let mut keys = Keys::new(key, false);
            if let Ok((new, _, _)) = self
                .bring_folder(workspace, &followed, &Map::new(), &[], &mut keys)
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
        let location = &link.value["location"];
        if !location["folder"].is_string() {
            return Ok(());
        }
        let workspace = &link.workspace_id;
        let Some(mut followed) = self
            .drive_folders(workspace)
            .await?
            .into_iter()
            .find(|document| same_folder(&document.value["folder"], location))
        else {
            return Ok(());
        };
        let others =
            self.links(workspace).await?.into_iter().any(|other| {
                other.id != link.id && same_folder(&other.value["location"], location)
            });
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

/// Whether two locations are in the same folder of the same cloud.
fn same_folder(one: &Value, other: &Value) -> bool {
    one["kind"] == other["kind"] && one["folder"].is_string() && one["folder"] == other["folder"]
}

/// The cloud a followed folder is in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cloud {
    Google,
    Microsoft,
}
impl Cloud {
    fn of(location: &Value) -> Self {
        if onedrive::is_onedrive(location) {
            Self::Microsoft
        } else {
            Self::Google
        }
    }
    /// Its name, in the names of its folder's link and team key.
    fn name(self) -> &'static str {
        match self {
            Self::Google => "Google Drive",
            Self::Microsoft => "OneDrive",
        }
    }
}
