//! OAuth 2.0 sign-ins through the browser (authorization code, with or without PKCE, and
//! implicit), in the three ways the answer can come back:
//! - **loopback**: the Callback URL is on this computer, so Nexo listens on it;
//! - **relay**: "Authorize using browser" sends the provider to Nexo's callback page, which
//!   forwards the answer to a one-time local port named in `state` (like Postman's page);
//! - **manual**: the user pastes the address the browser returned to.
//!
//! Local listeners accept connections on 127.0.0.1 only, answer only the callback path, ignore
//! answers whose `state` is not this sign-in's and close once answered or after five minutes.
mod serve;

use crate::hex;
use nexo_domain::{Error, Result, Text, text};
use serde_json::{Map, Value};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::watch;
use url::Url;

pub use serve::open_browser;
use serve::serve;

use crate::{
    auth::text,
    oauth2::{self, Callback, Returned},
    vault::rand_bytes,
};

/// How long a sign-in waits for the provider's answer.
pub const LIFETIME: Duration = Duration::from_secs(300);

fn invalid(message: Text) -> Error {
    Error::Validation(message)
}

/// One sign-in in progress.
pub struct Flow {
    pub auth: Map<String, Value>,
    pub authorization_url: Url,
    pub redirect_uri: String,
    pub verifier: Option<String>,
    state: String,
    started: Instant,
    /// The provider's answer, until it is read.
    returned: Mutex<Option<Vec<(String, String)>>>,
    outcome: Mutex<Option<std::result::Result<Value, Text>>>,
    /// The files the person picked in Google's file picker, which answers with them.
    picked: Mutex<Vec<String>>,
    stop: watch::Sender<bool>,
}
impl Flow {
    pub fn expired(&self) -> bool {
        self.started.elapsed() > LIFETIME
    }
    pub fn set_returned(&self, parameters: Vec<(String, String)>) {
        let picked = parameters
            .iter()
            .find(|(key, _)| key == "picked_file_ids")
            .map(|(_, ids)| picked_ids(ids))
            .unwrap_or_default();
        *self.picked.lock().unwrap_or_else(|e| e.into_inner()) = picked;
        *self.returned.lock().unwrap_or_else(|e| e.into_inner()) = Some(parameters);
    }
    /// The files picked in Google's file picker, when the sign-in showed it.
    pub fn picked(&self) -> Vec<String> {
        self.picked
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
    pub fn take_returned(&self) -> Option<Vec<(String, String)>> {
        self.returned
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
    }
    pub fn read(&self, parameters: &[(String, String)], now_ms: u64) -> Result<Returned> {
        oauth2::read_return(parameters, &self.state, now_ms)
    }
    pub fn finish(&self, outcome: std::result::Result<Value, Text>) {
        *self.outcome.lock().unwrap_or_else(|e| e.into_inner()) = Some(outcome);
        let _ = self.stop.send(true);
    }
    pub fn outcome(&self) -> Option<std::result::Result<Value, Text>> {
        self.outcome
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

/// The ids of `picked_file_ids`, comma separated; only those that look like ids.
fn picked_ids(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|id| nexo_domain::shared::is_drive_id(id))
        .map(String::from)
        .collect()
}

/// A started sign-in, as the interface needs it.
pub struct Started {
    pub id: String,
    pub authorization_url: Url,
    pub mode: &'static str,
    pub redirect_uri: String,
}

/// Sign-ins in progress.
#[derive(Default)]
pub struct Flows {
    flows: Mutex<HashMap<String, Arc<Flow>>>,
}
impl Flows {
    pub async fn start(&self, auth: Map<String, Value>, relay_url: &str) -> Result<Started> {
        if !oauth2::uses_browser(&auth) {
            return Err(invalid(text!(
                "This grant type gets its token directly: use Get new access token"
            )));
        }
        self.sweep();
        let callback = oauth2::callback(&auth)?;
        let verifier = oauth2::pkce_verifier(&auth, &rand_bytes::<48>())?;
        let challenge = verifier
            .as_deref()
            .map(|v| oauth2::pkce_challenge(&auth, v));
        let chosen = text(auth.get("state")).trim().to_string();
        let base_state = if chosen.is_empty() {
            hex::encode(rand_bytes::<16>())
        } else {
            chosen
        };
        let (listener, redirect_uri, state, path, mode) = match callback {
            Callback::Loopback(mut url) => {
                // Port 0: any free port, as Google asks of an app on a computer.
                let port = url.port_or_known_default().unwrap_or(80);
                let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
                    .await
                    .map_err(|error| {
                        invalid(text!(
                            "Cannot listen on the Callback URL port {port}: {error}",
                            port,
                            error
                        ))
                    })?;
                if port == 0 {
                    let given = listener
                        .local_addr()
                        .map_err(|error| invalid(Text::verbatim(error.to_string())))?
                        .port();
                    let _ = url.set_port(Some(given));
                }
                let path = url.path().to_string();
                (
                    Some(listener),
                    url.to_string(),
                    base_state,
                    path,
                    "loopback",
                )
            }
            Callback::Relay => {
                let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
                    .await
                    .map_err(|error| invalid(text!("Cannot open a local port: {error}", error)))?;
                let port = listener
                    .local_addr()
                    .map_err(|error| invalid(Text::verbatim(error.to_string())))?
                    .port();
                // The callback page reads the port from the end of `state`.
                let state = format!("{base_state}.{port}");
                (
                    Some(listener),
                    relay_url.to_string(),
                    state,
                    "/callback".to_string(),
                    "relay",
                )
            }
            Callback::Manual(url) => (None, url.to_string(), base_state, String::new(), "manual"),
        };
        let nonce = hex::encode(rand_bytes::<16>());
        let authorization_url = oauth2::authorization_url(
            &auth,
            &redirect_uri,
            &state,
            challenge.as_ref(),
            Some(&nonce),
        )?;
        let (stop, stopped) = watch::channel(false);
        let flow = Arc::new(Flow {
            auth,
            authorization_url: authorization_url.clone(),
            redirect_uri: redirect_uri.clone(),
            verifier,
            state,
            started: Instant::now(),
            returned: Mutex::new(None),
            outcome: Mutex::new(None),
            picked: Mutex::new(Vec::new()),
            stop,
        });
        if let Some(listener) = listener {
            tokio::spawn(serve(listener, path, flow.clone(), stopped));
        }
        let id = uuid::Uuid::new_v4().to_string();
        self.flows
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.clone(), flow);
        Ok(Started {
            id,
            authorization_url,
            mode,
            redirect_uri,
        })
    }
    pub fn get(&self, id: &str) -> Result<Arc<Flow>> {
        self.flows
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .cloned()
            .ok_or_else(|| invalid(text!("This sign-in is no longer in progress")))
    }
    pub fn remove(&self, id: &str) {
        if let Some(flow) = self
            .flows
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id)
        {
            let _ = flow.stop.send(true);
        }
    }
    /// Forgets sign-ins nobody asked about long after they expired.
    fn sweep(&self) {
        self.flows
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, flow| {
                let keep = flow.started.elapsed() < LIFETIME * 2;
                if !keep {
                    let _ = flow.stop.send(true);
                }
                keep
            });
    }
    /// Stops every listener, when the engine stops.
    pub fn close(&self) {
        for flow in self
            .flows
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
        {
            let _ = flow.stop.send(true);
        }
    }
}
