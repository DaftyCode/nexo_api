//! MONGODB-OIDC: the person signs in with the identity provider the server names, in the
//! browser, through Nexo. The driver never signs in: when a server asks for a token, it asks
//! the host (`auth.token`), which gives the one it keeps, renewed if needed, or answers that
//! the person must sign in.
use super::DatabaseConnection;
use crate::error::{Error, Result};
use mongodb::{
    BoxFuture,
    bson::{Bson, Document},
    error::Error as LibraryError,
    options::{
        Credential, ServerAddress,
        oidc::{Callback, CallbackContext, IdpServerResponse},
    },
};
use nexo_driver_sdk::{DriverError, HostLink, auth::TokenParams, text};
use std::{
    net::IpAddr,
    sync::{Arc, Mutex, PoisonError},
};

/// The mechanism property naming the servers trusted with the sign-in.
const ALLOWED_HOSTS: &str = "ALLOWED_HOSTS";
/// The mechanism property of workload identities (Azure, GCP, Kubernetes).
const ENVIRONMENT: &str = "ENVIRONMENT";

/// Checks a connection that signs in with MONGODB-OIDC and, when the person trusts its
/// servers, lets them receive the sign-in. Otherwise the library gives it only to MongoDB
/// Atlas and this computer.
pub(super) fn prepare(
    credential: &mut Credential,
    connection: &DatabaseConnection,
    hosts: &[ServerAddress],
) -> Result<()> {
    if connection
        .password
        .as_deref()
        .is_some_and(|p| !p.is_empty())
    {
        return Err(Error::Validation(text!(
            "MONGODB-OIDC signs in with your identity provider, not with a password: leave the password empty"
        )));
    }
    let properties = credential
        .mechanism_properties
        .get_or_insert_with(Document::new);
    if let Ok(environment) = properties.get_str(ENVIRONMENT) {
        return Err(Error::Validation(text!(
            "Nexo signs in to MONGODB-OIDC in the browser; the {environment} environment (workload identity) is not supported",
            environment
        )));
    }
    if connection.oidc_trusted {
        let trusted = trusted_hosts(hosts).into_iter().map(Bson::String).collect();
        properties.insert(ALLOWED_HOSTS, Bson::Array(trusted));
    } else if properties.is_empty() {
        // Without properties the library uses its own list of trusted servers.
        credential.mechanism_properties = None;
    }
    Ok(())
}

/// The servers a trusted connection gives its sign-in to: each server of its URI and the
/// others of its domain, the members a replica set announces.
pub(super) fn trusted_hosts(hosts: &[ServerAddress]) -> Vec<String> {
    let mut trusted: Vec<String> = Vec::new();
    for address in hosts {
        let ServerAddress::Tcp { host, .. } = address else {
            continue;
        };
        let host = host.trim_matches(['[', ']']).to_ascii_lowercase();
        let mut patterns = vec![host.clone()];
        if host.parse::<IpAddr>().is_err()
            && let Some((_, domain)) = host.split_once('.')
            && domain.contains('.')
        {
            patterns.push(format!("*.{domain}"));
        }
        for pattern in patterns {
            if !trusted.contains(&pattern) {
                trusted.push(pattern);
            }
        }
    }
    trusted
}

/// What the library calls when a server asks for a token: the host's answer, or its error
/// as it came, so the interface learns where the person must sign in.
pub fn callback(link: HostLink, connection: &DatabaseConnection) -> Callback {
    let name = connection.name.clone();
    let id_token = connection.oidc_id_token;
    // The library asks again only when the server no longer accepts the token it was given.
    let given: Arc<Mutex<Option<String>>> = Arc::default();
    Callback::human(
        move |context: CallbackContext| -> BoxFuture<'static, mongodb::error::Result<IdpServerResponse>> {
            let (link, name, given) = (link.clone(), name.clone(), given.clone());
            Box::pin(async move {
                let Some(provider) = context.idp_info else {
                    return Err(LibraryError::custom(DriverError::auth(text!(
                        "The server did not name the identity provider to sign in with"
                    ))));
                };
                let refused = given.lock().unwrap_or_else(PoisonError::into_inner).clone();
                let params = TokenParams {
                    connection: name,
                    issuer: provider.issuer,
                    client_id: provider.client_id,
                    scopes: provider.request_scopes.unwrap_or_default(),
                    id_token,
                    refused,
                };
                let token = link.token(&params).await.map_err(LibraryError::custom)?;
                *given.lock().unwrap_or_else(PoisonError::into_inner) = Some(token.id);
                Ok(IdpServerResponse::builder()
                    .access_token(token.token)
                    .build())
            })
        },
    )
}
