//! The secrets an export carries (C-03): sealed with the person's password when the
//! application builds the export (`export.seal`), and opened when the file is imported with
//! it. The key comes from PBKDF2-HMAC-SHA256 with one salt for the whole export, so an import
//! derives it once; each document has its own nonce. Opening puts each value at its pointer
//! in its document and hands the vault secrets to the application, which keeps them.
use crate::{hex, vault::rand_bytes};
use aws_lc_rs::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    pbkdf2,
};
use nexo_domain::{
    Error, Result, Text,
    export::{Envelope, ITERATIONS, SealedContent, read_envelope},
    text,
};
use serde_json::{Value, json};
use std::{collections::HashMap, num::NonZeroU32};

/// What the sealed secrets are bound to: they open only as the secrets of an export.
const ASSOCIATED: &[u8] = b"nexo-secrets/1";
/// The longest password Nexo takes.
const MAX_PASSWORD: usize = 1024;
/// The most keys one import derives: Nexo seals an export with one salt, and a file with
/// many would keep the import deriving for minutes.
const MAX_KEYS: usize = 4;

fn key(password: &str, salt: &[u8], iterations: u32) -> Result<LessSafeKey> {
    let mut bytes = [0u8; 32];
    let iterations = NonZeroU32::new(iterations).ok_or_else(wrong)?;
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        iterations,
        salt,
        password.as_bytes(),
        &mut bytes,
    );
    let unbound = UnboundKey::new(&AES_256_GCM, &bytes)
        .map_err(|_| Error::Infrastructure(text!("AES-256-GCM is unavailable")))?;
    Ok(LessSafeKey::new(unbound))
}
fn wrong() -> Error {
    Error::Validation(text!("The password does not open the secrets of this file"))
}
fn password(payload: &Value) -> Result<Option<&str>> {
    match payload["password"].as_str() {
        None | Some("") => Ok(None),
        Some(text) if text.len() > MAX_PASSWORD => Err(Error::Validation(text!(
            "The password can have at most 1024 characters"
        ))),
        Some(text) => Ok(Some(text)),
    }
}

/// `export.seal`: each content of `contents` (or `null`) sealed with `password`, one salt
/// for them all.
pub fn seal(payload: &Value) -> Result<Value> {
    let password = password(payload)?
        .ok_or_else(|| Error::Validation(text!("Write a password to seal the secrets")))?;
    let salt: [u8; 16] = rand_bytes();
    let key = key(password, &salt, ITERATIONS)?;
    let contents = payload["contents"].as_array().cloned().unwrap_or_default();
    let envelopes = contents
        .iter()
        .map(|content| {
            if content.is_null() {
                return Ok(Value::Null);
            }
            let nonce: [u8; 12] = rand_bytes();
            let mut data = serde_json::to_vec(&SealedContent::read(content).to_value())
                .map_err(|error| Error::Infrastructure(Text::verbatim(error.to_string())))?;
            key.seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(ASSOCIATED),
                &mut data,
            )
            .map_err(|_| Error::Infrastructure(text!("The secrets could not be sealed")))?;
            Ok(Envelope {
                iterations: ITERATIONS,
                salt: hex::encode(salt),
                nonce: hex::encode(nonce),
                data: hex::encode(data),
            }
            .to_value())
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({ "envelopes": envelopes }))
}

/// Opens envelopes with one password, deriving each salt's key once.
struct Opener<'a> {
    password: &'a str,
    keys: HashMap<(String, u32), LessSafeKey>,
}
impl Opener<'_> {
    fn open(&mut self, envelope: &Envelope) -> Result<SealedContent> {
        let id = (envelope.salt.clone(), envelope.iterations);
        if !self.keys.contains_key(&id) {
            if self.keys.len() == MAX_KEYS {
                return Err(Error::Validation(text!(
                    "The secrets of this file are damaged"
                )));
            }
            let salt = hex::decode(&envelope.salt).ok_or_else(wrong)?;
            self.keys
                .insert(id.clone(), key(self.password, &salt, envelope.iterations)?);
        }
        let nonce = hex::decode(&envelope.nonce).ok_or_else(wrong)?;
        let nonce = Nonce::try_assume_unique_for_key(&nonce).map_err(|_| wrong())?;
        let mut data = hex::decode(&envelope.data).ok_or_else(wrong)?;
        let plain = self.keys[&id]
            .open_in_place(nonce, Aad::from(ASSOCIATED), &mut data)
            .map_err(|_| wrong())?;
        let content: Value = serde_json::from_slice(plain).map_err(|_| wrong())?;
        Ok(SealedContent::read(&content))
    }
}

/// The imported documents of an import's answer: the first one and those `more` brings.
fn documents(answer: &mut Value) -> Vec<&mut Value> {
    let mut found = Vec::new();
    let Value::Object(fields) = answer else {
        return found;
    };
    let mut more = Vec::new();
    for (name, value) in fields.iter_mut() {
        match name.as_str() {
            "value" => found.push(value),
            "more" => more.extend(value.as_array_mut().into_iter().flatten()),
            _ => {}
        }
    }
    found.extend(more.into_iter().map(|document| &mut document["value"]));
    found
}

/// An import's answer with the sealed secrets of its documents taken out: opened with
/// `password` into their places, and the vault secrets given apart (`vault`); without a
/// password, `sealedSecrets` says the file has some.
pub fn open(mut answer: Value, payload: &Value) -> Result<Value> {
    let password = password(payload)?;
    let mut opener = password.map(|password| Opener {
        password,
        keys: HashMap::new(),
    });
    let mut sealed = false;
    let mut vault = Vec::new();
    for document in documents(&mut answer) {
        let Some(secrets) = document
            .as_object_mut()
            .and_then(|map| map.remove("nexoSecrets"))
        else {
            continue;
        };
        let Some(opener) = opener.as_mut() else {
            sealed = true;
            continue;
        };
        let content = opener.open(&read_envelope(&secrets)?)?;
        for (pointer, value) in content.values {
            if let Some(slot) = document
                .pointer_mut(&pointer)
                .filter(|slot| slot.is_string())
            {
                *slot = json!(value);
            }
        }
        vault.extend(content.vault);
    }
    if sealed {
        answer["sealedSecrets"] = json!(true);
    }
    if !vault.is_empty() {
        answer["vault"] = vault
            .into_iter()
            .map(
                |(name, value, hosts)| json!({"name": name, "value": value, "allowedHosts": hosts}),
            )
            .collect();
    }
    Ok(answer)
}

#[cfg(test)]
mod tests;
