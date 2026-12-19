//! Collections shared in OneDrive and SharePoint (C-02): the link a person pastes, of a file
//! or of a folder, as OneDrive gives it ("Share" → "Copy link") or as the address bar shows
//! it. Nexo asks Microsoft Graph which file or folder the link names (`/shares`) and from then
//! on reaches it by its ids, through Graph.
use crate::{Error, Result, text};

/// The longest link Nexo takes.
const MAX_LINK: usize = 2048;

/// What a link of OneDrive names, when the link says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OneDriveTarget {
    File,
    Folder,
}

/// A link of OneDrive or SharePoint, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OneDriveLink {
    /// The link as pasted, without spaces around it.
    pub url: String,
    /// What it names, when its path says so (`/f/`, `/:f:/`); otherwise Graph tells.
    pub target: Option<OneDriveTarget>,
}

/// Whether `id` looks like the id of a drive or of an item of Microsoft Graph.
pub fn is_onedrive_id(id: &str) -> bool {
    (1..=200).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!-_".contains(&byte))
}

/// Whether `host` is OneDrive's or a SharePoint site of Microsoft 365.
fn is_onedrive_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    if host == "1drv.ms" || host == "onedrive.live.com" {
        return true;
    }
    host.strip_suffix(".sharepoint.com").is_some_and(|tenant| {
        !tenant.is_empty()
            && !tenant.contains('.')
            && tenant
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    })
}

/// What the path of a link says it names: `1drv.ms/f/…` and SharePoint's `/:f:/…` are
/// folders; the other letters, files of each type.
fn target_of(host: &str, path: &str) -> Option<OneDriveTarget> {
    let first = path.split('/').find(|part| !part.is_empty())?;
    let letter = if host.eq_ignore_ascii_case("1drv.ms") {
        first
    } else {
        first.strip_prefix(':')?.strip_suffix(':')?
    };
    match letter {
        "f" => Some(OneDriveTarget::Folder),
        "u" | "w" | "x" | "p" | "b" | "t" | "v" | "i" | "o" => Some(OneDriveTarget::File),
        _ => None,
    }
}

/// The file or folder a link of OneDrive or SharePoint names; `None` when it is not one.
pub fn onedrive_link(text: &str) -> Option<OneDriveLink> {
    let url = text.trim();
    if url.len() > MAX_LINK || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let rest = url.strip_prefix("https://")?;
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    // A user or a port before the host would make the link point elsewhere.
    if authority.contains(['@', ':']) || !is_onedrive_host(authority) {
        return None;
    }
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let query = rest.split_once('?').map(|(_, query)| query).unwrap_or("");
    // The address of the home page names nothing; a link always has a path or an item.
    if path.trim_matches('/').is_empty() && !query.split('&').any(|pair| pair.starts_with("id=")) {
        return None;
    }
    Some(OneDriveLink {
        url: url.to_owned(),
        target: target_of(authority, path),
    })
}

/// The link a payload gives, or why it is not one of OneDrive or SharePoint.
pub fn parse_onedrive_link(text: &str) -> Result<OneDriveLink> {
    onedrive_link(text).ok_or_else(|| {
        Error::Validation(text!(
            "Paste the link of a file or a folder of OneDrive or SharePoint (Share → Copy link)"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_links_onedrive_and_sharepoint_give_are_taken() {
        for (link, target) in [
            (
                "https://1drv.ms/f/s!AmB2c3D4e5F6g7H8",
                Some(OneDriveTarget::Folder),
            ),
            (
                "https://1drv.ms/u/c/0123456789abcdef/EaBcDeF",
                Some(OneDriveTarget::File),
            ),
            (
                "https://contoso-my.sharepoint.com/:f:/g/personal/ana_contoso_com/EaBc?e=x1Y2z3",
                Some(OneDriveTarget::Folder),
            ),
            (
                "https://contoso.sharepoint.com/:u:/s/Team/EaBcDeF?e=4Gh",
                Some(OneDriveTarget::File),
            ),
            ("https://onedrive.live.com/?id=ABC%21123&cid=ABC", None),
            (
                "https://contoso.sharepoint.com/sites/Team/Shared%20Documents/api.nexo-collection",
                None,
            ),
        ] {
            let parsed = onedrive_link(&format!(" {link} ")).unwrap_or_else(|| panic!("{link}"));
            assert_eq!(parsed.url, link);
            assert_eq!(parsed.target, target, "{link}");
        }
    }

    #[test]
    fn what_is_not_a_link_of_onedrive_is_refused() {
        for text in [
            "",
            "http://1drv.ms/f/s!AmB2c3D4e5F6g7H8",
            "1drv.ms/f/s!AmB2c3D4e5F6g7H8",
            "https://1drv.ms.evil.test/f/s!Am",
            "https://evil.test/1drv.ms/f/s!Am",
            "https://sharepoint.com/:f:/s/Team/x",
            "https://a.b.sharepoint.com/:f:/s/Team/x",
            "https://user@contoso.sharepoint.com/:f:/s/Team/x",
            "https://contoso.sharepoint.com:8443/:f:/s/Team/x",
            "https://onedrive.live.com/",
            "https://1drv.ms/f/s!Am B2",
            "https://drive.google.com/drive/folders/138LlbKjus1nS5Yw2pgRG3av5XHhwXq7l",
        ] {
            assert_eq!(onedrive_link(text), None, "{text}");
        }
        assert!(onedrive_link(&format!("https://1drv.ms/f/{}", "a".repeat(MAX_LINK))).is_none());
        assert!(parse_onedrive_link("https://example.com/f/x").is_err());
    }

    #[test]
    fn ids_of_graph_are_checked() {
        for id in [
            "b!AbC-dE_f",
            "0123456789ABCDEF!123",
            "01BYE5RZ6QN3ZWBTUFOFD3GSPGOHDJD36K",
        ] {
            assert!(is_onedrive_id(id), "{id}");
        }
        for id in ["", "a/b", "a b", "..", "a.b", &"a".repeat(201)] {
            assert!(!is_onedrive_id(id), "{id}");
        }
    }
}
