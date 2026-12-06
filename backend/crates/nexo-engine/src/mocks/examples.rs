//! The examples of a mock, checked before its server starts.
use super::{MAX_EXAMPLES, invalid};
use axum::http::{HeaderName, HeaderValue, StatusCode};
use nexo_domain::{Result, text};
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Example {
    pub(super) method: Option<String>,
    pub(super) path: String,
    pub(super) status: StatusCode,
    pub(super) headers: Vec<(HeaderName, HeaderValue)>,
    pub(super) delay: Duration,
    pub(super) body: String,
}

/// Validates examples before a server starts, so a bad example cannot break a running mock.
pub fn normalize_examples(examples: &Value) -> Result<Vec<Example>> {
    let examples = match examples {
        Value::Null => return Ok(Vec::new()),
        Value::Array(examples) => examples,
        _ => return Err(invalid(text!("Mock examples must be an array"))),
    };
    if examples.len() > MAX_EXAMPLES {
        return Err(invalid(text!(
            "A mock supports at most {max_examples} examples",
            max_examples = MAX_EXAMPLES
        )));
    }
    examples
        .iter()
        .enumerate()
        .map(|(index, example)| {
            let position = text!("Example {number}", number = index + 1);
            if !example.is_object() {
                return Err(invalid(text!("{position} must be an object", position)));
            }
            let method = match &example["method"] {
                Value::String(method) if !method.is_empty() => {
                    let method = method.to_uppercase();
                    let valid = method.len() <= 32
                        && method.starts_with(|c: char| c.is_ascii_uppercase())
                        && method.chars().all(|c| {
                            c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_' || c == '-'
                        });
                    if !valid {
                        return Err(invalid(text!("{position}: invalid HTTP method", position)));
                    }
                    Some(method)
                }
                _ => None,
            };
            let path = example["path"].as_str().unwrap_or("*").to_string();
            if path != "*" && !path.starts_with('/') {
                return Err(invalid(text!(
                    "{position}: path must start with /",
                    position
                )));
            }
            let status = match &example["status"] {
                Value::Null => 200,
                value => value
                    .as_u64()
                    .or_else(|| value.as_str().and_then(|s| s.parse().ok()))
                    .filter(|status| (100..=599).contains(status))
                    .ok_or_else(|| {
                        invalid(text!(
                            "{position}: status must be an integer between 100 and 599",
                            position
                        ))
                    })?,
            };
            let mut headers = Vec::new();
            for (name, value) in example["headers"].as_object().into_iter().flatten() {
                let text = match value {
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                };
                let header = HeaderName::try_from(name.as_str())
                    .ok()
                    .zip(HeaderValue::try_from(text).ok())
                    .ok_or_else(|| {
                        invalid(text!(
                            "{position}: invalid header {value}",
                            position,
                            value = json!(name)
                        ))
                    })?;
                headers.push(header);
            }
            let delay = example["delay"]
                .as_f64()
                .unwrap_or(0.0)
                .clamp(0.0, 30_000.0);
            let body = match &example["body"] {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            Ok(Example {
                method,
                path,
                status: StatusCode::from_u16(status as u16)
                    .map_err(|_| invalid(text!("{position}: invalid status", position)))?,
                headers,
                delay: Duration::from_millis(delay as u64),
                body,
            })
        })
        .collect()
}
