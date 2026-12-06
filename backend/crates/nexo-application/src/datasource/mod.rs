//! The databases of the modules (`db.*`). A session is opened on a saved connection and
//! keeps what the rules need (read-only, production), so a statement only names its
//! session. Every statement is checked by `rules` before its driver sees it and recorded in
//! the history; the connection's vault values never come back in an answer or an error.
mod admin;
mod compare;
mod connection;
mod dashboard;
mod explain;
mod history;
mod journal;
mod keyvalue;
mod mock;
mod opening;
mod passwords;
mod rest;
mod route;
mod rows;
mod rules;
mod scripts;
mod search;
mod sessions;
mod structure;
mod tasks;
#[cfg(test)]
mod tests;
mod transactions;
mod transfer;
mod types;

pub(crate) use passwords::Source as PasswordSource;
pub(crate) use sessions::Sessions;

use crate::{
    Application,
    operations::Operation,
    payloads::{
        DbCancelPayload, DbCursorPayload, DbDriverPayload, DbExecutePayload, DbObjectPayload,
        DbSessionPayload, DbSplitPayload, DbTestPayload,
    },
    ports::{DataSources, StatementRequest},
    vault::{redact_error, redact_secrets},
};
use nexo_domain::{
    Error, Result, WorkspaceId,
    sql::{Dialect, StatementKind, classify, split, statement_at},
    text,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sessions::{Session, session_name};
use std::time::Instant;

/// What a statement (all of a script) does, in the dialect of a driver.
pub(crate) fn classify_sql(sql: &str, driver: &str) -> StatementKind {
    rules::classify_all(sql, Dialect::parse(driver)).kind
}

/// Reads a payload already checked against its type.
fn read<T: DeserializeOwned>(payload: Value) -> Result<T> {
    serde_json::from_value(payload)
        .map_err(|error| Error::Validation(nexo_domain::Text::verbatim(error.to_string())))
}

/// An answer of a session's driver without the session's vault values.
fn redacted(answer: Result<Value>, session: &Session) -> Result<Value> {
    answer
        .map(|value| redact_secrets(value, &session.secrets))
        .map_err(|error| redact_error(error, &session.secrets))
}

/// The statements of a script, what each one does, and the one at `offset`.
fn split_script(payload: DbSplitPayload) -> Result<Value> {
    let dialect = Dialect::parse(payload.dialect.as_deref().unwrap_or_default());
    let statements = split(&payload.script, dialect);
    let current = payload.offset.and_then(|offset| {
        let found = statement_at(&statements, offset as usize)?;
        statements.iter().position(|statement| statement == found)
    });
    let listed: Vec<Value> = statements
        .iter()
        .map(|statement| {
            let mut value = json!(statement);
            value["classification"] = json!(classify(&statement.text, dialect));
            value
        })
        .collect();
    Ok(json!({"statements": listed, "current": current}))
}

impl Application {
    pub(crate) async fn datasource(&self, operation: Operation, payload: Value) -> Result<Value> {
        if operation == Operation::DbSplit {
            return split_script(read(payload)?);
        }
        let sources = self.datasources.clone().ok_or_else(|| {
            Error::Unavailable(text!("Database connections are not available here"))
        })?;
        let sources = sources.as_ref();
        // A session whose connection closed is opened again on its next use (DB-25).
        match self.dispatch(sources, operation, payload.clone()).await {
            Err(error) if opening::closed(&error) => {
                self.after_closed(sources, operation, payload, error).await
            }
            answer => answer,
        }
    }

    async fn dispatch(
        &self,
        sources: &dyn DataSources,
        operation: Operation,
        payload: Value,
    ) -> Result<Value> {
        match operation {
            Operation::DbDialect => {
                let payload: DbDriverPayload = read(payload)?;
                sources.driver(&payload.driver).await
            }
            Operation::DbTest => self.test_connection(sources, read(payload)?).await,
            Operation::DbRouteTest => self.test_route(sources, read(payload)?).await,
            Operation::DbConnect => self.connect_session(sources, read(payload)?).await,
            Operation::DbDisconnect => {
                let payload: DbSessionPayload = read(payload)?;
                let name = session_name(&payload.session)?;
                self.sql_sessions.remove(name);
                sources.disconnect(name).await.map(|()| json!({}))
            }
            Operation::DbTree | Operation::DbDescribe | Operation::DbDdl => {
                let payload: DbObjectPayload = read(payload)?;
                let session = self.sql_sessions.get(&payload.session)?;
                let (name, path) = (&payload.session, payload.path.unwrap_or_default());
                let answer = match operation {
                    Operation::DbTree => sources.tree(name, path).await,
                    Operation::DbDescribe => sources.describe(name, path).await,
                    _ => sources.ddl(name, path).await,
                };
                redacted(answer, &session)
            }
            Operation::DbExecute => self.execute_statement(sources, read(payload)?).await,
            Operation::DbFetch | Operation::DbClose => {
                let payload: DbCursorPayload = read(payload)?;
                let session = self.sql_sessions.get(&payload.session)?;
                let (name, cursor) = (&payload.session, &payload.cursor);
                let answer = if operation == Operation::DbFetch {
                    sources.fetch(name, cursor, payload.page_rows).await
                } else {
                    sources.close(name, cursor).await.map(|()| json!({}))
                };
                redacted(answer, &session)
            }
            Operation::DbCancel => {
                let payload: DbCancelPayload = read(payload)?;
                let session = self.sql_sessions.get(&payload.session)?;
                let answer = sources.cancel(&payload.session, &payload.statement).await;
                redacted(answer.map(|()| json!({})), &session)
            }
            Operation::DbTransaction => self.transact(sources, read(payload)?).await,
            Operation::DbTransactions => self.open_transactions(read(payload)?),
            Operation::DbRowsWrite => self.write_rows(sources, read(payload)?).await,
            Operation::DbExplain => self.explain_statement(sources, read(payload)?).await,
            Operation::DbImport => self.import_rows(sources, read(payload)?).await,
            Operation::DbMockRows => self.mock_rows(sources, read(payload)?).await,
            Operation::DbCompareSchema => self.compare_schema(sources, read(payload)?).await,
            Operation::DbCompareScript => self.compare_script(sources, read(payload)?).await,
            Operation::DbCompareData => self.compare_data(sources, read(payload)?).await,
            Operation::DbSyncData => self.sync_data(sources, read(payload)?).await,
            Operation::DbConvert => self.convert_columns(read(payload)?),
            Operation::DbCopy => self.copy_page(sources, read(payload)?).await,
            Operation::DbSearch => self.search_session(sources, read(payload)?).await,
            Operation::DbDdlModel => self.table_model(sources, read(payload)?).await,
            Operation::DbDdlPlan => self.table_plan(sources, read(payload)?).await,
            Operation::DbSessions | Operation::DbLocks => {
                self.server_activity(sources, operation, read(payload)?)
                    .await
            }
            Operation::DbSessionKill => self.kill_session(sources, read(payload)?).await,
            Operation::DbDashboards => self.dashboards(sources, read(payload)?).await,
            Operation::DbDashboardRead => self.read_dashboard(sources, read(payload)?).await,
            Operation::DbKvScan => self.kv_scan(sources, read(payload)?).await,
            Operation::DbKvGet => self.kv_get(sources, read(payload)?).await,
            Operation::DbKvWrite => self.kv_write(sources, read(payload)?).await,
            Operation::DbKvCommand => self.kv_command(sources, read(payload)?).await,
            Operation::DbKvSubscribe => self.kv_subscribe(sources, read(payload)?).await,
            Operation::DbRestRequest => self.rest_request(sources, read(payload)?).await,
            _ => Err(Error::Validation(text!(
                "{operation} is not an operation of the database connections",
                operation
            ))),
        }
    }

    /// Opens a connection, saved or being written, measures it and closes it.
    async fn test_connection(
        &self,
        sources: &dyn DataSources,
        payload: DbTestPayload,
    ) -> Result<Value> {
        let workspace = payload
            .workspace
            .as_deref()
            .map(WorkspaceId::parse)
            .transpose()?;
        let value = self
            .tested_connection(
                workspace.as_ref(),
                payload.connection,
                payload.connection_id,
            )
            .await?;
        let mut values = Vec::new();
        let variables = payload.variables.unwrap_or_default();
        let source = passwords::Source::of(&value);
        let answer = async {
            let mut connection = self
                .resolve_sql_connection(workspace.as_ref(), &value, &variables, &mut values)
                .await?;
            // The password typed in the form, for a connection that keeps none.
            self.supply_password(
                &source,
                None,
                payload.password,
                &mut connection,
                &mut values,
            )
            .await?;
            sources.test(connection).await
        }
        .await;
        answer
            .map(|value| redact_secrets(value, &values))
            .map_err(|error| redact_error(error, &values))
    }

    /// Runs one statement of a session after its rules, and records it in the history.
    async fn execute_statement(
        &self,
        sources: &dyn DataSources,
        payload: DbExecutePayload,
    ) -> Result<Value> {
        let session = self.sql_sessions.get(session_name(&payload.session)?)?;
        let classification = rules::classify_all(&payload.sql, Dialect::parse(&session.driver));
        let confirm = payload.confirm.unwrap_or(false);
        rules::check(
            &session,
            &classification,
            confirm,
            payload.confirm_name.as_deref(),
        )?;
        let request = StatementRequest {
            statement: payload.statement,
            sql: payload.sql.clone(),
            params: payload.params.unwrap_or_default(),
            page_rows: payload.page_rows,
            max_rows: payload.max_rows,
            timeout: session.timeout,
        };
        let started = Instant::now();
        let answer = sources.execute(&payload.session, request).await;
        let took = started.elapsed();
        match redacted(answer, &session) {
            Ok(value) => {
                let writes = matches!(
                    classification.kind,
                    StatementKind::Write | StatementKind::Structure
                );
                let affected = value["affected"].as_u64();
                session
                    .journal
                    .lock()
                    .unwrap()
                    .statement(&payload.sql, took, affected, writes);
                self.hold_open(sources, &payload.session, &session).await;
                self.record_statement(&session, &payload.sql, took, Ok(&value))
                    .await;
                Ok(value)
            }
            Err(error) => {
                self.record_statement(&session, &payload.sql, took, Err(error.text()))
                    .await;
                Err(error)
            }
        }
    }
}
