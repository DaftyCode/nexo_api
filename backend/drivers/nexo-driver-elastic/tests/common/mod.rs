//! The driver served over the real protocol, as Nexo's host serves it, against the Elasticsearch
//! and OpenSearch of `tools/nosql-fixture.sh`. Without them (no `NEXO_ELASTIC_HOST`), the tests
//! are skipped.
#![allow(dead_code)]
use async_trait::async_trait;
use nexo_driver_elastic::ElasticDriver;
use nexo_driver_sdk::{
    Client, DriverError, Handler, Peer, Result, methods,
    protocol::{ConnectParams, NetResolveParams, NetResolved, TlsMode, TlsSettings},
    text,
};
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};

/// A host that resolves names as the system does, refuses the addresses it is told to (as an
/// egress policy would), and remembers what the driver asked.
#[derive(Clone, Default)]
pub struct Host {
    pub refused: Arc<Mutex<Vec<String>>>,
    pub asked: Arc<Mutex<Vec<String>>>,
}
#[async_trait]
impl Handler for Host {
    async fn request(&self, method: &str, params: Json) -> Result<Json> {
        if method != methods::NET_RESOLVE {
            return Ok(json!({}));
        }
        let params: NetResolveParams = serde_json::from_value(params).unwrap();
        self.asked.lock().unwrap().push(params.host.clone());
        if self.refused.lock().unwrap().contains(&params.host) {
            return Err(DriverError::network(text!(
                "Destination {host} is blocked by the egress policy",
                host = params.host
            )));
        }
        let addresses = tokio::net::lookup_host((params.host.as_str(), params.port))
            .await
            .map_err(|error| {
                DriverError::network(nexo_driver_sdk::Text::verbatim(error.to_string()))
            })?
            .map(|address| address.to_string())
            .collect();
        Ok(json!(NetResolved { addresses }))
    }
}

/// The driver behind the protocol, in memory, with the host it asks.
pub fn driver_with(host: Host) -> Client {
    let (to_driver, from_host) = tokio::io::duplex(1 << 20);
    let (to_host, from_driver) = tokio::io::duplex(1 << 20);
    tokio::spawn(nexo_driver_sdk::serve(
        ElasticDriver::default(),
        from_host,
        to_host,
    ));
    let (peer, _) = Peer::start(from_driver, to_driver, move |_| host.clone());
    Client::new(peer)
}
pub fn driver() -> Client {
    driver_with(Host::default())
}

pub fn variable(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/// The fixture's Elasticsearch (`ELASTIC`, over HTTP) or OpenSearch (`OPENSEARCH`, over TLS
/// with its demo certificate, so without checking it).
pub fn params(name: &str, server: &str) -> Option<ConnectParams> {
    let opensearch = server == "OPENSEARCH";
    Some(ConnectParams {
        connection: name.into(),
        host: Some(variable("NEXO_ELASTIC_HOST")?),
        port: variable(&format!("NEXO_{server}_PORT"))?.parse().ok(),
        user: variable(&format!("NEXO_{server}_USER")),
        password: variable("NEXO_SEARCH_PASSWORD"),
        tls: TlsSettings {
            mode: if opensearch {
                TlsMode::Require
            } else {
                TlsMode::Disable
            },
            ..TlsSettings::default()
        },
        ..ConnectParams::default()
    })
}

/// A method of an extension, with the connection in its parameters.
pub async fn kv(client: &Client, method: &str, connection: &str, mut params: Json) -> Result<Json> {
    params["connection"] = json!(connection);
    client.call(method, &params).await
}

/// Skips a test without the server, saying so.
#[macro_export]
macro_rules! fixture {
    ($expression:expr) => {
        match $expression {
            Some(value) => value,
            None => {
                eprintln!("skipped: start tools/nosql-fixture.sh and export its variables");
                return;
            }
        }
    };
}
