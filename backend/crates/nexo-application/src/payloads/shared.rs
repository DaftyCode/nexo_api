//! Payloads of the collections shared by the team (C-01, and in Google Drive and OneDrive
//! C-02). The team
//! key is never in them: the application reads it from the vault. `shared.read`,
//! `shared.write`, `shared.stat`, `shared.key.new`, `shared.list` and `shared.drive.signin`
//! are the application's own calls to the engine.
use super::*;

payload! {
    /// Where the file of a shared collection is: a synced folder or a network drive
    /// (`path`), a server (`url`, signed in with the vault secret `auth` names), Google Drive
    /// (its `file`, or a new file `name` in a `folder`, reached with `client`) or OneDrive
    /// (the same in its `drive`, or the `link` a person pasted before Graph says what it is,
    /// with the `address` Graph gives).
    closed SharedLocation {
        required { kind "kind": String => "'folder' | 'url' | 'drive' | 'onedrive'" }
        optional {
            path "path": String => "string",
            url "url": String => "string",
            auth "auth": Map<String, Value> => "{\n    scheme: 'basic' | 'bearer';\n    user?: string;\n    secretName: string;\n  }",
            file "file": String => "string",
            folder "folder": String => "string",
            name "name": String => "string",
            resource_key "resourceKey": String => "string",
            drive "drive": String => "string",
            link "link": String => "string",
            address "address": String => "string",
            client "client": SharedCloudClient => "SharedCloudClient",
        }
    }
}

payload! {
    /// The person's own OAuth client: of Google, to reach every file of their Drive (its
    /// secret is in the vault under `secretName`), or of Microsoft, registered in the
    /// directory (`tenant`) of their organization.
    closed SharedCloudClient {
        required { id "id": String => "string" }
        optional {
            secret_name "secretName": String => "string",
            tenant "tenant": String => "string",
        }
    }
}

payload! {
    /// How Nexo signs in to the server of a shared collection; the secret goes to the vault.
    closed SharedCredential {
        required { scheme "scheme": String => "'none' | 'basic' | 'bearer'" }
        optional {
            user "user": String => "string",
            secret "secret": String => "string",
        }
    }
}

payload! {
    /// `shared.read`: the file, opened with the team key when it is sealed.
    closed SharedReadPayload {
        required { location "location": SharedLocation => "SharedLocation" }
        optional { workspace "workspace": String => "string" }
    }
}

payload! {
    /// `shared.write`: the file, written only if it is still at version `expected`.
    closed SharedWritePayload {
        required {
            location "location": SharedLocation => "SharedLocation",
            content "content": Map<String, Value> => "Record<string, unknown>",
        }
        optional {
            workspace "workspace": String => "string",
            expected "expected": String => "string",
        }
    }
}

payload! {
    /// `shared.list`: the shared collections of a folder of Google Drive (with the files
    /// `picked` in it in Google's file picker), or what a link of OneDrive names (with the
    /// shared collections of a folder).
    closed SharedListPayload {
        required { location "location": SharedLocation => "SharedLocation" }
        optional {
            workspace "workspace": String => "string",
            picked "picked": Vec<String> => "readonly string[]",
        }
    }
}

payload! {
    /// `shared.drive.signin`: the sign-in to Google Drive (or to OneDrive, its `provider`)
    /// in the system browser, with Google's file picker on the files or the folder to `pick`.
    closed SharedDriveSignInPayload {
        required { pick "pick": Vec<String> => "readonly string[]" }
        optional {
            workspace "workspace": String => "string",
            folder "folder": bool => "boolean",
            provider "provider": String => "'drive' | 'onedrive'",
            open_browser "openBrowser": bool => "boolean",
        }
    }
}

payload! {
    /// `shared.signin`: signs in to Google Drive or OneDrive for the link of a file or a
    /// folder (`drive`, `onedrive`) or for a collection already shared there. Google's file
    /// picker lets the person pick the folder itself only when `sharing` in it.
    closed SharedSignInPayload {
        required { workspace "workspace": String => "string" }
        optional {
            drive "drive": String => "string",
            onedrive "onedrive": String => "string",
            collection "collection": String => "string",
            client "client": SharedCloudClient => "SharedCloudClient",
            sharing "sharing": bool => "boolean",
            open_browser "openBrowser": bool => "boolean",
        }
    }
}

payload! {
    /// `shared.stat`: the size and time of change of files, read on this computer only.
    closed SharedStatPayload {
        required { paths "paths": Vec<String> => "readonly string[]" }
        optional { workspace "workspace": String => "string" }
    }
}

payload! {
    /// `shared.share`: writes a collection, and the environments chosen, to a new file that
    /// the team will keep in sync, in a folder (`path`), on a server (`url`) or in a folder of
    /// Google Drive or OneDrive (`drive`, `onedrive`: its link); sealed with a new team key
    /// when `encrypt` is not `false`.
    closed SharedSharePayload {
        required {
            workspace "workspace": String => "string",
            collection "collection": String => "string",
        }
        optional {
            path "path": String => "string",
            url "url": String => "string",
            credential "credential": SharedCredential => "SharedCredential",
            drive "drive": String => "string",
            onedrive "onedrive": String => "string",
            client "client": SharedCloudClient => "SharedCloudClient",
            picked "picked": Vec<String> => "readonly string[]",
            encrypt "encrypt": bool => "boolean",
            environments "environments": Vec<String> => "readonly string[]",
        }
    }
}

payload! {
    /// `shared.link`: brings a shared collection into the workspace from a folder (`path`),
    /// a server (`url`), Google Drive (`drive`, the link of a file or of a folder whose
    /// collections all come in, with the files `picked` in Google's file picker) or OneDrive
    /// (`onedrive`, the same), opened with the team `key` pasted when it is sealed.
    closed SharedLinkPayload {
        required { workspace "workspace": String => "string" }
        optional {
            path "path": String => "string",
            url "url": String => "string",
            credential "credential": SharedCredential => "SharedCredential",
            drive "drive": String => "string",
            onedrive "onedrive": String => "string",
            client "client": SharedCloudClient => "SharedCloudClient",
            picked "picked": Vec<String> => "readonly string[]",
            key "key": String => "string",
        }
    }
}

payload! {
    /// `shared.poll`: the files that changed; a server is asked only when the workspace
    /// is `opening`.
    closed SharedPollPayload {
        required {}
        optional {
            workspace "workspace": String => "string",
            opening "opening": bool => "boolean",
        }
    }
}

payload! {
    /// `shared.sync`, `shared.unlink` and `shared.key`: a shared collection of a workspace.
    closed SharedCollectionPayload {
        required {
            workspace "workspace": String => "string",
            collection "collection": String => "string",
        }
        optional {}
    }
}

payload! {
    /// `shared.resolve`: keeps one side of an element both people changed.
    closed SharedResolvePayload {
        required {
            workspace "workspace": String => "string",
            collection "collection": String => "string",
            id "id": String => "string",
            keep "keep": String => "'mine' | 'theirs'",
        }
        optional {}
    }
}
