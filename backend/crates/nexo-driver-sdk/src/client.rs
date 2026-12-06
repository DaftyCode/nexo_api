//! The protocol from the host's side: each method with its types.
use crate::{
    DriverError, Peer, Result, methods,
    protocol::{
        ConnectParams, ConnectionParams, Ddl, Hello, ObjectDescription, ObjectParams, ServerInfo,
        TestReport, TreeNode, TreeNodes,
    },
    statements::{
        CancelParams, CursorParams, ExecuteParams, ExecuteResult, FetchParams, Page,
        TransactionParams, TransactionState,
    },
    text,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

#[derive(Clone)]
pub struct Client {
    peer: Peer,
}
impl Client {
    pub fn new(peer: Peer) -> Self {
        Self { peer }
    }
    pub fn peer(&self) -> &Peer {
        &self.peer
    }
    /// Asks any method, also the ones this version does not name.
    pub async fn call<P, R>(&self, method: &str, params: &P) -> Result<R>
    where
        P: Serialize + ?Sized,
        R: DeserializeOwned,
    {
        let params = serde_json::to_value(params)
            .map_err(|error| DriverError::invalid(text!("Unwritable request: {error}", error)))?;
        let answer = self.peer.request(method, params).await?;
        serde_json::from_value(answer).map_err(|error| {
            DriverError::internal(text!(
                "The driver answered {method} with something else: {error}",
                method,
                error
            ))
        })
    }
    pub async fn hello(&self) -> Result<Hello> {
        self.call(methods::HELLO, &Value::Null).await
    }
    pub async fn connect(&self, params: &ConnectParams) -> Result<ServerInfo> {
        self.call(methods::CONNECT, params).await
    }
    pub async fn test(&self, params: &ConnectParams) -> Result<TestReport> {
        self.call(methods::TEST, params).await
    }
    pub async fn disconnect(&self, connection: &str) -> Result<()> {
        let params = ConnectionParams {
            connection: connection.to_owned(),
        };
        self.call(methods::DISCONNECT, &params).await
    }
    pub async fn tree(&self, params: &ObjectParams) -> Result<Vec<TreeNode>> {
        let nodes: TreeNodes = self.call(methods::TREE, params).await?;
        Ok(nodes.nodes)
    }
    pub async fn describe(&self, params: &ObjectParams) -> Result<ObjectDescription> {
        self.call(methods::DESCRIBE, params).await
    }
    pub async fn ddl(&self, params: &ObjectParams) -> Result<Ddl> {
        self.call(methods::DDL, params).await
    }
    pub async fn execute(&self, params: &ExecuteParams) -> Result<ExecuteResult> {
        self.call(methods::EXECUTE, params).await
    }
    pub async fn fetch(&self, params: &FetchParams) -> Result<Page> {
        self.call(methods::FETCH, params).await
    }
    pub async fn close(&self, params: &CursorParams) -> Result<()> {
        self.call(methods::CLOSE, params).await
    }
    pub async fn cancel(&self, params: &CancelParams) -> Result<()> {
        self.call(methods::CANCEL, params).await
    }
    pub async fn transaction(&self, params: &TransactionParams) -> Result<TransactionState> {
        self.call(methods::TRANSACTION, params).await
    }
    pub async fn rows_write(
        &self,
        params: &crate::rows::RowsWriteParams,
    ) -> Result<crate::rows::RowsWritten> {
        self.call(methods::ROWS_WRITE, params).await
    }
    pub async fn explain(
        &self,
        params: &crate::explain::ExplainParams,
    ) -> Result<crate::explain::Plan> {
        self.call(methods::EXPLAIN, params).await
    }
    pub async fn import(
        &self,
        params: &crate::import::ImportParams,
    ) -> Result<crate::import::Imported> {
        self.call(methods::IMPORT, params).await
    }
    pub async fn search(
        &self,
        params: &crate::search::SearchParams,
    ) -> Result<crate::search::SearchResult> {
        self.call(methods::SEARCH, params).await
    }
    pub async fn sessions(
        &self,
        params: &crate::admin::AdminParams,
    ) -> Result<crate::admin::SessionList> {
        self.call(methods::SESSIONS, params).await
    }
    pub async fn locks(
        &self,
        params: &crate::admin::AdminParams,
    ) -> Result<crate::admin::LockList> {
        self.call(methods::LOCKS, params).await
    }
    pub async fn kill(&self, params: &crate::admin::KillParams) -> Result<crate::admin::Killed> {
        self.call(methods::KILL, params).await
    }
    pub async fn dashboards(
        &self,
        params: &crate::dashboard::DashboardParams,
    ) -> Result<crate::dashboard::Dashboards> {
        self.call(methods::DASHBOARDS, params).await
    }
    pub async fn ddl_model(
        &self,
        params: &crate::ddl::DdlModelParams,
    ) -> Result<crate::ddl::DdlModel> {
        self.call(methods::DDL_MODEL, params).await
    }
    pub async fn ddl_plan(
        &self,
        params: &crate::ddl::DdlPlanParams,
    ) -> Result<crate::ddl::DdlPlan> {
        self.call(methods::DDL_PLAN, params).await
    }
}
