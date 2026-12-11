//! What the host answers a driver: the addresses it may connect to, whether it may reach a
//! server it connects to by name, and its log lines.
use crate::{
    connections::{Connections, Destination},
    host::LogSink,
    redact::Secrets,
};
use async_trait::async_trait;
use nexo_application::ports::{
    ConnectionRoute, IdentityToken, IdentityTokenRequest, IdentityTokens, NetworkPolicy,
};
use nexo_domain::{Text, text};
use nexo_driver_sdk::{
    DriverError, Handler, Result,
    auth::{Token, TokenParams},
    methods,
    protocol::{LogParams, NetResolveParams, NetResolved},
};
use serde_json::{Value, json};
use std::sync::Arc;

pub(crate) struct Answers {
    pub module: String,
    pub network: Arc<dyn NetworkPolicy>,
    pub connections: Arc<Connections>,
    pub secrets: Arc<Secrets>,
    pub log: LogSink,
    /// Where the tokens of identity providers come from (`auth.token`).
    pub identity: Option<Arc<dyn IdentityTokens>>,
}

impl Answers {
    /// The loopback port that reaches the server through the connection's route: the one
    /// already open for it, or a new one (the server is reached once through the route now).
    async fn forward(
        &self,
        params: &NetResolveParams,
        route: &ConnectionRoute,
    ) -> std::result::Result<std::net::SocketAddr, Text> {
        let (connection, host, port) = (&params.connection, &params.host, params.port);
        if let Some(address) = self.connections.forwarded(connection, host, port) {
            return Ok(address);
        }
        let forward = self
            .network
            .forward(route, host, port)
            .await
            .map_err(|error| error.text())?;
        Ok(self
            .connections
            .keep_forward(connection, host, port, forward))
    }
}

impl Answers {
    /// `auth.token`: a token of the identity provider the connection's server signs in with
    /// (MONGODB-OIDC), kept by the engine; or an `auth` error whose detail says where the
    /// person must sign in. The token joins the secrets kept out of the driver's log.
    async fn token(&self, params: Value) -> Result<Value> {
        let params: TokenParams = serde_json::from_value(params).map_err(|error| {
            DriverError::invalid(nexo_driver_sdk::text!("Invalid request: {error}", error))
        })?;
        self.connections
            .secret_hosts(&params.connection, &self.module)
            .ok_or_else(|| DriverError::invalid(nexo_driver_sdk::text!("Unknown connection")))?;
        let Some(identity) = &self.identity else {
            return Err(DriverError::unsupported(nexo_driver_sdk::text!(
                "Nexo keeps no identity provider tokens here"
            )));
        };
        let request = IdentityTokenRequest {
            issuer: params.issuer,
            client_id: params.client_id,
            scopes: params.scopes,
            id_token: params.id_token,
            refused: params.refused,
        };
        match identity.identity_token(request).await {
            Ok(IdentityToken::Token { id, value }) => {
                self.secrets.add(Some(&value));
                Ok(json!(Token { id, token: value }))
            }
            Ok(IdentityToken::SignIn(sign_in)) => Err(DriverError::auth(nexo_driver_sdk::text!(
                "Sign in with {issuer} to use this connection",
                issuer = sign_in.issuer.clone()
            ))
            .with_detail(json!({ "oidc": sign_in }))),
            Err(error) => Err(DriverError::invalid(crate::sdk_text(&error.text()))),
        }
    }
}

#[async_trait]
impl Handler for Answers {
    async fn request(&self, method: &str, params: Value) -> Result<Value> {
        if method == methods::AUTH_TOKEN {
            return self.token(params).await;
        }
        if method != methods::NET_RESOLVE && method != methods::NET_CHECK {
            return Err(DriverError::unsupported(nexo_driver_sdk::text!(
                "The host does not answer {method}",
                method
            )));
        }
        let params: NetResolveParams = serde_json::from_value(params).map_err(|error| {
            DriverError::invalid(nexo_driver_sdk::text!("Invalid request: {error}", error))
        })?;
        // Only for a connection this driver was asked to open: a driver cannot use the
        // host to look at the network on its own.
        let (secret_hosts, route) = self
            .connections
            .secret_hosts(&params.connection, &self.module)
            .ok_or_else(|| DriverError::invalid(nexo_driver_sdk::text!("Unknown connection")))?;
        let refused = |reason: Text| {
            self.connections.record(
                &params.connection,
                Destination {
                    host: params.host.clone(),
                    port: params.port,
                    allowed: false,
                    addresses: Vec::new(),
                    reason: Some(reason.to_string()),
                    reason_text: Some(reason.json()),
                },
            );
            DriverError::network(crate::sdk_text(&reason))
        };
        for (secret, hosts) in &secret_hosts {
            if !hosts.allows(&params.host) {
                // `net.check` answers as the MongoDB adapter always did; the driver adds
                // which server it is.
                return Err(refused(if method == methods::NET_CHECK {
                    text!(
                        "secret {secret} cannot be sent to {host}",
                        secret,
                        host = params.host
                    )
                } else {
                    text!(
                        "The secret {secret} may not be sent to {host}: it is not among its allowed domains",
                        secret,
                        host = params.host
                    )
                }));
            }
        }
        if method == methods::NET_CHECK {
            // The driver's library connects by name: the name is checked as it would be
            // reached, directly or as the far side of the route resolves it.
            let checked = if route.is_direct() {
                self.network
                    .check_destination(&params.host, params.port)
                    .await
            } else {
                self.network
                    .check_routed_destination(&params.host, params.port)
                    .await
            };
            checked.map_err(|error| refused(error.text()))?;
            self.connections.record(
                &params.connection,
                Destination {
                    host: params.host.clone(),
                    port: params.port,
                    allowed: true,
                    addresses: Vec::new(),
                    reason: None,
                    reason_text: None,
                },
            );
            return Ok(json!({}));
        }
        let addresses: Vec<String> = if route.is_direct() {
            self.network
                .resolve_destination(&params.host, params.port)
                .await
                .map_err(|error| refused(error.text()))?
                .iter()
                .map(ToString::to_string)
                .collect()
        } else {
            // Through its proxy or tunnel: a loopback port the host relays from.
            vec![
                self.forward(&params, &route)
                    .await
                    .map_err(refused)?
                    .to_string(),
            ]
        };
        self.connections.record(
            &params.connection,
            Destination {
                host: params.host.clone(),
                port: params.port,
                allowed: true,
                addresses: addresses.clone(),
                reason: None,
                reason_text: None,
            },
        );
        Ok(json!(NetResolved { addresses }))
    }

    async fn notification(&self, method: &str, params: Value) {
        if method != methods::LOG {
            return;
        }
        if let Ok(line) = serde_json::from_value::<LogParams>(params) {
            (self.log)(&self.module, &line.level, &self.secrets.text(&line.message));
        }
    }
}

#[cfg(test)]
mod tests;
