//! The files of a collection folder, in either format Bruno writes: `.bru` files with
//! `bruno.json` and `collection.bru`, or YAML (OpenCollection) with `opencollection.yml`.
//! A folder of a collection chosen alone, with its `folder.bru` or `folder.yml`, is read as
//! a collection of its own.
use super::super::text;
use super::convert::Files;
use super::{request, yaml};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Format {
    Bru,
    Yaml,
}

impl Format {
    pub(super) fn extension(self) -> &'static str {
        match self {
            Self::Bru => ".bru",
            Self::Yaml => ".yml",
        }
    }
    fn folder_file(self) -> &'static str {
        match self {
            Self::Bru => "folder.bru",
            Self::Yaml => "folder.yml",
        }
    }
    fn collection_file(self) -> &'static str {
        match self {
            Self::Bru => "collection.bru",
            Self::Yaml => "opencollection.yml",
        }
    }
    /// What a collection or folder file sets, as the `root` of Bruno's JSON.
    fn root(self, content: &str) -> Value {
        match self {
            Self::Bru => {
                let parsed = request::parse(content);
                let mut root = json!({"request": parsed.clone(), "docs": parsed["docs"], "meta": parsed["meta"]});
                if parsed["auth"]["mode"].is_null() {
                    root["request"]["auth"]["mode"] = json!("inherit");
                }
                root
            }
            Self::Yaml => yaml::root(content),
        }
    }
    /// A request file as an item of Bruno's JSON export.
    fn item(self, content: &str) -> Value {
        match self {
            Self::Bru => {
                let parsed = request::parse(content);
                let kind = match parsed["meta"]["type"].as_str().unwrap_or("http") {
                    "graphql" => "graphql-request",
                    "http" => "http-request",
                    other => other,
                };
                let mut request = parsed.clone();
                request["method"] = parsed["http"]["method"].clone();
                request["url"] = parsed["http"]["url"].clone();
                json!({
                    "type": kind,
                    "name": parsed["meta"]["name"],
                    "seq": parsed["meta"]["seq"],
                    "request": request,
                })
            }
            Self::Yaml => yaml::item(content),
        }
    }
    /// The variables of an environment file.
    pub(super) fn environment(self, content: &str) -> Vec<Value> {
        match self {
            Self::Bru => super::lang::environment(content),
            Self::Yaml => yaml::environment(content),
        }
    }
}

/// Where the collection is among the files sent and how it is written.
pub(super) struct Layout {
    /// The folder read, as the start of the paths inside it (`pets/` or `""`).
    pub base: String,
    pub format: Format,
    /// Whether the folder is the collection, with its environments, or one of its folders.
    pub collection: bool,
}

impl Layout {
    /// Finds the collection: the folder with `opencollection.yml` or `bruno.json` nearest the
    /// top (the first when both are there, as Bruno reads them), or else the folder that
    /// holds every file, when there is a `folder.yml` or `folder.bru` among them.
    pub(super) fn find(paths: &[&str]) -> Option<Self> {
        let nearest = |names: [(&str, Format); 2]| {
            paths
                .iter()
                .filter_map(|path| {
                    let (dir, name) = split(path);
                    let (_, format) = names.iter().find(|(file, _)| *file == name)?;
                    Some((dir, *format))
                })
                .min_by_key(|(dir, format)| (dir.len(), *format != Format::Yaml))
        };
        if let Some((base, format)) = nearest([
            ("opencollection.yml", Format::Yaml),
            ("bruno.json", Format::Bru),
        ]) {
            return Some(Self {
                base: base.to_string(),
                format,
                collection: true,
            });
        }
        let (_, format) = nearest([("folder.yml", Format::Yaml), ("folder.bru", Format::Bru)])?;
        Some(Self {
            base: common(paths),
            format,
            collection: false,
        })
    }

    /// The name of the folder read, for a collection without one.
    pub(super) fn folder_name(&self) -> &str {
        self.base
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default()
    }

    /// What the collection, or the folder read as one, sets for what is inside.
    pub(super) fn root(&self, files: &Files) -> Value {
        let file = if self.collection {
            self.format.collection_file()
        } else {
            self.format.folder_file()
        };
        files
            .get(file)
            .map(|content| self.format.root(content))
            .unwrap_or_else(inherited)
    }

    /// The items of the folder at `dir` (`""` or `users/`): its requests and its folders, in
    /// the order of their `seq`.
    pub(super) fn tree(&self, files: &Files, dir: &str) -> Vec<Value> {
        let extension = self.format.extension();
        let folder_file = self.format.folder_file();
        let mut items: Vec<Value> = Vec::new();
        let mut folders = BTreeSet::new();
        for (path, content) in files {
            let Some(rest) = path.strip_prefix(dir) else {
                continue;
            };
            if dir.is_empty()
                && self.collection
                && (rest.starts_with("environments/") || rest == self.format.collection_file())
            {
                continue;
            }
            match rest.split_once('/') {
                Some((folder, _)) if path.ends_with(extension) => {
                    folders.insert(folder.to_string());
                }
                None if rest.ends_with(extension) && rest != folder_file => {
                    let mut item = self.format.item(content);
                    if text(&item["name"]).trim().is_empty() {
                        item["name"] = json!(rest.trim_end_matches(extension));
                    }
                    item["seq"] = sequence(&item["seq"]);
                    items.push(item);
                }
                _ => {}
            }
        }
        for folder in folders {
            let path = format!("{dir}{folder}/");
            let root = files
                .get(&format!("{path}{folder_file}"))
                .map(|content| self.format.root(content))
                .unwrap_or_else(inherited);
            let name = text(&root["meta"]["name"]);
            items.push(json!({
                "type": "folder",
                "name": if name.trim().is_empty() { folder } else { name },
                "seq": sequence(&root["meta"]["seq"]),
                "items": self.tree(files, &path),
                "root": root,
            }));
        }
        items.sort_by(|a, b| {
            let seq = |item: &Value| item["seq"].as_f64().unwrap_or(f64::MAX);
            seq(a)
                .total_cmp(&seq(b))
                .then_with(|| text(&a["name"]).cmp(&text(&b["name"])))
        });
        items
    }
}

/// The root of a folder without its own file: it inherits everything.
fn inherited() -> Value {
    json!({"request": {"auth": {"mode": "inherit"}}})
}

/// A path as its folder (`a/b/`, or `""`) and its file name.
fn split(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(at) => (&path[..=at], &path[at + 1..]),
        None => ("", path),
    }
}

/// The folder that holds every path (`pets/`, or `""`).
fn common(paths: &[&str]) -> String {
    let mut base = paths.first().map(|path| split(path).0).unwrap_or_default();
    while !paths.iter().all(|path| path.starts_with(base)) {
        base = split(base.trim_end_matches('/')).0;
    }
    base.to_string()
}

fn sequence(value: &Value) -> Value {
    match value {
        Value::String(text) => text
            .trim()
            .parse::<f64>()
            .map(Value::from)
            .unwrap_or(Value::Null),
        other => other.clone(),
    }
}
