//! A Microsoft Graph played on loopback: items in folders of one drive, the links that name
//! them, the signed address their bytes come from (asked without a token), writes that must
//! match the `eTag`, a token endpoint that renews tokens, and what it was asked.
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

pub const DRIVE: &str = "b!drive-1";

#[derive(Default, Clone)]
pub struct Item {
    pub name: String,
    pub parent: String,
    pub folder: bool,
    pub deleted: bool,
    pub bytes: Vec<u8>,
    /// Changes with each write of its bytes.
    pub content: u64,
}

#[derive(Default)]
pub struct Graph {
    pub items: HashMap<String, Item>,
    /// The share ids (`u!…`) of the links, and the item each one names.
    pub links: HashMap<String, String>,
    pub valid: Vec<String>,
    pub renews: bool,
    /// A teammate's write that lands after the next read of an item's metadata.
    pub between: Option<Vec<u8>>,
    pub asked: Vec<String>,
    /// Children listed per page.
    pub page: usize,
    pub base: String,
    next: u64,
}

pub type Shared = Arc<Mutex<Graph>>;

impl Graph {
    pub fn put(&mut self, id: &str, name: &str, parent: &str, bytes: &[u8]) {
        self.next += 1;
        let item = self.items.entry(id.into()).or_insert_with(|| Item {
            name: name.into(),
            parent: parent.into(),
            ..Item::default()
        });
        item.bytes = bytes.to_vec();
        item.content = self.next;
    }
    pub fn folder(&mut self, id: &str) {
        self.items.insert(
            id.into(),
            Item {
                name: id.into(),
                folder: true,
                ..Item::default()
            },
        );
    }
    fn answer(&self, id: &str) -> Value {
        let item = &self.items[id];
        let mut value = json!({"id": id, "name": item.name, "cTag": format!("c:{id},{}", item.content),
            "eTag": format!("e:{id},{}", item.content), "webUrl": format!("https://onedrive.test/{id}"),
            "parentReference": {"driveId": DRIVE, "id": item.parent}});
        value[if item.folder { "folder" } else { "file" }] = json!({});
        if item.deleted {
            value["deleted"] = json!({"state": "deleted"});
        }
        value
    }
}

fn refused(status: StatusCode, code: &str) -> Response {
    (
        status,
        Json(json!({"error": {"code": code, "message": code}})),
    )
        .into_response()
}

/// Whether the request carries a token Graph takes; notes what it was asked.
fn allowed(graph: &mut Graph, headers: &HeaderMap, what: String) -> bool {
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned()
    };
    let token = header("authorization")
        .trim_start_matches("Bearer ")
        .to_owned();
    let matching = header("if-match");
    graph
        .asked
        .push(format!("{what} {token} {matching}").trim().to_owned());
    graph.valid.contains(&token)
}

async fn shared(
    State(graph): State<Shared>,
    Path(share): Path<String>,
    headers: HeaderMap,
) -> Response {
    let mut graph = graph.lock().unwrap();
    if !allowed(&mut graph, &headers, format!("SHARE {share}")) {
        return refused(StatusCode::UNAUTHORIZED, "InvalidAuthenticationToken");
    }
    match graph.links.get(&share).cloned() {
        Some(id) => Json(graph.answer(&id)).into_response(),
        None => refused(StatusCode::NOT_FOUND, "itemNotFound"),
    }
}

async fn item(
    State(graph): State<Shared>,
    Path((_, id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let mut graph = graph.lock().unwrap();
    if !allowed(&mut graph, &headers, format!("GET {id}")) {
        return refused(StatusCode::UNAUTHORIZED, "InvalidAuthenticationToken");
    }
    if !graph.items.contains_key(&id) {
        return refused(StatusCode::NOT_FOUND, "itemNotFound");
    }
    let answer = graph.answer(&id);
    if let Some(bytes) = graph.between.take() {
        let (name, parent) = (
            graph.items[&id].name.clone(),
            graph.items[&id].parent.clone(),
        );
        graph.put(&id, &name, &parent, &bytes);
    }
    Json(answer).into_response()
}

async fn content(
    State(graph): State<Shared>,
    Path((_, id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let mut graph = graph.lock().unwrap();
    if !allowed(&mut graph, &headers, format!("CONTENT {id}")) {
        return refused(StatusCode::UNAUTHORIZED, "InvalidAuthenticationToken");
    }
    let location = format!("{}/download/{id}?sig=1", graph.base);
    (StatusCode::FOUND, [("location", location)]).into_response()
}

async fn download(
    State(graph): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let mut graph = graph.lock().unwrap();
    let signed = !headers.contains_key("authorization");
    graph.asked.push(format!("DOWNLOAD {id} {signed}"));
    graph.items[&id].bytes.clone().into_response()
}

async fn replace(
    State(graph): State<Shared>,
    Path((_, id)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let mut graph = graph.lock().unwrap();
    if !allowed(&mut graph, &headers, format!("PUT {id}")) {
        return refused(StatusCode::UNAUTHORIZED, "InvalidAuthenticationToken");
    }
    let Some(item) = graph.items.get(&id) else {
        return refused(StatusCode::NOT_FOUND, "itemNotFound");
    };
    let current = format!("e:{id},{}", item.content);
    if headers.get("if-match").and_then(|v| v.to_str().ok()) != Some(current.as_str()) {
        return refused(StatusCode::PRECONDITION_FAILED, "resourceModified");
    }
    let (name, parent) = (item.name.clone(), item.parent.clone());
    graph.put(&id, &name, &parent, &body);
    Json(graph.answer(&id)).into_response()
}

async fn create(
    State(graph): State<Shared>,
    Path((_, folder, name)): Path<(String, String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let mut graph = graph.lock().unwrap();
    let (folder, name) = (folder.trim_end_matches(':'), name.trim_end_matches(':'));
    if !allowed(&mut graph, &headers, format!("CREATE {folder} {name}")) {
        return refused(StatusCode::UNAUTHORIZED, "InvalidAuthenticationToken");
    }
    if graph
        .items
        .values()
        .any(|item| item.parent == folder && item.name == name)
    {
        return refused(StatusCode::CONFLICT, "nameAlreadyExists");
    }
    let id = format!("new{}", graph.items.len());
    graph.put(&id, name, folder, &body);
    (StatusCode::CREATED, Json(graph.answer(&id))).into_response()
}

async fn children(
    State(graph): State<Shared>,
    Path((_, folder)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let mut graph = graph.lock().unwrap();
    if !allowed(&mut graph, &headers, format!("CHILDREN {folder}")) {
        return refused(StatusCode::UNAUTHORIZED, "InvalidAuthenticationToken");
    }
    let mut ids: Vec<String> = graph
        .items
        .iter()
        .filter(|(_, item)| item.parent == folder)
        .map(|(id, _)| id.clone())
        .collect();
    ids.sort();
    let from: usize = query.get("skip").map_or(0, |skip| skip.parse().unwrap());
    let page = if graph.page == 0 { 1000 } else { graph.page };
    let shown: Vec<Value> = ids
        .iter()
        .skip(from)
        .take(page)
        .map(|id| graph.answer(id))
        .collect();
    let mut answer = json!({"value": shown});
    if from + page < ids.len() {
        let next = format!(
            "{}/drives/{DRIVE}/items/{folder}/children?skip={}",
            graph.base,
            from + page
        );
        answer["@odata.nextLink"] = json!(next);
    }
    Json(answer).into_response()
}

async fn token(State(graph): State<Shared>, body: String) -> Response {
    let mut graph = graph.lock().unwrap();
    graph.asked.push(format!("TOKEN {body}"));
    if !graph.renews {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "invalid_grant"})),
        )
            .into_response();
    }
    graph.valid.push("access-2".into());
    Json(json!({"access_token": "access-2", "token_type": "Bearer", "expires_in": 3600, "refresh_token": "refresh-2"}))
        .into_response()
}

/// Starts the Graph; its address.
pub async fn start(graph: Shared) -> String {
    let app = Router::new()
        .route("/shares/{share}/driveItem", get(shared))
        .route("/drives/{drive}/items/{id}", get(item))
        .route(
            "/drives/{drive}/items/{id}/content",
            get(content).put(replace),
        )
        .route("/drives/{drive}/items/{id}/children", get(children))
        .route(
            "/drives/{drive}/items/{folder}/{name}/content",
            axum::routing::put(create),
        )
        .route("/download/{id}", get(download))
        .route("/token", post(token))
        .with_state(graph.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    graph.lock().unwrap().base = address.clone();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    address
}
