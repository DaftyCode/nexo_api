//! The files picked in Google's file picker that the listing of their folder leaves out.
//! With Nexo's own client Google lets Nexo open only what the person picks, and picking a
//! folder gives the folder and none of its files; the listing of a folder may show none of
//! them either, even those picked. So each one picked is asked for by its id: a shortcut
//! brings the file it points to, a folder brings nothing.
use super::{files, google};
use crate::Engine;
use google::Client;
use nexo_domain::{Result, shared};
use serde_json::{Value, json};

/// Files picked asked for at most.
const MAX_PICKED: usize = 1000;
const FOLDER: &str = "application/vnd.google-apps.folder";
const SHORTCUT: &str = "application/vnd.google-apps.shortcut";

/// The ids a payload says were picked.
fn picked(payload: &Value) -> Vec<&str> {
    payload["picked"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|id| shared::is_drive_id(id))
        .take(MAX_PICKED)
        .collect()
}

impl Engine {
    /// What Drive says of a file; `None` when Nexo may not see it.
    async fn drive_item(&self, client: &Client, id: &str) -> Result<Option<Value>> {
        let url = files::address(
            &format!("/drive/v3/files/{id}"),
            &[(
                "fields",
                "id,name,mimeType,trashed,headRevisionId,shortcutDetails(targetId)",
            )],
        )?;
        let response = self
            .cloud_call(client, &url, |http, _| http.get(url.clone()))
            .await?;
        if response.status().as_u16() == 404 {
            return Ok(None);
        }
        files::json_of(response).await.map(Some)
    }

    /// Adds to the files `listed` in `folder` those picked that it leaves out, with their
    /// names. One Nexo may not see goes without a name: reading it says why.
    pub(super) async fn drive_picked(
        &self,
        client: &Client,
        payload: &Value,
        folder: &str,
        listed: &mut Vec<Value>,
    ) -> Result<()> {
        let shown = |id: &str, listed: &[Value]| {
            id == folder || listed.iter().any(|file| file["id"].as_str() == Some(id))
        };
        for id in picked(payload) {
            if shown(id, listed) {
                continue;
            }
            let mut wanted = id.to_owned();
            let mut item = self.drive_item(client, id).await?;
            let target = item
                .as_ref()
                .filter(|item| item["mimeType"] == SHORTCUT)
                .and_then(|item| item["shortcutDetails"]["targetId"].as_str())
                .filter(|target| shared::is_drive_id(target))
                .map(String::from);
            if let Some(target) = target {
                if shown(&target, listed) {
                    continue;
                }
                item = self.drive_item(client, &target).await?;
                wanted = target;
            }
            match item {
                None => listed.push(json!({"id": wanted, "name": ""})),
                Some(item)
                    if item["trashed"] == true
                        || item["mimeType"] == FOLDER
                        || item["mimeType"] == SHORTCUT => {}
                Some(item) => listed.push(json!({"id": wanted, "name": item["name"],
                                                 "version": item["headRevisionId"]})),
            }
        }
        Ok(())
    }
}
