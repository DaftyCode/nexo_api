//! The HTTP APIs of Elasticsearch and OpenSearch (DB-36) with the rules of every connection:
//! a read-only connection only reads; production asks before every change; deleting,
//! emptying or closing an index is confirmed by typing what it names, a wildcard included.
use super::{Application, redacted, sessions::session_name};
use crate::{payloads::DbRestRequestPayload, ports::DataSources};
use nexo_domain::{
    Error, Result, Text,
    rest_api::{RequestKind, classify_request},
    text,
};
use serde_json::{Value, json};

fn refused(message: Text) -> Error {
    Error::Validation(message)
}

impl Application {
    pub(super) async fn rest_request(
        &self,
        sources: &dyn DataSources,
        p: DbRestRequestPayload,
    ) -> Result<Value> {
        let session = self.sql_sessions.get(session_name(&p.session)?)?;
        let class = classify_request(&p.method, &p.path);
        let writes = class.kind == RequestKind::Write;
        let what = format!("{} {}", p.method.trim().to_ascii_uppercase(), p.path.trim());
        if session.read_only && writes {
            return Err(refused(text!(
                "The connection {name} is read-only: Nexo sends only requests that read ({what} is not one)",
                name = session.name,
                what
            )));
        }
        if let Some(name) = &class.confirm {
            let typed = p.confirm_name.as_deref().map(str::trim).unwrap_or_default();
            if typed != name {
                return Err(refused(text!("Type {name} to confirm it", name)));
            }
        }
        if session.rules.confirm_writes && writes && !p.confirm.unwrap_or(false) {
            return Err(refused(text!(
                "The connection {name} asks to confirm each change: confirm {what} first",
                name = session.name,
                what
            )));
        }
        let mut request = json!({"method": p.method, "path": p.path});
        if let Some(body) = p.body.filter(|body| !body.is_null()) {
            request["body"] = body;
        }
        redacted(
            sources.extension(&p.session, "rest.request", request).await,
            &session,
        )
    }
}
