//! Bruno collections in YAML (OpenCollection), and folders of a collection chosen alone.
use super::super::super::import;
use super::bruno::pet_store;
use super::*;
use serde_json::{Value, json};

/// The files of `fixtures/bruno-yml`, the YAML twin of `fixtures/bruno`, as the interface
/// sends them.
fn yaml_files() -> Vec<Value> {
    [
        (
            "opencollection.yml",
            include_str!("../fixtures/bruno-yml/opencollection.yml"),
        ),
        (
            "environments/Local.yml",
            include_str!("../fixtures/bruno-yml/environments/Local.yml"),
        ),
        (
            "users/folder.yml",
            include_str!("../fixtures/bruno-yml/users/folder.yml"),
        ),
        (
            "users/Get user.yml",
            include_str!("../fixtures/bruno-yml/users/Get user.yml"),
        ),
        (
            "users/Create user.yml",
            include_str!("../fixtures/bruno-yml/users/Create user.yml"),
        ),
        (
            "users/Upload photo.yml",
            include_str!("../fixtures/bruno-yml/users/Upload photo.yml"),
        ),
        (
            "Sign in.yml",
            include_str!("../fixtures/bruno-yml/Sign in.yml"),
        ),
        ("Pets.yml", include_str!("../fixtures/bruno-yml/Pets.yml")),
        (
            "keys/signing.key",
            include_str!("../fixtures/bruno-yml/keys/signing.key"),
        ),
        ("node_modules/x/bad.yml", "info: {name: Bad, type: http}\n"),
    ]
    .into_iter()
    .map(|(path, content)| json!({"path": format!("pet-store/{path}"), "content": content}))
    .collect()
}

fn folder(files: &[(&str, &str)]) -> Value {
    let files: Vec<Value> = files
        .iter()
        .map(|(path, content)| json!({"path": path, "content": content}))
        .collect();
    import(&json!({"content": "", "files": files})).unwrap()
}

fn names(group: &Value) -> Vec<&str> {
    group["item"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["name"].as_str().unwrap())
        .collect()
}

#[test]
fn yaml_collections_import_like_their_bru_twins() {
    let result = import(&json!({"content": "", "files": yaml_files()})).unwrap();
    pet_store(&result);
    let sign_in = &at(&result["value"], &["Sign in"])["request"];
    assert_eq!(
        sign_in["method"], "POST",
        "Bruno keeps the method as written"
    );
}

const PROJECT: &str = "info:
  name: Search
  type: http
  seq: 2
http:
  method: post
  url: http://localhost:8080/api/v1/project/search
  headers:
    - name: Content-Type
      value: application/json
    - name: X-CSRF-TOKEN
      value: example-token
  body:
    type: json
    data: \"{}\"
  auth: inherit
settings:
  encodeUrl: false
  timeout: 0
";

const LOGOUT: &str = "info:
  name: logout
  type: http
  seq: 3
http:
  method: POST
  url: http://localhost:8080/api/auth/logout
  headers:
    - name: \"{{csrfHeader}}\"
      value: \"{{csrfToken}}\"
runtime:
  variables:
    - name: csrfToken
      value: example-token
    - name: csrfHeader
      value: X-CSRF-TOKEN
";

#[test]
fn a_folder_of_a_yaml_collection_imports_as_a_collection_of_its_own() {
    let folder_file = |name: &str, seq: u32| {
        format!(
            "info:\n  name: {name}\n  type: folder\n  seq: {seq}\n\nrequest:\n  auth: inherit\n"
        )
    };
    let (top, sac, security, project) = (
        folder_file("Shop", 2),
        folder_file("sac", 1),
        folder_file("security", 1),
        folder_file("project", 2),
    );
    let result = folder(&[
        ("shop/folder.yml", &top),
        ("shop/sac/folder.yml", &sac),
        ("shop/sac/project/folder.yml", &project),
        ("shop/sac/project/Search.yml", PROJECT),
        ("shop/sac/security/folder.yml", &security),
        ("shop/sac/security/logout.yml", LOGOUT),
        (
            "shop/sac/security/web/login.yml",
            "info:\n  name: login\n  type: http\nhttp:\n  method: GET\n  url: http://localhost:8080/login\n  auth: inherit\n",
        ),
    ]);
    let collection = &result["value"];
    assert_eq!(
        collection["info"]["name"], "Shop",
        "the name of its folder.yml"
    );
    assert!(collection.get("auth").is_none());
    assert_eq!(names(collection), ["sac"]);
    assert_eq!(names(at(collection, &["sac"])), ["security", "project"]);
    assert_eq!(
        names(at(collection, &["sac", "security"])),
        ["logout", "web"]
    );
    let search = &at(collection, &["sac", "project", "Search"])["request"];
    assert_eq!(search["method"], "POST");
    assert_eq!(search["body"]["raw"], "{}");
    assert_eq!(search["header"][1]["key"], "X-CSRF-TOKEN");
    assert!(search.get("auth").is_none(), "it inherits");
    let logout = at(collection, &["sac", "security", "logout"]);
    assert_eq!(
        logout["request"]["auth"]["type"], "noauth",
        "Bruno writes no none"
    );
    assert_eq!(logout["request"]["header"][0]["key"], "{{csrfHeader}}");
    assert_eq!(
        script(logout, "prerequest"),
        "pm.variables.set(\"csrfToken\", \"example-token\");\npm.variables.set(\"csrfHeader\", \"X-CSRF-TOKEN\");"
    );
    assert_eq!(result["more"], json!([]));
    assert_eq!(result["report"]["requests"], 3);
    assert_eq!(result["report"]["folders"], 4);
    let unnamed = folder(&[("pets/users/folder.yml", "request:\n  auth: inherit\n")]);
    assert_eq!(
        unnamed["value"]["info"]["name"], "users",
        "the name of the folder"
    );
}

#[test]
fn yaml_collections_note_what_they_cannot_bring() {
    let result = folder(&[
        ("api/bruno.json", "{\"name\": \"Old\"}"),
        (
            "api/opencollection.yml",
            "opencollection: 1.0.0\ninfo:\n  name: Api\n",
        ),
        ("api/Old.bru", "get {\n  url: http://a.test\n}\n"),
        (
            "api/Live prices.yml",
            "info:\n  name: Live prices\n  type: websocket\nwebsocket:\n  url: ws://a.test\n",
        ),
        ("api/broken.yml", "info: [\n"),
        (
            "api/Health.yml",
            "info:\n  name: Health\n  type: http\nhttp:\n  url: http://a.test/health\n",
        ),
        (
            "api/environments/Dev.yml",
            "variables:\n  - name: host\n    value: {type: number, data: \"8080\"}\n",
        ),
    ]);
    let collection = &result["value"];
    assert_eq!(
        collection["info"]["name"], "Api",
        "opencollection.yml comes first"
    );
    assert_eq!(names(collection), ["Health"]);
    assert_eq!(at(collection, &["Health"])["request"]["method"], "GET");
    assert!(noted(&result, "unsupported", "Live prices"));
    assert!(noted(&result, "unsupported", "broken"));
    assert_eq!(row(&result["more"][0]["value"]["values"], "host"), "8080");
}

const AUTHS: [(&str, &str); 5] = [
    (
        "Key",
        "type: apikey\n    key: X-Key\n    value: k1\n    placement: query",
    ),
    (
        "Code",
        "type: oauth2\n    flow: authorization_code\n    authorizationUrl: http://a.test/auth\n    pkce: {}\n    tokenConfig:\n      placement:\n        query: access_token",
    ),
    (
        "Password",
        "type: oauth2\n    flow: resource_owner_password_credentials\n    resourceOwner:\n      username: ana",
    ),
    (
        "Signed",
        "type: awsv4\n    accessKeyId: AK\n    secretAccessKey: SK\n    region: eu-west-1",
    ),
    ("Edge", "type: akamai-edgegrid\n    clientToken: ct"),
];

#[test]
fn yaml_authorization_comes_as_bruno_sends_it() {
    let requests: Vec<(String, String)> = AUTHS
        .iter()
        .map(|(name, auth)| {
            (
                format!("api/{name}.yml"),
                format!("info:\n  name: {name}\n  type: http\nhttp:\n  url: http://a.test\n  auth:\n    {auth}\n"),
            )
        })
        .collect();
    let mut files: Vec<(&str, &str)> = requests
        .iter()
        .map(|(path, content)| (path.as_str(), content.as_str()))
        .collect();
    files.push(("api/opencollection.yml", "info:\n  name: Api\n"));
    let collection = &folder(&files)["value"];
    let auth = |name: &str| &at(collection, &[name])["request"]["auth"];
    assert_eq!(row(&auth("Key")["apikey"], "in"), "query");
    let code = &auth("Code")["oauth2"];
    assert_eq!(row(code, "grant_type"), "authorization_code_with_pkce");
    assert_eq!(row(code, "addTokenTo"), "queryParams");
    assert_eq!(row(code, "tokenQueryKey"), "access_token");
    let password = &auth("Password")["oauth2"];
    assert_eq!(row(password, "grant_type"), "password_credentials");
    assert_eq!(row(password, "username"), "ana");
    assert_eq!(row(&auth("Signed")["awsv4"], "secretKey"), "SK");
    assert_eq!(auth("Edge")["type"], "edgegrid");
    assert_eq!(row(&auth("Edge")["edgegrid"], "clientToken"), "ct");
}
