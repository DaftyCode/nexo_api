use super::*;

payload! {
    /// `export.plan`: what an export of these documents may carry (C-03): the values of
    /// variables and the secrets, never the values themselves.
    closed ExportPlanPayload {
        required {
            workspace "workspace": String => "string",
            documents "documents": Vec<String> => "readonly string[]",
        }
        optional {}
    }
}

payload! {
    /// `export.build`: the documents to export, with the chosen values of variables in the
    /// clear and the chosen secrets sealed with `password`; nothing else of either.
    closed ExportBuildPayload {
        required {
            workspace "workspace": String => "string",
            documents "documents": Vec<String> => "readonly string[]",
            include "include": Vec<String> => "readonly string[]",
        }
        optional { password "password": String => "string" }
    }
}

payload! {
    /// `export.seal`: Nexo's own: seals what each document carries with one password.
    closed ExportSealPayload {
        required {
            password "password": String => "string",
            contents "contents": Vec<Value> => "readonly unknown[]",
        }
        optional {}
    }
}
