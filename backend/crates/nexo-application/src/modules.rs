//! The operations on the database modules. They are not about a workspace: a module serves
//! every workspace on this computer.
use crate::{Application, operations::Operation};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use nexo_domain::{Error, Result, text};
use serde_json::{Map, Value};

/// The largest module file accepted from the person, as the releases publish it.
const MAX_FILE: usize = 32 * 1024 * 1024;

fn answer(value: impl serde::Serialize) -> Result<Value> {
    serde_json::to_value(value)
        .map_err(|error| Error::Infrastructure(nexo_domain::Text::verbatim(error.to_string())))
}

impl Application {
    pub(crate) async fn module(
        &self,
        operation: Operation,
        payload: &Map<String, Value>,
    ) -> Result<Value> {
        let modules = self
            .modules
            .as_ref()
            .ok_or_else(|| Error::Unavailable(text!("Database modules are not available here")))?;
        let id = payload
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        match operation {
            Operation::ModulesList => answer(modules.modules().await?),
            Operation::ModulesInstall => answer(modules.install(id).await?),
            Operation::ModulesProgress => answer(modules.progress(id).await?),
            Operation::ModulesRemove => {
                modules.remove(id).await?;
                Ok(Value::Object(Map::new()))
            }
            Operation::ModulesInstallFile => {
                let text = payload
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if text.len() > MAX_FILE / 3 * 4 + 4 {
                    return Err(Error::Validation(text!(
                        "A module file has at most {value} MB",
                        value = MAX_FILE / 1024 / 1024
                    )));
                }
                let content = STANDARD
                    .decode(text.trim())
                    .map_err(|_| Error::Validation(text!("The module file is not valid base64")))?;
                answer(modules.install_file(content).await?)
            }
            _ => Err(Error::Validation(text!(
                "{operation} is not an operation of the database modules",
                operation
            ))),
        }
    }
}
