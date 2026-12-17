//! Bruno collections: a folder of `.bru` files with its `bruno.json`, or of YAML files with
//! its `opencollection.yml`, or one of their folders (the interface sends its files, since
//! the engine reads no paths); or the JSON Bruno exports. Checked against `bruno-lang` v2
//! on 2026-11-20 and against the YAML of `bruno-filestore` on 2026-12-17.

mod convert;
mod folder;
mod lang;
mod request;
mod yaml;

use super::report::{Row, environment};
use super::{Document, Report, list, text};
use convert::{Files, TOOL, group};
use folder::{Format, Layout};
use nexo_domain::{Error, Result};
use serde_json::{Value, json};

/// Files of a folder read, at most.
const MAX_FILES: usize = 5000;

pub(super) fn is_export(document: &Value) -> bool {
    document["items"].is_array()
        && (document["brunoConfig"].is_object() || document["version"] == "1")
}

/// The collection and environments of Bruno's JSON export.
pub(super) fn export(document: &Value, report: &mut Report) -> Result<Vec<Document>> {
    Ok(collection(
        text(&document["name"]),
        &document["root"],
        list(&document["items"]),
        list(&document["environments"]),
        &Files::new(),
        report,
    ))
}

fn collection(
    name: String,
    root: &Value,
    items: &[Value],
    environments: &[Value],
    files: &Files,
    report: &mut Report,
) -> Vec<Document> {
    let name = if name.trim().is_empty() {
        "Bruno import".to_string()
    } else {
        name
    };
    let mut documents = vec![Document::collection(
        group(name, root, items, &[], files, report).collection(TOOL, report),
    )];
    for env in environments {
        let name = text(&env["name"]);
        let rows: Vec<Row> = list(&env["variables"])
            .iter()
            .map(|row| {
                let mut variable = Row::new(
                    text(&row["name"]),
                    text(&row["value"]),
                    row["enabled"] != json!(false),
                );
                variable.secret = row["secret"] == json!(true);
                if variable.secret && variable.value.is_empty() {
                    report.note("secret", &format!("{name}: {}", variable.key));
                }
                variable
            })
            .collect();
        documents.push(Document::environment(environment(&name, &rows)));
    }
    documents
}

/// The files of a collection folder (`[{path, content}]`) as the collection: the folder with
/// `opencollection.yml` (YAML) or `bruno.json` (`.bru` files), or one of its folders chosen
/// alone. The collection file and each folder file set what their requests inherit, and
/// the collection's `environments` folder holds its environments.
pub(super) fn folder(files: &[Value], report: &mut Report) -> Result<Vec<Document>> {
    if files.len() > MAX_FILES {
        return Err(Error::Validation(nexo_domain::text!(
            "A Bruno collection can have at most {max_files} files",
            max_files = MAX_FILES
        )));
    }
    let paths: Vec<(String, &str)> = files
        .iter()
        .map(|file| {
            let path = text(&file["path"]).replace('\\', "/");
            (
                path.trim_start_matches("./").to_string(),
                file["content"].as_str().unwrap_or_default(),
            )
        })
        .collect();
    let names: Vec<&str> = paths.iter().map(|(path, _)| path.as_str()).collect();
    let layout = Layout::find(&names).ok_or_else(|| {
        Error::Validation(nexo_domain::text!(
            "Choose the folder of a Bruno collection (the one with bruno.json or opencollection.yml) or one of its folders"
        ))
    })?;
    let inside: Files = paths
        .iter()
        .filter_map(|(path, content)| {
            Some((path.strip_prefix(&layout.base)?.to_string(), *content))
        })
        .filter(|(path, _)| {
            !path
                .split('/')
                .any(|part| part == "node_modules" || part.starts_with('.'))
        })
        .collect();
    let root = layout.root(&inside);
    let mut name = text(&root["meta"]["name"]);
    if layout.collection && layout.format == Format::Bru {
        let settings: Value = inside
            .get("bruno.json")
            .and_then(|config| serde_json::from_str(config).ok())
            .unwrap_or_default();
        name = text(&settings["name"]);
    }
    if name.trim().is_empty() {
        name = layout.folder_name().to_string();
    }
    let mut environments = Vec::new();
    for (path, content) in inside.iter().filter(|_| layout.collection) {
        if let Some(file) = path.strip_prefix("environments/")
            && let Some(name) = file.strip_suffix(layout.format.extension())
            && !name.contains('/')
        {
            let variables = layout.format.environment(content);
            environments.push(json!({"name": name, "variables": variables}));
        }
    }
    environments.sort_by_key(|env| text(&env["name"]));
    let items = layout.tree(&inside, "");
    Ok(collection(
        name,
        &root,
        &items,
        &environments,
        &inside,
        report,
    ))
}
