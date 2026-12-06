//! The extensions of the engines that are not relational as the application sees them: the
//! `keyvalue` methods (DB-35) and `rest.request` (DB-36), each one relayed to the session's
//! driver with its own message, read here so a wrong field is refused.
use super::messages::{database_error, to_json};
use crate::Modules;
use nexo_domain::{Error, Result, Text, text};
use nexo_driver_sdk::{keyvalue, rest};
use serde::Serialize;
use serde_json::{Value, json};

impl Modules {
    /// A request of the application sent to the session's driver as its own message (read,
    /// so a wrong field is refused here, with the session as its connection), and its answer.
    pub(super) async fn relay<P, R>(
        &self,
        session: &str,
        method: &str,
        mut request: Value,
        what: Text,
    ) -> Result<Value>
    where
        P: serde::de::DeserializeOwned + Serialize + Send + Sync,
        R: serde::de::DeserializeOwned + Serialize,
    {
        request["connection"] = json!(session);
        let params: P = serde_json::from_value(request)
            .map_err(|error| Error::Validation(text!("Invalid {what}: {error}", what, error)))?;
        let answer: R = self
            .host()
            .call(session, method, &params)
            .await
            .map_err(database_error)?;
        to_json(answer)
    }

    pub(super) async fn extension_relay(
        &self,
        session: &str,
        method: &str,
        request: Value,
    ) -> Result<Value> {
        use keyvalue::methods as kv;
        match method {
            kv::SCAN => {
                self.relay::<keyvalue::ScanParams, keyvalue::ScanResult>(
                    session,
                    method,
                    request,
                    text!("scan"),
                )
                .await
            }
            kv::GET => {
                self.relay::<keyvalue::GetParams, keyvalue::KeyValue>(
                    session,
                    method,
                    request,
                    text!("key"),
                )
                .await
            }
            kv::WRITE => {
                self.relay::<keyvalue::WriteParams, keyvalue::Written>(
                    session,
                    method,
                    request,
                    text!("change"),
                )
                .await
            }
            kv::COMMAND => {
                self.relay::<keyvalue::CommandParams, keyvalue::Reply>(
                    session,
                    method,
                    request,
                    text!("command"),
                )
                .await
            }
            kv::SUBSCRIBE => {
                self.relay::<keyvalue::SubscribeParams, keyvalue::Subscribed>(
                    session,
                    method,
                    request,
                    text!("subscription"),
                )
                .await
            }
            kv::EVENTS => {
                self.relay::<keyvalue::EventsParams, keyvalue::Events>(
                    session,
                    method,
                    request,
                    text!("request"),
                )
                .await
            }
            kv::UNSUBSCRIBE => {
                self.relay::<keyvalue::UnsubscribeParams, Value>(
                    session,
                    method,
                    request,
                    text!("request"),
                )
                .await
            }
            rest::methods::REQUEST => {
                self.relay::<rest::RestRequest, rest::RestResponse>(
                    session,
                    method,
                    request,
                    text!("request"),
                )
                .await
            }
            other => Err(Error::Validation(text!("Unknown method {other}", other))),
        }
    }
}
