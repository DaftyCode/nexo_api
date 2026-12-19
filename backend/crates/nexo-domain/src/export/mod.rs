//! Exports with the values of variables and the secrets a person chooses (C-03). An export
//! lists what it may carry: the values of variables (of environments, globals, collections
//! and folders), the credentials of authorizations and credential headers, and the vault
//! secrets a document names (`{{vault:name}}`), never the personal ones (tokens, sign-ins,
//! team keys, connections). What is not chosen leaves with its name and an empty value; a
//! chosen secret leaves the text and goes, sealed with a password, next to its document.
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashSet;

mod envelope;
mod names;
pub use envelope::{Envelope, ITERATIONS, MAX_ITERATIONS, SealedContent, read_envelope};
pub use names::{
    AUTH_TYPES, SECRET_AUTH_KEYS, SENSITIVE_HEADERS, is_personal_secret, is_reference,
    sensitive_name,
};
use names::{SCRIPT_FIELDS, holds_value};

/// The two groups an export asks about, each off unless the person turns it on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Variable,
    Secret,
}

/// Something an export may carry, without its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    /// `<document>#<pointer>`, or `vault:<name>`.
    pub id: String,
    pub document: String,
    pub group: Group,
    /// `variable`, `auth`, `header` or `vault`.
    pub origin: &'static str,
    /// The name of the variable, row or header, or of the vault secret.
    pub label: String,
    /// The folders and request it is in, from the collection down; empty at the top.
    pub place: Vec<String>,
    #[serde(skip)]
    pub pointer: Option<String>,
}

/// A document to export: its id, kind and value.
pub struct Exported<'a> {
    pub id: &'a str,
    pub kind: &'a str,
    pub value: &'a Value,
}

struct Walk<'a> {
    document: &'a str,
    items: Vec<Item>,
}
impl Walk<'_> {
    fn row(
        &mut self,
        row: &Value,
        pointer: &str,
        origin: &'static str,
        group: Group,
        place: &[String],
    ) {
        if !row["value"].as_str().is_some_and(holds_value) {
            return;
        }
        let pointer = format!("{pointer}/value");
        self.items.push(Item {
            id: format!("{}#{pointer}", self.document),
            document: self.document.to_owned(),
            group,
            origin,
            label: row["key"].as_str().unwrap_or_default().to_owned(),
            place: place.to_vec(),
            pointer: Some(pointer),
        });
    }
    fn variables(&mut self, rows: &Value, pointer: &str, place: &[String]) {
        for (index, row) in rows.as_array().into_iter().flatten().enumerate() {
            let secret = row["type"] == "secret"
                || row["secret"] == true
                || sensitive_name(row["key"].as_str().unwrap_or_default());
            let group = if secret {
                Group::Secret
            } else {
                Group::Variable
            };
            self.row(row, &format!("{pointer}/{index}"), "variable", group, place);
        }
    }
    fn auth(&mut self, auth: &Value, pointer: &str, place: &[String]) {
        let Some(kind) = auth["type"]
            .as_str()
            .filter(|kind| AUTH_TYPES.contains(kind))
        else {
            return;
        };
        for (index, row) in auth[kind].as_array().into_iter().flatten().enumerate() {
            let key = row["key"].as_str().unwrap_or_default();
            if SECRET_AUTH_KEYS.contains(&key) || (kind == "hawk" && key == "key") {
                let at = format!("{pointer}/{kind}/{index}");
                self.row(row, &at, "auth", Group::Secret, place);
            }
        }
    }
    fn items(&mut self, items: &Value, pointer: &str, place: &[String]) {
        for (index, item) in items.as_array().into_iter().flatten().enumerate() {
            let at = format!("{pointer}/{index}");
            let mut here = place.to_vec();
            here.push(item["name"].as_str().unwrap_or_default().to_owned());
            if item["item"].is_array() {
                self.variables(&item["variable"], &format!("{at}/variable"), &here);
                self.auth(&item["auth"], &format!("{at}/auth"), &here);
                self.items(&item["item"], &format!("{at}/item"), &here);
                continue;
            }
            let request = &item["request"];
            self.auth(&request["auth"], &format!("{at}/request/auth"), &here);
            for (row, header) in request["header"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
            {
                let key = header["key"]
                    .as_str()
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                if SENSITIVE_HEADERS.contains(&key.as_str()) {
                    let at = format!("{at}/request/header/{row}");
                    self.row(header, &at, "header", Group::Secret, &here);
                }
            }
        }
    }
}

/// The vault secrets a value names outside its scripts, in the order they appear.
pub fn vault_names(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::String(text) => {
            let mut rest = text.as_str();
            while let Some(start) = rest.find("{{vault:") {
                let after = &rest[start + 8..];
                let Some(end) = after.find("}}") else { break };
                let name = after[..end].trim().to_owned();
                if !name.is_empty() && !found.contains(&name) {
                    found.push(name);
                }
                rest = &after[end..];
            }
        }
        Value::Array(items) => items.iter().for_each(|item| vault_names(item, found)),
        Value::Object(fields) => fields
            .iter()
            .filter(|(key, _)| !SCRIPT_FIELDS.contains(&key.as_str()))
            .for_each(|(_, item)| vault_names(item, found)),
        _ => {}
    }
}

/// What an export of these documents may carry; a vault secret is listed once, with the
/// first document that names it.
pub fn plan(documents: &[Exported<'_>]) -> Vec<Item> {
    let mut items = Vec::new();
    let mut named = Vec::new();
    for document in documents {
        let mut walk = Walk {
            document: document.id,
            items: Vec::new(),
        };
        match document.kind {
            "environment" | "globals" => walk.variables(&document.value["values"], "/values", &[]),
            "collection" => {
                walk.variables(&document.value["variable"], "/variable", &[]);
                walk.auth(&document.value["auth"], "/auth", &[]);
                walk.items(&document.value["item"], "/item", &[]);
            }
            _ => {}
        }
        items.extend(walk.items);
        let mut names = Vec::new();
        vault_names(document.value, &mut names);
        for name in names {
            if is_personal_secret(&name) || named.contains(&name) {
                continue;
            }
            named.push(name.clone());
            items.push(Item {
                id: format!("vault:{name}"),
                document: document.id.to_owned(),
                group: Group::Secret,
                origin: "vault",
                label: name,
                place: Vec::new(),
                pointer: None,
            });
        }
    }
    items
}

/// What leaves sealed with a document: its chosen secret values, at their pointers, and the
/// names of the chosen vault secrets.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Sealed {
    pub values: Vec<(String, String)>,
    pub vault: Vec<String>,
}
impl Sealed {
    pub fn is_empty(&self) -> bool {
        self.values.is_empty() && self.vault.is_empty()
    }
}

/// Prepares a document for its export: a value not chosen is emptied, a chosen secret is
/// emptied too and kept in what is sealed; chosen values of variables stay in the clear.
pub fn apply(value: &mut Value, items: &[Item], include: &HashSet<String>) -> Sealed {
    let mut sealed = Sealed::default();
    for item in items {
        let chosen = include.contains(&item.id);
        let Some(pointer) = &item.pointer else {
            if chosen {
                sealed.vault.push(item.label.clone());
            }
            continue;
        };
        if chosen && item.group == Group::Variable {
            continue;
        }
        if let Some(slot) = value.pointer_mut(pointer).filter(|slot| slot.is_string()) {
            let text = std::mem::replace(slot, json!(""));
            if chosen {
                sealed.values.push((
                    pointer.clone(),
                    text.as_str().unwrap_or_default().to_owned(),
                ));
            }
        }
    }
    sealed
}

#[cfg(test)]
mod tests;
