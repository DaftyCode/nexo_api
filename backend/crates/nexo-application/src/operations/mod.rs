//! Operations clients may run, as types. Adding one makes every exhaustive `match` (the
//! engine dispatch) fail to compile until it is handled, and the TypeScript contract test
//! fails until `src/app/application/operations.ts` is regenerated.
use nexo_domain::{Error, Result, text};

macro_rules! operations {
    ($(#[$meta:meta])* $name:ident, $error:expr, { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($variant),+
        }
        impl $name {
            pub const ALL: &'static [$name] = &[$(Self::$variant),+];
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }
            pub fn parse(text: &str) -> Result<Self> {
                match text {
                    $($text => Ok(Self::$variant),)+
                    _ => Err(Error::Validation($error)),
                }
            }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(self.as_str())
            }
        }
    };
}

operations!(
    /// Execution engine operations.
    Operation, text!("Unknown execution operation"), {
        Request => "request",
        Run => "run",
        RunPause => "run.pause",
        RunResume => "run.resume",
        Cancel => "cancel",
        Import => "import",
        ExportPlan => "export.plan",
        ExportBuild => "export.build",
        ExportSeal => "export.seal",
        ApiInspect => "api.inspect",
        ApiDiff => "api.diff",
        Codegen => "codegen",
        RealtimeConnect => "realtime.connect",
        RealtimeSend => "realtime.send",
        RealtimeClose => "realtime.close",
        RealtimePoll => "realtime.poll",
        RealtimeList => "realtime.list",
        Grpc => "grpc",
        SshTest => "ssh.test",
        SshTrust => "ssh.trust",
        MockStart => "mock.start",
        MockStop => "mock.stop",
        MockList => "mock.list",
        DatasetQuery => "dataset.query",
        DatasetImport => "dataset.import",
        DatasetSchema => "dataset.schema",
        DatasetParse => "dataset.parse",
        DatasetDelete => "dataset.delete",
        McpRequest => "mcp.request",
        OauthToken => "oauth.token",
        Oauth2Token => "oauth2.token",
        Oauth2Authorize => "oauth2.authorize",
        Oauth2Tokens => "oauth2.tokens",
        CookiesList => "cookies.list",
        CookiesClear => "cookies.clear",
        CookiesSet => "cookies.set",
        CookiesDelete => "cookies.delete",
        Performance => "performance",
        PerformanceCancel => "performance.cancel",
        AiModels => "ai.models",
        AiChat => "ai.chat",
        AiPoll => "ai.poll",
        AiStop => "ai.stop",
        AiTool => "ai.tool",
        AiContinue => "ai.continue",
        AiLocalStatus => "ai.local.status",
        AiLocalInstall => "ai.local.install",
        AiLocalFile => "ai.local.file",
        AiLocalRemove => "ai.local.remove",
        SharedRead => "shared.read",
        SharedWrite => "shared.write",
        SharedStat => "shared.stat",
        SharedKeyNew => "shared.key.new",
        SharedList => "shared.list",
        SharedDriveSignIn => "shared.drive.signin",
        SharedShare => "shared.share",
        SharedLink => "shared.link",
        SharedSignIn => "shared.signin",
        SharedSync => "shared.sync",
        SharedPoll => "shared.poll",
        SharedStatus => "shared.status",
        SharedResolve => "shared.resolve",
        SharedUnlink => "shared.unlink",
        SharedKey => "shared.key",
        MongoTest => "mongo.test",
        MongoDatabases => "mongo.databases",
        MongoCollections => "mongo.collections",
        MongoStats => "mongo.stats",
        MongoFind => "mongo.find",
        MongoMore => "mongo.more",
        MongoCount => "mongo.count",
        MongoCancel => "mongo.cancel",
        MongoClose => "mongo.close",
        MongoInsert => "mongo.insert",
        MongoUpdate => "mongo.update",
        MongoReplace => "mongo.replace",
        MongoDelete => "mongo.delete",
        MongoUndo => "mongo.undo",
        MongoCollectionCreate => "mongo.collection.create",
        MongoCollectionRename => "mongo.collection.rename",
        MongoCollectionDrop => "mongo.collection.drop",
        MongoDatabaseDrop => "mongo.database.drop",
        MongoIndexes => "mongo.indexes",
        MongoIndexCreate => "mongo.index.create",
        MongoIndexHide => "mongo.index.hide",
        MongoIndexDrop => "mongo.index.drop",
        MongoExplain => "mongo.explain",
        MongoProfile => "mongo.profile",
        MongoProfileSet => "mongo.profile.set",
        MongoProfileEntries => "mongo.profile.entries",
        MongoImport => "mongo.import",
        MongoAggregate => "mongo.aggregate",
        MongoAggregateWrite => "mongo.aggregate.write",
        MongoSchema => "mongo.schema",
        MongoCollectionValidator => "mongo.collection.validator",
        MongoWatch => "mongo.watch",
        MongoShell => "mongo.shell",
        MongoSql => "mongo.sql",
        MongoCompare => "mongo.compare",
        MongoSync => "mongo.sync",
        ModulesList => "modules.list",
        ModulesInstall => "modules.install",
        ModulesInstallFile => "modules.install.file",
        ModulesProgress => "modules.progress",
        ModulesRemove => "modules.remove",
        DbTest => "db.test",
        DbConnect => "db.connect",
        DbDisconnect => "db.disconnect",
        DbTree => "db.tree",
        DbDescribe => "db.describe",
        DbDdl => "db.ddl",
        DbExecute => "db.execute",
        DbFetch => "db.fetch",
        DbClose => "db.close",
        DbCancel => "db.cancel",
        DbTransaction => "db.transaction",
        DbTransactions => "db.transactions",
        DbRowsWrite => "db.rows.write",
        DbExplain => "db.explain",
        DbImport => "db.import",
        DbConvert => "db.convert",
        DbCopy => "db.copy",
        DbSearch => "db.search",
        DbDdlModel => "db.ddl.model",
        DbDdlPlan => "db.ddl.plan",
        DbSessions => "db.sessions",
        DbLocks => "db.locks",
        DbSessionKill => "db.session.kill",
        DbDashboards => "db.dashboards",
        DbDashboardRead => "db.dashboard.read",
        DbSplit => "db.split",
        DbDialect => "db.dialect",
        MonitorStatus => "monitor.status",
        MonitorRun => "monitor.run",
        ResponseCompare => "response.compare",
        MaskApply => "mask.apply",
        SchemaInfer => "schema.infer",
        NativeLocate => "native.locate",
        NativeBackup => "native.backup",
        NativeRestore => "native.restore",
        NativeScript => "native.script",
        NativeStatus => "native.status",
        NativeCancel => "native.cancel",
        DbCompareSchema => "db.compare.schema",
        DbCompareScript => "db.compare.script",
        DbCompareData => "db.compare.data",
        DbSyncData => "db.sync.data",
        DbRouteTest => "db.route.test",
        DbQueryParse => "db.query.parse",
        DbMockRows => "db.mock.rows",
        DbTaskRun => "db.task.run",
        DbKvScan => "db.kv.scan",
        DbKvGet => "db.kv.get",
        DbKvWrite => "db.kv.write",
        DbKvCommand => "db.kv.command",
        DbKvSubscribe => "db.kv.subscribe",
        DbRestRequest => "db.rest.request",
    }
);

operations!(
    /// Git operations on a workspace project, local and with its remotes.
    GitOperation, text!("Unsupported Git operation"), {
        Init => "init",
        Status => "status",
        Diff => "diff",
        Log => "log",
        Branches => "branches",
        Checkout => "checkout",
        Branch => "branch",
        Commit => "commit",
        Stash => "stash",
        Export => "export",
        Files => "files",
        RemoteList => "remote.list",
        RemoteAdd => "remote.add",
        RemoteRemove => "remote.remove",
        Fetch => "fetch",
        Pull => "pull",
        Push => "push",
        Clone => "clone",
    }
);

mod contract;
mod kinds;
#[cfg(test)]
mod tests;

pub use contract::typescript_contract;
