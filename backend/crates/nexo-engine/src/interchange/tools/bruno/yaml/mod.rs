//! Bruno's YAML collections (OpenCollection 1.0) read as the JSON of Bruno's exports, like
//! the `.bru` files: `info` names a request or folder, its `http` or `graphql` block holds
//! what it sends, `runtime` its variables, scripts and assertions, and folders and the
//! collection set theirs in `request`. Checked against `formats/yml` of `bruno-filestore`
//! on 2026-12-17.
mod auth;

use super::super::{list, text};
use serde_json::{Value, json};

/// The document of a file, or nothing when it is not the YAML of a Bruno file.
fn parse(content: &str) -> Value {
    serde_saphyr::from_str::<Value>(content)
        .ok()
        .filter(Value::is_object)
        .unwrap_or_default()
}

/// Rows, headers, variables and parameters are on unless they say `disabled: true`.
fn enabled(row: &Value) -> bool {
    row["disabled"] != json!(true)
}

/// A value as Bruno writes it: text, or `{type, data}` when it has a type.
fn value(value: &Value) -> String {
    match (value.get("type"), value.get("data")) {
        (Some(_), Some(data)) => text(data),
        _ => text(value),
    }
}

/// Rows of `name`, `value` and `disabled` as Bruno's `name`, `value` and `enabled`.
fn rows(rows: &Value) -> Value {
    list(rows)
        .iter()
        .map(|row| {
            json!({"name": text(&row["name"]), "value": value(&row["value"]), "enabled": enabled(row)})
        })
        .collect()
}

/// Docs as text, or as `{content, type}`.
fn docs(docs: &Value) -> String {
    text(docs.get("content").unwrap_or(docs))
}

/// The code of the scripts that run at `when`: `before-request`, `after-response` or
/// `tests`.
fn script(scripts: &Value, when: &str) -> String {
    list(scripts)
        .iter()
        .filter(|script| script["type"] == when)
        .map(|script| text(&script["code"]))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Variables taken from the response (`set-variable` actions), as Bruno's post-response
/// variables.
fn taken(actions: &Value) -> Value {
    list(actions)
        .iter()
        .filter(|action| action["type"] == "set-variable")
        .map(|action| {
            json!({
                "name": text(&action["variable"]["name"]),
                "value": text(&action["selector"]["expression"]),
                "enabled": enabled(action),
            })
        })
        .collect()
}

/// Assertions (`expression`, `operator`, `value`) as Bruno's rows: `res.status: eq 200`.
fn assertions(assertions: &Value) -> Value {
    list(assertions)
        .iter()
        .map(|assertion| {
            let check = format!(
                "{} {}",
                text(&assertion["operator"]),
                value(&assertion["value"])
            );
            json!({
                "name": text(&assertion["expression"]),
                "value": check.trim_end(),
                "enabled": enabled(assertion),
            })
        })
        .collect()
}

/// What a request, folder or collection sets around what it sends: its headers,
/// authorization and, from `runtime` or `request`, variables, scripts and assertions.
fn settings(headers: &Value, auth: Value, runtime: &Value) -> Value {
    let scripts = &runtime["scripts"];
    json!({
        "headers": rows(headers),
        "auth": auth,
        "vars": {"req": rows(&runtime["variables"]), "res": taken(&runtime["actions"])},
        "script": {
            "req": script(scripts, "before-request"),
            "res": script(scripts, "after-response"),
        },
        "tests": script(scripts, "tests"),
        "assertions": assertions(&runtime["assertions"]),
    })
}

fn params(params: &Value) -> Value {
    list(params)
        .iter()
        .map(|row| {
            json!({
                "name": text(&row["name"]),
                "value": value(&row["value"]),
                "enabled": enabled(row),
                "type": if row["type"] == "path" { "path" } else { "query" },
            })
        })
        .collect()
}

/// The parts of a multipart body; a file part names its files.
fn parts(parts: &Value) -> Value {
    list(parts)
        .iter()
        .map(|part| {
            let file = part["type"] == "file";
            let value = match &part["value"] {
                Value::Array(files) if file => files
                    .iter()
                    .map(|path| text(path.get("filePath").unwrap_or(path)))
                    .collect(),
                other if file => json!([text(other)]),
                other => json!(value(other)),
            };
            json!({
                "name": text(&part["name"]),
                "value": value,
                "enabled": enabled(part),
                "type": if file { "file" } else { "text" },
                "contentType": text(&part["contentType"]),
            })
        })
        .collect()
}

/// The body of an HTTP request, by its `type`.
fn body(body: &Value) -> Value {
    let data = &body["data"];
    let kind = body["type"].as_str().unwrap_or("none");
    match kind {
        "json" | "text" | "xml" | "sparql" => {
            let mut body = json!({"mode": kind});
            body[kind] = json!(text(data));
            body
        }
        "form-urlencoded" => json!({"mode": "formUrlEncoded", "formUrlEncoded": rows(data)}),
        "multipart-form" => json!({"mode": "multipartForm", "multipartForm": parts(data)}),
        "file" => {
            let files: Value = list(data)
                .iter()
                .map(|file| {
                    json!({
                        "filePath": text(&file["filePath"]),
                        "contentType": text(&file["contentType"]),
                        "selected": file["selected"] == json!(true),
                    })
                })
                .collect();
            json!({"mode": "file", "file": files})
        }
        _ => json!({"mode": "none"}),
    }
}

/// A request file as an item of Bruno's JSON export. Other kinds (gRPC, WebSocket,
/// scripts) keep their kind and name for the report.
pub(super) fn item(content: &str) -> Value {
    let document = parse(content);
    let info = &document["info"];
    let kind = info["type"]
        .as_str()
        .or(document["type"].as_str())
        .unwrap_or_default();
    let block = &document[kind];
    let (item, method) = match kind {
        "http" => ("http-request", "GET"),
        "graphql" => ("graphql-request", "POST"),
        "" => return json!({"type": "unknown", "name": info["name"], "seq": info["seq"]}),
        other => return json!({"type": other, "name": info["name"], "seq": info["seq"]}),
    };
    // Bruno writes no `auth` when a request has none.
    let mut request = settings(
        &block["headers"],
        auth::auth(&block["auth"], "none"),
        &document["runtime"],
    );
    let written = text(&block["method"]);
    request["method"] = json!(if written.trim().is_empty() {
        method
    } else {
        written.trim()
    });
    request["url"] = json!(text(&block["url"]));
    request["params"] = params(&block["params"]);
    request["body"] = match (kind, &block["body"]) {
        (_, Value::Null) => json!({"mode": "none"}),
        ("graphql", graphql) => json!({"mode": "graphql", "graphql": {
            "query": text(&graphql["query"]),
            "variables": text(&graphql["variables"]),
        }}),
        (_, http) => body(http),
    };
    request["docs"] = json!(docs(&document["docs"]));
    json!({"type": item, "name": info["name"], "seq": info["seq"], "request": request})
}

/// A `folder.yml` or `opencollection.yml` as the `root` of Bruno's JSON: what it sets in
/// `request`, its docs, and its name and place in `info`. Without authorization it inherits.
pub(super) fn root(content: &str) -> Value {
    let document = parse(content);
    let request = &document["request"];
    json!({
        "request": settings(&request["headers"], auth::auth(&request["auth"], "inherit"), request),
        "docs": docs(&document["docs"]),
        "meta": {"name": document["info"]["name"], "seq": document["info"]["seq"]},
    })
}

/// The variables of an environment file; Bruno writes secret ones without their value.
pub(super) fn environment(content: &str) -> Vec<Value> {
    let document = parse(content);
    list(&document["variables"])
        .iter()
        .map(|row| {
            json!({
                "name": text(&row["name"]),
                "value": value(&row["value"]),
                "enabled": enabled(row),
                "secret": row["secret"] == json!(true),
            })
        })
        .collect()
}
