//! A Google Drive played on loopback: files with their revisions, in folders, a token
//! endpoint that renews tokens, the access tokens it takes, and what it was asked.
use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

#[derive(Default, Clone)]
pub struct File {
    pub name: String,
    pub parent: String,
    pub trashed: bool,
    /// What it is, when not a file: a folder or a shortcut, which points to `target`.
    pub mime: Option<String>,
    pub target: Option<String>,
    /// Its revisions, oldest first: their ids and bytes.
    pub revisions: Vec<(String, Vec<u8>)>,
}

#[derive(Default)]
pub struct Drive {
    pub files: HashMap<String, File>,
    /// The access tokens Drive takes.
    pub valid: Vec<String>,
    /// What the token endpoint answers: a new access token, or a refusal.
    pub renews: bool,
    /// A teammate's bytes written just before the next update.
    pub between: Option<Vec<u8>>,
    /// What it was asked: the method and path, the token and the resource keys.
    pub asked: Vec<String>,
    next: u64,
    /// Files listed per page.
    pub page: usize,
    /// Files the listing of their folder leaves out, as Drive does with Nexo's own client.
    pub unlisted: Vec<String>,
    /// Folders no file may be added to: Drive does not show them to Nexo's own client.
    pub closed: Vec<String>,
}

pub type Shared = Arc<Mutex<Drive>>;

impl Drive {
    pub fn revision(&mut self) -> String {
        self.next += 1;
        format!("rev{}", self.next)
    }
    pub fn put(&mut self, id: &str, name: &str, parent: &str, bytes: &[u8]) {
        let revision = self.revision();
        let file = self.files.entry(id.into()).or_insert_with(|| File {
            name: name.into(),
            parent: parent.into(),
            ..File::default()
        });
        file.revisions.push((revision, bytes.to_vec()));
    }
    pub fn head(&self, id: &str) -> String {
        self.files[id].revisions.last().unwrap().0.clone()
    }
}

fn refused(status: StatusCode, reason: &str) -> Response {
    let body = json!({"error": {"errors": [{"reason": reason}], "code": status.as_u16()}});
    (status, Json(body)).into_response()
}

/// Whether the request carries a token Drive takes; notes what it was asked.
fn allowed(drive: &mut Drive, headers: &HeaderMap, what: String) -> bool {
    let token = headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .trim_start_matches("Bearer ")
        .to_owned();
    let key = headers
        .get("x-goog-drive-resource-keys")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    drive
        .asked
        .push(format!("{what} {token} {key}").trim().to_owned());
    drive.valid.contains(&token)
}

async fn metadata(
    State(drive): State<Shared>,
    Path(id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let mut drive = drive.lock().unwrap();
    let media = query.get("alt").map(String::as_str) == Some("media");
    if !allowed(
        &mut drive,
        &headers,
        format!("GET {id}{}", if media { " media" } else { "" }),
    ) {
        return refused(StatusCode::UNAUTHORIZED, "authError");
    }
    let Some(file) = drive.files.get(&id) else {
        return refused(StatusCode::NOT_FOUND, "notFound");
    };
    if media {
        return file.revisions.last().unwrap().1.clone().into_response();
    }
    let head = file.revisions.last().map(|revision| revision.0.clone());
    let mime = file.mime.clone().unwrap_or("application/json".into());
    Json(
        json!({"id": id, "name": file.name, "mimeType": mime, "headRevisionId": head,
                "trashed": file.trashed, "shortcutDetails": {"targetId": file.target},
                "parents": [file.parent]}),
    )
    .into_response()
}

async fn update(
    State(drive): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let mut drive = drive.lock().unwrap();
    if !allowed(&mut drive, &headers, format!("PATCH {id}")) {
        return refused(StatusCode::UNAUTHORIZED, "authError");
    }
    if !drive.files.contains_key(&id) {
        return refused(StatusCode::NOT_FOUND, "notFound");
    }
    if let Some(between) = drive.between.take() {
        drive.put(&id, "", "", &between);
    }
    drive.put(&id, "", "", &body);
    let head = drive.head(&id);
    Json(json!({"id": id, "headRevisionId": head})).into_response()
}

async fn create(State(drive): State<Shared>, headers: HeaderMap, body: Bytes) -> Response {
    let mut drive = drive.lock().unwrap();
    if !allowed(&mut drive, &headers, "POST create".into()) {
        return refused(StatusCode::UNAUTHORIZED, "authError");
    }
    let text = String::from_utf8_lossy(&body).to_string();
    let parts: Vec<&str> = text.split("\r\n\r\n").collect();
    let metadata: Value = serde_json::from_str(parts[1].split("\r\n--").next().unwrap()).unwrap();
    let bytes = parts[2].rsplit_once("\r\n--").unwrap().0;
    let id = format!("created{}", drive.files.len() + 1);
    let name = metadata["name"].as_str().unwrap().to_owned();
    let parent = metadata["parents"][0].as_str().unwrap().to_owned();
    if drive.closed.contains(&parent) {
        return refused(StatusCode::NOT_FOUND, "notFound");
    }
    drive.put(&id, &name, &parent, bytes.as_bytes());
    let head = drive.head(&id);
    Json(json!({"id": id, "headRevisionId": head})).into_response()
}

async fn revisions(
    State(drive): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let mut drive = drive.lock().unwrap();
    if !allowed(&mut drive, &headers, format!("GET {id} revisions")) {
        return refused(StatusCode::UNAUTHORIZED, "authError");
    }
    let ids: Vec<Value> = drive.files[&id]
        .revisions
        .iter()
        .map(|(revision, _)| json!({"id": revision}))
        .collect();
    Json(json!({"revisions": ids})).into_response()
}

async fn revision(
    State(drive): State<Shared>,
    Path((id, revision)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let mut drive = drive.lock().unwrap();
    if !allowed(&mut drive, &headers, format!("GET {id} {revision}")) {
        return refused(StatusCode::UNAUTHORIZED, "authError");
    }
    let file = &drive.files[&id];
    let found = file.revisions.iter().find(|(each, _)| *each == revision);
    found.unwrap().1.clone().into_response()
}

async fn list(
    State(drive): State<Shared>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let mut drive = drive.lock().unwrap();
    let search = query["q"].clone();
    if !allowed(&mut drive, &headers, format!("LIST {search}")) {
        return refused(StatusCode::UNAUTHORIZED, "authError");
    }
    let parent = search.split('\'').nth(1).unwrap_or_default().to_owned();
    let unlisted = drive.unlisted.clone();
    let named = search
        .split(" and name = '")
        .nth(1)
        .map(|name| name.trim_end_matches('\''));
    let mut files: Vec<(&String, &File)> = drive
        .files
        .iter()
        .filter(|(id, file)| file.parent == parent && !file.trashed && !unlisted.contains(id))
        .filter(|(_, file)| named.is_none_or(|name| file.name == name))
        .collect();
    files.sort_by_key(|(id, _)| (*id).clone());
    let from: usize = query
        .get("pageToken")
        .map_or(0, |token| token.parse().unwrap());
    let page = if drive.page == 0 { 1000 } else { drive.page };
    let shown: Vec<Value> = files
        .iter()
        .skip(from)
        .take(page)
        .map(|(id, file)| json!({"id": id, "name": file.name, "headRevisionId": file.revisions.last().unwrap().0}))
        .collect();
    let mut answer = json!({"files": shown});
    if from + page < files.len() {
        answer["nextPageToken"] = json!((from + page).to_string());
    }
    Json(answer).into_response()
}

async fn token(State(drive): State<Shared>, body: String) -> Response {
    let mut drive = drive.lock().unwrap();
    drive.asked.push(format!("TOKEN {body}"));
    if !drive.renews {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "invalid_grant"})),
        )
            .into_response();
    }
    drive.valid.push("access-2".into());
    Json(json!({"access_token": "access-2", "token_type": "Bearer", "expires_in": 3600, "refresh_token": "refresh-2"}))
        .into_response()
}

/// Starts the Drive; its address.
pub async fn start(drive: Shared) -> String {
    let app = Router::new()
        .route("/drive/v3/files", get(list))
        .route("/drive/v3/files/{id}", get(metadata))
        .route("/drive/v3/files/{id}/revisions", get(revisions))
        .route("/drive/v3/files/{id}/revisions/{revision}", get(revision))
        .route("/upload/drive/v3/files", post(create))
        .route("/upload/drive/v3/files/{id}", axum::routing::patch(update))
        .route("/token", post(token))
        .with_state(drive);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    address
}
