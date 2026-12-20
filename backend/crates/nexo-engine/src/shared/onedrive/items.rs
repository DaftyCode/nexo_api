//! The calls of Microsoft Graph a shared collection needs: the item a link names, or one by
//! its ids; its bytes (from the address Graph sends them to, without the token); replacing
//! them only if it is still the version read (`If-Match`); a new file in a folder; and the
//! shared collections of a folder, page by page.
use super::super::cloud::refusal_of;
use super::{MAX_ANSWER, MAX_FILE, graph};
use crate::{Engine, transport::read_limited};
use graph::Client;
use nexo_domain::{Result, shared};
use serde_json::{Value, json};
use url::Url;

/// Pages of a folder read at most.
const MAX_PAGES: usize = 10;
/// What Graph is asked of an item.
const FIELDS: &str = "id,name,eTag,cTag,file,folder,deleted,webUrl,parentReference";

/// Where an item is: the link a person pasted, or its drive and id.
pub enum Place<'a> {
    Link(&'a str),
    Item { drive: &'a str, id: &'a str },
}

/// An item of OneDrive, as Nexo uses it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub drive: String,
    pub name: String,
    /// Its `cTag`, which only its content changes.
    pub version: String,
    /// Its `eTag`, which a write must still match.
    pub etag: String,
    pub folder: bool,
    /// Its address in OneDrive, as the person opens it.
    pub address: String,
    /// The folder it is in.
    pub parent: String,
}

impl Item {
    fn of(value: &Value) -> Result<Self> {
        let text = |field: &str| value[field].as_str().unwrap_or_default().to_owned();
        let drive = value["parentReference"]["driveId"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let id = text("id");
        if !shared::is_onedrive_id(&id) || !shared::is_onedrive_id(&drive) {
            return Err(graph::unreadable());
        }
        Ok(Self {
            id,
            drive,
            name: text("name"),
            version: text("cTag"),
            etag: text("eTag"),
            folder: value["folder"].is_object(),
            address: text("webUrl"),
            parent: value["parentReference"]["id"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        })
    }
    /// What the application keeps of it.
    pub fn answer(&self) -> Value {
        json!({"id": self.id, "drive": self.drive, "name": self.name, "version": self.version,
               "folder": self.folder, "address": self.address})
    }
}

/// The address of `segments` under Graph, each one encoded.
fn address(segments: &[&str], query: &[(&str, &str)]) -> Result<Url> {
    let mut url = Url::parse(&graph::api()).map_err(|_| graph::unreadable())?;
    url.path_segments_mut()
        .map_err(|_| graph::unreadable())?
        .pop_if_empty()
        .extend(segments);
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query);
    }
    Ok(url)
}

async fn json_of(response: reqwest::Response) -> Result<Value> {
    if !response.status().is_success() {
        return Err(refusal(response).await);
    }
    serde_json::from_str(&read_limited(response, MAX_ANSWER).await?)
        .map_err(|_| graph::unreadable())
}

/// What a refusal of Graph means.
async fn refusal(response: reqwest::Response) -> nexo_domain::Error {
    graph::refused(refusal_of(response).await.0)
}

impl Engine {
    /// The item at `place`; `None` when it is not there, in the recycle bin or not visible to
    /// the person.
    pub(super) async fn onedrive_item(
        &self,
        client: &Client,
        place: &Place<'_>,
    ) -> Result<Option<Item>> {
        let url = match place {
            Place::Link(link) => address(
                &["shares", &graph::share_id(link), "driveItem"],
                &[("$select", FIELDS)],
            )?,
            Place::Item { drive, id } => {
                address(&["drives", drive, "items", id], &[("$select", FIELDS)])?
            }
        };
        let response = self
            .cloud_call(client, &url, |http, _| {
                // A link not opened yet is redeemed, as opening it in the browser does.
                http.get(url.clone())
                    .header("prefer", "redeemSharingLinkIfNecessary")
            })
            .await?;
        if response.status().as_u16() == 404 {
            return Ok(None);
        }
        let value = json_of(response).await?;
        if value["deleted"].is_object() {
            return Ok(None);
        }
        Item::of(&value).map(Some)
    }

    /// The bytes of an item. Graph answers with the address that has them, signed for a
    /// short while: it is asked without the token, through the egress policy.
    pub(super) async fn onedrive_content(&self, client: &Client, item: &Item) -> Result<Vec<u8>> {
        let url = address(&["drives", &item.drive, "items", &item.id, "content"], &[])?;
        let response = self
            .cloud_call(client, &url, |http, _| http.get(url.clone()))
            .await?;
        let response = match response.status().as_u16() {
            404 => return Err(graph::gone()),
            301 | 302 | 303 | 307 | 308 => {
                let to = response
                    .headers()
                    .get("location")
                    .and_then(|value| value.to_str().ok())
                    .and_then(|location| url.join(location).ok())
                    .filter(|to| to.scheme() == "https" || to.scheme() == url.scheme())
                    .ok_or_else(graph::unreadable)?;
                let http = self.client_for(&to).await?;
                http.get(to)
                    .send()
                    .await
                    .map_err(crate::transport::request_error)?
            }
            _ => response,
        };
        if !response.status().is_success() {
            return Err(refusal(response).await);
        }
        Ok(read_limited(response, MAX_FILE).await?.into_bytes())
    }

    /// Replaces the bytes of an item, only if it is still at `etag`; the item written.
    pub(super) async fn onedrive_replace(
        &self,
        client: &Client,
        item: &Item,
        bytes: Vec<u8>,
    ) -> Result<Item> {
        let url = address(&["drives", &item.drive, "items", &item.id, "content"], &[])?;
        let response = self
            .cloud_call(client, &url, |http, _| {
                http.put(url.clone())
                    .header("if-match", &item.etag)
                    .header("content-type", "application/octet-stream")
                    .body(bytes.clone())
            })
            .await?;
        if response.status().as_u16() == 404 {
            return Err(graph::gone());
        }
        Item::of(&json_of(response).await?)
    }

    /// A new file `name` in the folder `folder` of `drive`; refused when one is already there.
    pub(super) async fn onedrive_create(
        &self,
        client: &Client,
        (drive, folder): (&str, &str),
        name: &str,
        bytes: Vec<u8>,
    ) -> Result<Item> {
        let url = address(
            &[
                "drives",
                drive,
                "items",
                &format!("{folder}:"),
                &format!("{name}:"),
                "content",
            ],
            &[("@microsoft.graph.conflictBehavior", "fail")],
        )?;
        let response = self
            .cloud_call(client, &url, |http, _| {
                http.put(url.clone())
                    .header("content-type", "application/octet-stream")
                    .body(bytes.clone())
            })
            .await?;
        Item::of(&json_of(response).await?)
    }

    /// The shared collections of a folder and the collections of Postman in it, with their
    /// versions, page by page.
    pub(super) async fn onedrive_children(
        &self,
        client: &Client,
        folder: &Item,
    ) -> Result<Vec<Item>> {
        let first = address(
            &["drives", &folder.drive, "items", &folder.id, "children"],
            &[("$select", FIELDS), ("$top", "200")],
        )?;
        let origin = first.origin();
        let (mut items, mut next) = (Vec::new(), Some(first));
        for _ in 0..MAX_PAGES {
            let Some(url) = next.take() else { break };
            let response = self
                .cloud_call(client, &url, |http, _| http.get(url.clone()))
                .await?;
            let page = json_of(response).await?;
            for child in page["value"].as_array().into_iter().flatten() {
                let name = child["name"].as_str().unwrap_or_default();
                if child["file"].is_object() && shared::is_collection_file(name) {
                    items.push(Item::of(child)?);
                }
            }
            // Only a next page of Graph itself is followed.
            next = page["@odata.nextLink"]
                .as_str()
                .and_then(|link| Url::parse(link).ok())
                .filter(|link| link.origin() == origin);
        }
        Ok(items)
    }
}
