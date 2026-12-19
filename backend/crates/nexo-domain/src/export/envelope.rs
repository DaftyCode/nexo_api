//! The sealed secrets of an exported document (C-03), in its `nexoSecrets` field: encrypted
//! with AES-256-GCM under a key derived from the person's password (PBKDF2-HMAC-SHA256), one
//! salt for the whole export so that an import derives the key once. Postman and the other
//! clients ignore the field. The engine does the cryptography; this is its format.
use crate::{Error, Result, text};
use serde_json::{Value, json};

/// Iterations of PBKDF2 for a new export (OWASP's for PBKDF2-HMAC-SHA256).
pub const ITERATIONS: u32 = 600_000;
/// The most an import accepts, so that a file cannot keep the engine busy.
pub const MAX_ITERATIONS: u32 = 2_000_000;
const MIN_ITERATIONS: u32 = 100_000;

/// The parts of a sealed `nexoSecrets`, read and checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    pub iterations: u32,
    pub salt: String,
    pub nonce: String,
    pub data: String,
}
impl Envelope {
    pub fn to_value(&self) -> Value {
        json!({"nexo": "nexo-secrets", "version": 1,
            "kdf": {"alg": "PBKDF2-HMAC-SHA256", "iterations": self.iterations, "salt": self.salt},
            "alg": "A256GCM", "nonce": self.nonce, "data": self.data})
    }
}

fn is_hex(text: &str, length: std::ops::RangeInclusive<usize>) -> bool {
    length.contains(&text.len())
        && text.len().is_multiple_of(2)
        && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The envelope of a `nexoSecrets` field, or why it cannot be opened.
pub fn read_envelope(value: &Value) -> Result<Envelope> {
    let damaged = || Error::Validation(text!("The secrets of this file are damaged"));
    if value["nexo"] != "nexo-secrets" || value["alg"] != "A256GCM" {
        return Err(damaged());
    }
    if value["version"] != 1 || value["kdf"]["alg"] != "PBKDF2-HMAC-SHA256" {
        return Err(Error::Validation(text!(
            "These secrets were sealed by a newer Nexo: update Nexo to bring them in"
        )));
    }
    let iterations = value["kdf"]["iterations"]
        .as_u64()
        .and_then(|count| u32::try_from(count).ok())
        .filter(|count| (MIN_ITERATIONS..=MAX_ITERATIONS).contains(count))
        .ok_or_else(damaged)?;
    let text = |field: &Value| field.as_str().unwrap_or_default().to_owned();
    let envelope = Envelope {
        iterations,
        salt: text(&value["kdf"]["salt"]),
        nonce: text(&value["nonce"]),
        data: text(&value["data"]),
    };
    let sizes = is_hex(&envelope.salt, 32..=64)
        && is_hex(&envelope.nonce, 24..=24)
        && is_hex(&envelope.data, 34..=64 * 1024 * 1024);
    if sizes { Ok(envelope) } else { Err(damaged()) }
}

/// What an envelope holds: values at their pointers in the document, and vault secrets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SealedContent {
    pub values: Vec<(String, String)>,
    /// Name, value and the hosts it may be sent to.
    pub vault: Vec<(String, String, Vec<String>)>,
}
impl SealedContent {
    pub fn to_value(&self) -> Value {
        json!({
            "values": self.values.iter().map(|(pointer, value)| json!({"pointer": pointer, "value": value})).collect::<Vec<_>>(),
            "vault": self.vault.iter().map(|(name, value, hosts)| json!({"name": name, "value": value, "allowedHosts": hosts})).collect::<Vec<_>>(),
        })
    }
    /// The content of an opened envelope; what is not well formed is left out.
    pub fn read(value: &Value) -> Self {
        let rows = |field: &str| value[field].as_array().cloned().unwrap_or_default();
        let text = |row: &Value, field: &str| row[field].as_str().map(str::to_owned);
        Self {
            values: rows("values")
                .iter()
                .filter_map(|row| Some((text(row, "pointer")?, text(row, "value")?)))
                .filter(|(pointer, _)| pointer.starts_with('/'))
                .collect(),
            vault: rows("vault")
                .iter()
                .filter_map(|row| {
                    let hosts = row["allowedHosts"].as_array().into_iter().flatten();
                    let hosts = hosts.filter_map(|host| host.as_str().map(str::to_owned));
                    Some((text(row, "name")?, text(row, "value")?, hosts.collect()))
                })
                .collect(),
        }
    }
}
