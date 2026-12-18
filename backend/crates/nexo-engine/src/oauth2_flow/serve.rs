//! The local listener of a sign-in: it answers only the callback path, takes the answer of
//! this sign-in's `state` and closes once answered or after five minutes. And the system
//! browser that shows the sign-in.
use super::{Flow, LIFETIME};
use axum::{
    Router,
    extract::State,
    http::{StatusCode, Uri},
    response::Html,
};
use std::sync::Arc;
use tokio::sync::watch;

const WAITING_PAGE: &str = r#"<!doctype html><meta charset="utf-8"><meta name="referrer" content="no-referrer"><title>Nexo API</title><body style="font:16px system-ui;margin:3rem"><p>Completing the sign-in…</p><script>if(location.hash.length>1){location.replace(location.pathname+"?"+location.hash.slice(1))}</script>"#;
const DONE_PAGE: &str = r#"<!doctype html><meta charset="utf-8"><title>Nexo API</title><body style="font:16px system-ui;margin:3rem"><p>Signed in. You can close this tab and return to Nexo API.</p>"#;
const FOREIGN_PAGE: &str = r#"<!doctype html><meta charset="utf-8"><title>Nexo API</title><body style="font:16px system-ui;margin:3rem"><p>This answer does not belong to the sign-in started in Nexo API.</p>"#;

pub(super) async fn serve(
    listener: tokio::net::TcpListener,
    path: String,
    flow: Arc<Flow>,
    mut stopped: watch::Receiver<bool>,
) {
    let app = Router::new()
        .fallback(answer)
        .with_state((flow, Arc::new(path)));
    let _ = axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = tokio::time::timeout(LIFETIME, stopped.wait_for(|stop| *stop)).await;
        })
        .await;
}

async fn answer(
    State((flow, path)): State<(Arc<Flow>, Arc<String>)>,
    uri: Uri,
) -> (StatusCode, Html<&'static str>) {
    if uri.path() != path.as_str() {
        return (StatusCode::NOT_FOUND, Html("Not found"));
    }
    let parameters: Vec<(String, String)> =
        url::form_urlencoded::parse(uri.query().unwrap_or("").as_bytes())
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
    if parameters.is_empty() {
        // The implicit grant returns in the fragment, which only the browser sees.
        return (StatusCode::OK, Html(WAITING_PAGE));
    }
    let state = parameters
        .iter()
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.as_str());
    if state != Some(flow.state.as_str()) {
        return (StatusCode::BAD_REQUEST, Html(FOREIGN_PAGE));
    }
    flow.set_returned(parameters);
    let _ = flow.stop.send(true);
    (StatusCode::OK, Html(DONE_PAGE))
}

/// Opens an address in the system browser. `NEXO_NO_BROWSER` turns it off for tests.
pub fn open_browser(address: &str) -> bool {
    if std::env::var_os("NEXO_NO_BROWSER").is_some() {
        return false;
    }
    let spawned = if cfg!(windows) {
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", address])
            .spawn()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(address).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(address).spawn()
    };
    spawned.is_ok()
}
