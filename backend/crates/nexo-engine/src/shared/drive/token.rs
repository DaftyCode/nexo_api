//! The token Nexo reaches Drive with (shared/cloud.rs keeps and renews it), and what each
//! refusal of Drive means.
use super::super::cloud::{CloudClient, refusal_of};
use super::google::{self, Client};
use nexo_domain::Error;
use serde_json::{Map, Value};

impl CloudClient for Client {
    fn token_name(&self) -> String {
        Client::token_name(self)
    }
    fn refresh_settings(&self) -> Map<String, Value> {
        Client::refresh_settings(self)
    }
    fn sign_in_again(&self) -> Error {
        google::sign_in_again()
    }
}

/// The body of a refusal, to tell its reason; empty when it cannot be read.
pub(super) async fn refusal(response: reqwest::Response) -> Error {
    let (status, body) = refusal_of(response).await;
    google::refused(status, &body)
}
