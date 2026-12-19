//! The application ports the engine implements: execution, the vault (vault.rs) and the
//! egress policy (network.rs).
use super::*;
use nexo_domain::text;

mod network;

#[async_trait]
impl ExecutionGateway for Engine {
    async fn execute(&self, operation: Operation, payload: Value) -> Result<Value> {
        let payload = self.with_secret_hosts(payload).await?;
        match operation {
            Operation::Request => {
                let payload = self.prepare_oauth2(payload).await;
                self.runs.request(payload, true).await
            }
            Operation::Run if payload["action"] == "status" => self
                .runs
                .status(id(&payload), &runner::Cursor::from_value(&payload["after"])),
            Operation::Run => {
                let payload = self.prepare_oauth2(payload).await;
                let job = self.runs.start(payload)?;
                Ok(json!({"id": job.id(), "state": "running"}))
            }
            Operation::Cancel => self.runs.cancel(id(&payload)),
            Operation::MongoShell => shell::run(self.databases.clone(), payload).await,
            Operation::MongoSql => sql::translate(payload["sql"].as_str().unwrap_or_default()),
            Operation::DbQueryParse => crate::sql_model::parse_payload(&payload),
            Operation::RunPause => self.runs.pause(id(&payload)),
            Operation::RunResume => self.runs.resume(id(&payload)),
            // PBKDF2 keeps a thread busy for a moment: not one of the server's.
            Operation::Import => blocking(move || exported::open(interchange::import(&payload)?, &payload)).await,
            Operation::ExportSeal => blocking(move || exported::seal(&payload)).await,
            Operation::ApiInspect => api_spec::inspect(&payload),
            Operation::ApiDiff => api_spec::compare(&payload),
            Operation::ResponseCompare => compare::responses(&payload),
            Operation::SchemaInfer => compare::infer_schema(&payload),
            Operation::MaskApply => masking::apply(&self.vault, &payload).await,
            Operation::Codegen => interchange::generate(&payload),
            Operation::RealtimeConnect => self.realtime.connect(&payload).await,
            Operation::RealtimeSend => self.realtime.send(&payload),
            Operation::RealtimeClose => self.realtime.disconnect(&payload),
            Operation::RealtimePoll => self.realtime.poll(&payload),
            Operation::RealtimeList => Ok(self.realtime.list()),
            Operation::Grpc => grpc::request(&payload, &self.egress, &self.mocks.ports()).await,
            Operation::SshTest => {
                crate::route::ssh::test_profile(&payload, &self.egress, &self.mocks.ports()).await
            }
            Operation::SshTrust => crate::route::ssh::trust_key(&payload),
            Operation::MockStart => self.mocks.start(&payload).await,
            Operation::MockStop => self.mocks.stop(&payload),
            Operation::MockList => Ok(self.mocks.list()),
            Operation::DatasetImport => self.datasets.import(&payload),
            Operation::DatasetQuery => self.dataset_query(payload).await,
            Operation::DatasetSchema => {
                let mut payload = payload;
                payload["sql"] = json!("SELECT * FROM data LIMIT 1");
                self.dataset_query(payload).await
            }
            Operation::DatasetDelete => self.datasets.remove(&payload),
            Operation::DatasetParse => {
                let rows = datasets::parse_rows(&payload)?;
                let total = rows.len();
                Ok(
                    json!({"rows": rows.into_iter().take(10_000).collect::<Vec<_>>(), "total": total}),
                )
            }
            Operation::McpRequest => self.mcp(&payload).await,
            Operation::AiModels => self.assistant.models(&payload).await,
            Operation::AiChat => self.assistant.start(&payload).await,
            Operation::AiPoll => self.assistant.poll(&payload),
            Operation::AiStop => self.assistant.stop(&payload),
            Operation::AiContinue => self.assistant.resume(&payload),
            Operation::SharedRead if crate::shared::is_drive(&payload) => {
                self.drive_read(&payload).await
            }
            Operation::SharedRead if crate::shared::is_onedrive(&payload) => {
                self.onedrive_read(&payload).await
            }
            Operation::SharedRead => {
                crate::shared::read(&payload, &self.egress, &self.mocks.ports()).await
            }
            Operation::SharedWrite if crate::shared::is_drive(&payload) => {
                self.drive_write(&payload).await
            }
            Operation::SharedWrite if crate::shared::is_onedrive(&payload) => {
                self.onedrive_write(&payload).await
            }
            Operation::SharedWrite => {
                crate::shared::write(&payload, &self.egress, &self.mocks.ports()).await
            }
            Operation::SharedList if crate::shared::is_onedrive(&payload) => {
                self.onedrive_list(&payload).await
            }
            Operation::SharedList => self.drive_list(&payload).await,
            Operation::SharedDriveSignIn if payload["provider"] == "onedrive" => {
                self.onedrive_sign_in(&payload).await
            }
            Operation::SharedDriveSignIn => self.drive_sign_in(&payload).await,
            Operation::SharedStat => crate::shared::stat(&payload),
            Operation::SharedKeyNew => Ok(crate::shared::new_key()),
            Operation::OauthToken => self.oauth_token(&payload).await,
            Operation::Oauth2Token => self.oauth2_token(&payload).await,
            Operation::Oauth2Authorize => self.oauth2_authorize(&payload).await,
            Operation::Oauth2Tokens => self.oauth2_tokens(&payload).await,
            Operation::CookiesList => {
                Ok(json!({"cookies": self.runs.jars.list(&cookie_scope(&payload))}))
            }
            Operation::CookiesClear => {
                self.runs.jars.clear(&cookie_scope(&payload));
                Ok(json!({"cleared": true}))
            }
            Operation::CookiesSet => Ok(json!({
                "cookie": self.runs.jars.set(&cookie_scope(&payload), &payload)?
            })),
            Operation::CookiesDelete => Ok(json!({
                "deleted": self.runs.jars.delete(
                    &cookie_scope(&payload),
                    payload["domain"].as_str().unwrap_or(""),
                    payload["path"].as_str().unwrap_or(""),
                    payload["name"].as_str().unwrap_or(""),
                )
            })),
            Operation::Performance if payload["action"] == "status" => {
                self.performance.status(id(&payload))
            }
            Operation::Performance => self.performance.start(&payload),
            Operation::PerformanceCancel => self.performance.cancel(id(&payload)),
            // The application sends these to the document database adapter, never here.
            Operation::MongoTest
            | Operation::MongoDatabases
            | Operation::MongoCollections
            | Operation::MongoStats
            | Operation::MongoFind
            | Operation::MongoMore
            | Operation::MongoCount
            | Operation::MongoCancel
            | Operation::MongoClose
            | Operation::MongoInsert
            | Operation::MongoUpdate
            | Operation::MongoReplace
            | Operation::MongoDelete
            | Operation::MongoUndo
            | Operation::MongoCollectionCreate
            | Operation::MongoCollectionRename
            | Operation::MongoCollectionDrop
            | Operation::MongoDatabaseDrop
            | Operation::MongoIndexes
            | Operation::MongoIndexCreate
            | Operation::MongoIndexHide
            | Operation::MongoIndexDrop
            | Operation::MongoExplain
            | Operation::MongoProfile
            | Operation::MongoProfileSet
            | Operation::MongoProfileEntries
            | Operation::MongoImport
            | Operation::MongoAggregate
            | Operation::MongoAggregateWrite
            | Operation::MongoSchema
            | Operation::MongoCollectionValidator
            | Operation::MongoWatch
            | Operation::MongoCompare
            | Operation::MongoSync
            // The application sends these to the database modules and the local model, and
            // runs the assistant's tools itself.
            | Operation::AiTool
            | Operation::ExportPlan
            | Operation::ExportBuild
            | Operation::SharedShare
            | Operation::SharedSignIn
            | Operation::SharedLink
            | Operation::SharedSync
            | Operation::SharedPoll
            | Operation::SharedStatus
            | Operation::SharedResolve
            | Operation::SharedUnlink
            | Operation::SharedKey
            | Operation::AiLocalStatus
            | Operation::AiLocalInstall
            | Operation::AiLocalFile
            | Operation::AiLocalRemove
            | Operation::ModulesList
            | Operation::ModulesInstall
            | Operation::ModulesInstallFile
            | Operation::ModulesProgress
            | Operation::ModulesRemove
            | Operation::DbTest
            | Operation::DbConnect
            | Operation::DbDisconnect
            | Operation::DbTree
            | Operation::DbDescribe
            | Operation::DbDdl
            | Operation::DbExecute
            | Operation::DbFetch
            | Operation::DbClose
            | Operation::DbCancel
            | Operation::DbTransaction
            | Operation::DbTransactions
            | Operation::DbRowsWrite
            | Operation::DbExplain
            | Operation::DbImport
            | Operation::DbConvert
            | Operation::DbCopy
            | Operation::DbSearch
            | Operation::DbDdlModel
            | Operation::DbDdlPlan
            | Operation::DbSessions
            | Operation::DbLocks
            | Operation::DbSessionKill
            | Operation::DbDashboards
            | Operation::DbDashboardRead
            | Operation::DbSplit
            | Operation::DbDialect
            | Operation::DbCompareSchema
            | Operation::DbCompareScript
            | Operation::DbCompareData
            | Operation::DbSyncData
            | Operation::DbRouteTest
            | Operation::DbMockRows
            | Operation::DbKvScan
            | Operation::DbKvGet
            | Operation::DbKvWrite
            | Operation::DbKvCommand
            | Operation::DbKvSubscribe
            | Operation::DbRestRequest
            // The application schedules the monitors and runs them through `run`.
            | Operation::MonitorStatus
            | Operation::MonitorRun
            | Operation::DbTaskRun
            // The application runs the local client tools through its adapter.
            | Operation::NativeLocate
            | Operation::NativeBackup
            | Operation::NativeRestore
            | Operation::NativeScript
            | Operation::NativeStatus
            | Operation::NativeCancel
            => Err(Error::Validation(text!("{operation} is not an operation of the execution engine", operation))),
        }
    }
}

mod vault;

/// Runs CPU-bound work on a thread of its own.
async fn blocking(work: impl FnOnce() -> Result<Value> + Send + 'static) -> Result<Value> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| Error::Infrastructure(text!("The engine stopped while it worked")))?
}
