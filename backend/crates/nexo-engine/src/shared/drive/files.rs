//! The calls of the Drive API a shared collection needs: a file's version, its bytes (or a
//! revision's), replacing them, a new file in a folder, the revision before one, and the
//! shared collections of a folder. Shared drives are included.
use super::super::cloud::refusal_of;
use super::{MAX_ANSWER, MAX_FILE, google, token::refusal};
use crate::{Engine, hex, transport::read_limited, vault::rand_bytes};
use google::Client;
use nexo_domain::{Result, shared};
use serde_json::{Value, json};
use url::Url;

/// Pages of a folder or of revisions read at most.
const MAX_PAGES: usize = 10;

pub(super) fn address(path: &str, query: &[(&str, &str)]) -> Result<Url> {
    let mut url =
        Url::parse(&format!("{}{path}", google::api())).map_err(|_| google::unreadable())?;
    url.query_pairs_mut()
        .append_pair("supportsAllDrives", "true")
        .extend_pairs(query);
    Ok(url)
}

/// The header an older link's resource key goes in.
pub(super) fn with_key(
    request: reqwest::RequestBuilder,
    file: &str,
    key: Option<&str>,
) -> reqwest::RequestBuilder {
    match key.filter(|key| !key.is_empty()) {
        Some(key) => request.header("x-goog-drive-resource-keys", format!("{file}/{key}")),
        None => request,
    }
}

pub(super) async fn json_of(response: reqwest::Response) -> Result<Value> {
    if !response.status().is_success() {
        return Err(refusal(response).await);
    }
    serde_json::from_str(&read_limited(response, MAX_ANSWER).await?)
        .map_err(|_| google::unreadable())
}

impl Engine {
    /// The version of a file; `None` when it is not there, in the trash or not visible to
    /// Nexo (Drive answers `404` for a file Nexo was not given yet).
    pub(super) async fn drive_version(
        &self,
        client: &Client,
        file: &str,
        key: Option<&str>,
    ) -> Result<Option<String>> {
        let url = address(
            &format!("/drive/v3/files/{file}"),
            &[("fields", "id,headRevisionId,trashed")],
        )?;
        let response = self
            .cloud_call(client, &url, |http, _| {
                with_key(http.get(url.clone()), file, key)
            })
            .await?;
        if response.status().as_u16() == 404 {
            return Ok(None);
        }
        let file = json_of(response).await?;
        if file["trashed"] == true {
            return Ok(None);
        }
        Ok(Some(
            file["headRevisionId"]
                .as_str()
                .ok_or_else(google::unreadable)?
                .to_owned(),
        ))
    }

    /// The bytes of a file, or of one of its revisions.
    pub(super) async fn drive_media(
        &self,
        client: &Client,
        file: &str,
        revision: Option<&str>,
        key: Option<&str>,
    ) -> Result<Vec<u8>> {
        let path = match revision {
            Some(revision) => format!("/drive/v3/files/{file}/revisions/{revision}"),
            None => format!("/drive/v3/files/{file}"),
        };
        let url = address(&path, &[("alt", "media")])?;
        let response = self
            .cloud_call(client, &url, |http, _| {
                with_key(http.get(url.clone()), file, key)
            })
            .await?;
        match response.status().as_u16() {
            404 => Err(google::gone()),
            200..=299 => Ok(read_limited(response, MAX_FILE).await?.into_bytes()),
            _ => Err(refusal(response).await),
        }
    }

    /// Replaces the bytes of a file; its new version.
    pub(super) async fn drive_update(
        &self,
        client: &Client,
        file: &str,
        key: Option<&str>,
        bytes: Vec<u8>,
    ) -> Result<String> {
        let url = address(
            &format!("/upload/drive/v3/files/{file}"),
            &[("uploadType", "media"), ("fields", "id,headRevisionId")],
        )?;
        let response = self
            .cloud_call(client, &url, |http, _| {
                with_key(http.patch(url.clone()), file, key)
                    .header("content-type", "application/json")
                    .body(bytes.clone())
            })
            .await?;
        if response.status().as_u16() == 404 {
            return Err(google::gone());
        }
        let written = json_of(response).await?;
        Ok(written["headRevisionId"]
            .as_str()
            .ok_or_else(google::unreadable)?
            .to_owned())
    }

    /// A new file `name` in `folder`; its id and version.
    pub(super) async fn drive_create(
        &self,
        client: &Client,
        folder: &str,
        name: &str,
        bytes: Vec<u8>,
    ) -> Result<(String, String)> {
        let url = address(
            "/upload/drive/v3/files",
            &[("uploadType", "multipart"), ("fields", "id,headRevisionId")],
        )?;
        let boundary = format!("nexo-{}", hex::encode(rand_bytes::<12>()));
        let metadata = json!({"name": name, "parents": [folder], "mimeType": "application/json"});
        let body = google::multipart(&boundary, &metadata, &bytes);
        let response = self
            .cloud_call(client, &url, |http, _| {
                http.post(url.clone())
                    .header(
                        "content-type",
                        format!("multipart/related; boundary={boundary}"),
                    )
                    .body(body.clone())
            })
            .await?;
        if !response.status().is_success() {
            let (status, body) = refusal_of(response).await;
            return Err(google::refused_in_folder(status, &body));
        }
        let created = json_of(response).await?;
        let text = |field: &str| {
            created[field]
                .as_str()
                .map(String::from)
                .ok_or_else(google::unreadable)
        };
        Ok((text("id")?, text("headRevisionId")?))
    }

    /// The revision just before `revision`, when Drive lists it.
    pub(super) async fn drive_before(
        &self,
        client: &Client,
        file: &str,
        revision: &str,
        key: Option<&str>,
    ) -> Result<Option<String>> {
        let mut ids: Vec<String> = Vec::new();
        let mut page = String::new();
        for _ in 0..MAX_PAGES {
            let mut query = vec![
                ("fields", "nextPageToken,revisions(id)"),
                ("pageSize", "1000"),
            ];
            if !page.is_empty() {
                query.push(("pageToken", page.as_str()));
            }
            let url = address(&format!("/drive/v3/files/{file}/revisions"), &query)?;
            let response = self
                .cloud_call(client, &url, |http, _| {
                    with_key(http.get(url.clone()), file, key)
                })
                .await?;
            let listed = json_of(response).await?;
            ids.extend(
                listed["revisions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|each| each["id"].as_str().map(String::from)),
            );
            page = listed["nextPageToken"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            if page.is_empty() {
                break;
            }
        }
        let at = ids.iter().position(|id| id == revision);
        Ok(at
            .and_then(|at| at.checked_sub(1))
            .map(|before| ids[before].clone()))
    }

    /// The shared collections of a folder and the collections of Postman in it (`named` one
    /// only, when given).
    pub(super) async fn drive_files(
        &self,
        client: &Client,
        folder: &str,
        named: Option<&str>,
    ) -> Result<Vec<Value>> {
        let mut search = format!("{} in parents and trashed = false", google::quoted(folder));
        if let Some(name) = named {
            search.push_str(&format!(" and name = {}", google::quoted(name)));
        }
        let mut files = Vec::new();
        let mut page = String::new();
        for _ in 0..MAX_PAGES {
            let mut query = vec![
                ("q", search.as_str()),
                ("fields", "nextPageToken,files(id,name,headRevisionId)"),
                ("pageSize", "1000"),
                ("includeItemsFromAllDrives", "true"),
            ];
            if !page.is_empty() {
                query.push(("pageToken", page.as_str()));
            }
            let url = address("/drive/v3/files", &query)?;
            let response = self
                .cloud_call(client, &url, |http, _| http.get(url.clone()))
                .await?;
            if response.status().as_u16() == 404 {
                return Err(google::gone());
            }
            let listed = json_of(response).await?;
            files.extend(
                listed["files"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|file| shared::is_collection_file(file["name"].as_str().unwrap_or_default()))
                    .map(|file| json!({"id": file["id"], "name": file["name"], "version": file["headRevisionId"]})),
            );
            page = listed["nextPageToken"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            if page.is_empty() {
                break;
            }
        }
        Ok(files)
    }

    /// The id of the file `name` in `folder`, when there is one.
    pub(super) async fn drive_find(
        &self,
        client: &Client,
        folder: &str,
        name: &str,
    ) -> Result<Option<String>> {
        let found = self.drive_files(client, folder, Some(name)).await?;
        Ok(found
            .first()
            .and_then(|file| file["id"].as_str())
            .map(String::from))
    }
}
