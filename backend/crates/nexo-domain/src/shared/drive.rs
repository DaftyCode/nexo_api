//! Collections shared in Google Drive (C-02): the link a person pastes, of a file or of a
//! folder, as Drive gives it ("Share" → "Copy link") or as the address bar shows it, with the
//! resource key older links carry. Nexo reads and writes the file through the Drive API.
use crate::{Error, Result, text};

/// What a link of Drive names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveTarget {
    File,
    Folder,
}

/// A file or a folder of Google Drive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveLink {
    pub target: DriveTarget,
    pub id: String,
    /// The resource key of a link shared before Drive's 2021 security update.
    pub resource_key: Option<String>,
}

/// Whether `id` looks like the id of a file or a folder of Drive.
pub fn is_drive_id(id: &str) -> bool {
    (10..=200).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// The value of `name` in a query string.
fn parameter<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value)
        .filter(|value| !value.is_empty())
}

/// The file or folder a link of Google Drive names; `None` when it is not one.
pub fn drive_link(text: &str) -> Option<DriveLink> {
    let text = text.trim();
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))?;
    let (host, rest) = rest.split_once('/').unwrap_or((rest, ""));
    if !host.eq_ignore_ascii_case("drive.google.com") {
        return None;
    }
    let rest = rest.split('#').next().unwrap_or_default();
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    // `drive/u/1/folders/<id>` is the same folder seen from another signed-in account.
    let parts: Vec<&str> = match parts.as_slice() {
        ["drive", "u", _, more @ ..] => ["drive"].into_iter().chain(more.to_vec()).collect(),
        _ => parts,
    };
    let (target, id) = match parts.as_slice() {
        ["file", "d", id, ..] => (DriveTarget::File, *id),
        ["drive", "folders", id, ..] => (DriveTarget::Folder, *id),
        ["open"] | ["uc"] => (DriveTarget::File, parameter(query, "id")?),
        _ => return None,
    };
    is_drive_id(id).then(|| DriveLink {
        target,
        id: id.to_owned(),
        resource_key: parameter(query, "resourcekey")
            .filter(|key| is_drive_id(key) || key.starts_with("0-"))
            .map(String::from),
    })
}

/// The link of a Drive file or folder, as the person reads it.
pub fn drive_address(target: DriveTarget, id: &str) -> String {
    match target {
        DriveTarget::File => format!("https://drive.google.com/file/d/{id}/view"),
        DriveTarget::Folder => format!("https://drive.google.com/drive/folders/{id}"),
    }
}

/// The link a payload gives, or why it is not one of Google Drive.
pub fn parse_drive_link(text: &str) -> Result<DriveLink> {
    drive_link(text).ok_or_else(|| {
        Error::Validation(text!(
            "Paste the link of a file or a folder of Google Drive (Share → Copy link)"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "1ELSk6NQsZOe9nYCytcpLYhnL5MxAr2qD";
    const FOLDER: &str = "138LlbKjus1nS5Yw2pgRG3av5XHhwXq7l";

    #[test]
    fn the_links_drive_gives_name_a_file_or_a_folder() {
        let file = drive_link(&format!(
            "https://drive.google.com/file/d/{FILE}/view?usp=drive_link"
        ))
        .unwrap();
        assert_eq!((file.target, file.id.as_str()), (DriveTarget::File, FILE));
        assert_eq!(file.resource_key, None);
        let folder = drive_link(&format!(
            " https://drive.google.com/drive/folders/{FOLDER}?usp=sharing "
        ))
        .unwrap();
        assert_eq!(
            (folder.target, folder.id.as_str()),
            (DriveTarget::Folder, FOLDER)
        );
        for other in [
            format!("https://drive.google.com/drive/u/1/folders/{FOLDER}"),
            format!("https://DRIVE.google.com/open?id={FOLDER}&authuser=0"),
            format!("https://drive.google.com/uc?export=download&id={FOLDER}"),
        ] {
            assert_eq!(drive_link(&other).unwrap().id, FOLDER, "{other}");
        }
    }

    #[test]
    fn an_older_link_keeps_its_resource_key() {
        let link = drive_link(&format!(
            "https://drive.google.com/file/d/{FILE}/view?resourcekey=0-AbCdEf_12&usp=sharing"
        ))
        .unwrap();
        assert_eq!(link.resource_key.as_deref(), Some("0-AbCdEf_12"));
        let odd = drive_link(&format!(
            "https://drive.google.com/file/d/{FILE}/view?resourcekey=a/b"
        ));
        assert_eq!(odd.unwrap().resource_key, None);
    }

    #[test]
    fn what_is_not_a_drive_link_is_refused() {
        for text in [
            "",
            "drive.google.com/file/d/1ELSk6NQsZOe9nYCytcpLYhnL5MxAr2qD",
            "https://docs.google.com/document/d/1ELSk6NQsZOe9nYCytcpLYhnL5MxAr2qD/edit",
            "https://drive.google.com.evil.test/file/d/1ELSk6NQsZOe9nYCytcpLYhnL5MxAr2qD",
            "https://drive.google.com/file/d/short",
            "https://drive.google.com/file/d/1ELSk6NQ$sZOe9nYCytcpLYhnL5MxAr2qD",
            "https://drive.google.com/open?usp=sharing",
            "https://drive.google.com/drive/my-drive",
        ] {
            assert_eq!(drive_link(text), None, "{text}");
        }
        assert!(parse_drive_link("https://example.com").is_err());
    }

    #[test]
    fn the_address_of_a_file_and_a_folder() {
        assert_eq!(
            drive_address(DriveTarget::File, FILE),
            format!("https://drive.google.com/file/d/{FILE}/view")
        );
        let folder = drive_address(DriveTarget::Folder, FOLDER);
        assert_eq!(drive_link(&folder).unwrap().target, DriveTarget::Folder);
    }
}
