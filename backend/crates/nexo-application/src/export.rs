//! Exports with the values of variables and the secrets the person chooses (C-03), and the
//! vault secrets an import brings. The plan lists what may go, never a value; the build
//! empties what was not chosen and has the engine seal the chosen secrets with the person's
//! password. Vault secrets come from the vault here and go back to it on import: their
//! values never reach the interface.
use crate::{Application, environments::Sender, operations::Operation};
use nexo_domain::{
    Document, DocumentId, DocumentKind, Error, Result, WorkspaceId,
    export::{self, Exported, SealedContent},
    hosts::AllowedHosts,
    text,
};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

fn strings(payload: &Map<String, Value>, field: &str) -> Vec<String> {
    let values = payload
        .get(field)
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    values
        .filter_map(|value| value.as_str().map(str::to_owned))
        .collect()
}

impl Application {
    /// `export.plan` and `export.build`; `export.seal` is the engine's, asked only here.
    pub(crate) async fn export(
        &self,
        operation: Operation,
        payload: Map<String, Value>,
    ) -> Result<Value> {
        if !matches!(operation, Operation::ExportPlan | Operation::ExportBuild) {
            return Err(Error::Validation(text!("This operation is Nexo's own")));
        }
        let workspace = WorkspaceId::parse(
            payload
                .get("workspace")
                .and_then(Value::as_str)
                .unwrap_or(""),
        )?;
        let documents = self
            .exported(&workspace, &strings(&payload, "documents"))
            .await?;
        let items = self.export_items(&documents).await?;
        if operation == Operation::ExportPlan {
            return Ok(json!({ "items": items }));
        }
        let include: HashSet<String> = strings(&payload, "include").into_iter().collect();
        let password = payload
            .get("password")
            .and_then(Value::as_str)
            .unwrap_or("");
        self.build_export(documents, &items, &include, password)
            .await
    }

    /// The documents of the workspace to export: collections, environments and globals.
    async fn exported(&self, workspace: &WorkspaceId, ids: &[String]) -> Result<Vec<Document>> {
        if ids.is_empty() || ids.len() > 1000 {
            return Err(Error::Validation(text!("Choose what to export")));
        }
        let mut documents = Vec::new();
        for id in ids {
            let document = self.workspaces.document(&DocumentId::parse(id)?).await?;
            let exportable = matches!(
                document.kind,
                DocumentKind::Collection | DocumentKind::Environment | DocumentKind::Globals
            );
            if document.workspace_id != *workspace || !exportable {
                return Err(Error::NotFound);
            }
            documents.push(document);
        }
        Ok(documents)
    }

    /// What may go with the documents; a vault secret only when the vault has it.
    async fn export_items(&self, documents: &[Document]) -> Result<Vec<export::Item>> {
        let ids: Vec<String> = documents.iter().map(|d| d.id.to_string()).collect();
        let exported: Vec<Exported<'_>> = documents
            .iter()
            .zip(&ids)
            .map(|(document, id)| Exported {
                id,
                kind: document.kind.as_str(),
                value: &document.value,
            })
            .collect();
        let stored: HashSet<String> = self
            .secrets
            .secrets()
            .await?
            .into_iter()
            .map(|secret| secret.name)
            .collect();
        Ok(export::plan(&exported)
            .into_iter()
            .filter(|item| item.origin != "vault" || stored.contains(&item.label))
            .collect())
    }

    async fn build_export(
        &self,
        documents: Vec<Document>,
        items: &[export::Item],
        include: &HashSet<String>,
        password: &str,
    ) -> Result<Value> {
        let hosts: HashMap<String, Vec<String>> = self
            .secrets
            .secrets()
            .await?
            .into_iter()
            .map(|secret| (secret.name, secret.allowed_hosts))
            .collect();
        let mut built = Vec::new();
        let mut contents = Vec::new();
        for document in documents {
            let id = document.id.to_string();
            let mine: Vec<export::Item> = items
                .iter()
                .filter(|item| item.document == id)
                .cloned()
                .collect();
            let mut value = document.value;
            let sealed = export::apply(&mut value, &mine, include);
            let mut content = SealedContent {
                values: sealed.values,
                vault: Vec::new(),
            };
            for name in sealed.vault {
                let secret = self.secrets.resolve(&name).await?;
                let allowed = hosts.get(&name).cloned().unwrap_or_default();
                content.vault.push((name, secret, allowed));
            }
            let empty = content.values.is_empty() && content.vault.is_empty();
            contents.push(if empty {
                Value::Null
            } else {
                content.to_value()
            });
            built.push(json!({"id": id, "kind": document.kind.as_str(),
                "name": document.name, "value": value}));
        }
        if contents.iter().any(|content| !content.is_null()) {
            if password.is_empty() {
                return Err(Error::Validation(text!(
                    "Write a password to seal the secrets"
                )));
            }
            let sealed = self
                .executor
                .execute(
                    Operation::ExportSeal,
                    json!({"password": password, "contents": contents}),
                )
                .await?;
            let envelopes = sealed["envelopes"].as_array().cloned().unwrap_or_default();
            for (document, envelope) in built.iter_mut().zip(envelopes) {
                if !envelope.is_null() {
                    document["value"]["nexoSecrets"] = envelope;
                }
            }
        }
        Ok(json!({ "documents": built }))
    }

    /// `import`: the engine reads the file and opens its sealed secrets with the password;
    /// the vault secrets they bring go to the vault, and those the vault already has with
    /// another value stay as they were (`secretsKept`).
    pub(crate) async fn import(&self, payload: Map<String, Value>) -> Result<Value> {
        let mut answer = self
            .engine(Operation::Import, payload, Sender::Person)
            .await?;
        let Some(vault) = answer
            .as_object_mut()
            .and_then(|answer| answer.remove("vault"))
        else {
            return Ok(answer);
        };
        let mut kept = Vec::new();
        let mut added = 0;
        for (name, value, allowed) in SealedContent::read(&json!({ "vault": vault })).vault {
            if export::is_personal_secret(&name) {
                continue;
            }
            match self.secrets.resolve(&name).await {
                Ok(existing) if existing == value => {}
                Ok(_) => kept.push(name),
                Err(_) => {
                    let allowed = AllowedHosts::parse(&allowed)?;
                    self.secrets
                        .put(&name, Some(&value), Some(&allowed))
                        .await?;
                    added += 1;
                }
            }
        }
        answer["secretsAdded"] = json!(added);
        if !kept.is_empty() {
            answer["secretsKept"] = json!(kept);
        }
        Ok(answer)
    }
}

#[cfg(test)]
mod tests;
