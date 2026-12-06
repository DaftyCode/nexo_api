//! Database modules: every database engine is a driver in its own process, a separate
//! executable that Nexo does not carry. This crate starts those processes and talks to them
//! with the protocol of `nexo-driver-sdk`.
//!
//! - A driver gets no arguments and an almost empty environment. Secrets reach it only in
//!   the `connect` message.
//! - A driver never resolves a name: it asks, and [`DriverHost`] answers with the addresses
//!   the egress policy and the connection's secrets allow.
//! - What a driver writes to its log, and the errors it answers, are shown without the
//!   secrets of its connections.
//! - A driver stops with Nexo: it ends when its input does, and is killed if it does not.
//! - A module is installed only when its files have the hashes of the manifest that travels
//!   inside Nexo, and its driver is checked again before every start.
//!
//! The design is in `docs/ARCHITECTURE.md`, section "Database modules".

mod catalog;
mod connections;
mod datasources;
mod documents;
mod download;
mod host;
mod local_ai;
mod modules;
mod process;
mod redact;
mod resolve;
mod store;

pub use catalog::{Manifest, ModuleEntry, executable_name};
pub use connections::{ConnectionSettings, Destination};
pub use documents::Documents;
pub use host::{DriverHost, Executables, Folder, HostConfig, LogSink, NoModules};
pub use local_ai::{LocalModels, Probe, SystemProbe};
pub use modules::Modules;
pub use store::{ModuleStore, StoreConfig};

/// What a driver said, with the template and values it wrote it from: the server's own
/// words come without them and are shown as they are.
pub(crate) fn driver_text(error: &nexo_driver_sdk::DriverError) -> nexo_domain::Text {
    nexo_domain::Text::from_parts(error.message.clone(), error.template.clone(), &error.params)
}

/// A message of Nexo as a driver error carries it.
pub(crate) fn sdk_text(text: &nexo_domain::Text) -> nexo_driver_sdk::Text {
    serde_json::from_value(text.json())
        .unwrap_or_else(|_| nexo_driver_sdk::Text::verbatim(text.as_str()))
}
