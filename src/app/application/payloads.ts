// Generated from backend/crates/nexo-application/src/payloads.rs.
// Regenerate with `NEXO_UPDATE_CONTRACTS=1 cargo test -p nexo-application`.
import type { ExecutionOperation } from './operations';

export interface VariableRow {
  key: string;
  value?: unknown;
  enabled?: boolean;
  disabled?: boolean;
  type?: string;
  [field: string]: unknown;
}

export interface ExecutionContext {
  ancestors?: readonly object[];
}

export interface RunCursor {
  results?: number;
  assertions?: number;
  logs?: number;
}

export interface FileAttachment {
  src: string;
  content: string;
  contentType?: string;
}

export interface CookieKey {
  domain: string;
  path: string;
  name: string;
}

export interface GitFile {
  id: string;
  value: unknown;
}

export interface MongoConnection {
  uri: string;
  password?: string;
  caPem?: string;
  certPem?: string;
  keyPem?: string;
  route?: {
    via?: 'direct' | 'http' | 'socks5' | 'ssh';
    host?: string;
    port?: number | string;
    username?: string;
    password?: string;
    remoteDns?: boolean;
    profile?: string;
  };
  oidc?: MongoOidc;
  sshProfiles?: never;
}

export interface MongoOidc {
  trusted?: boolean;
  idToken?: boolean;
  redirectUri?: string;
}

export interface MongoCollectionRef {
  connection: MongoConnection;
  database: string;
  collection: string;
}

export interface ComparedHeader {
  key: string;
  value: string;
  [field: string]: unknown;
}

export interface ComparedResponse {
  status?: number;
  statusText?: string;
  headers?: readonly ComparedHeader[];
  body?: string;
  bodyEncoding?: string;
  truncated?: boolean;
  error?: string;
}

export interface CompareSide {
  session: string;
  path: readonly string[];
  table?: boolean;
}

export interface CompareTable {
  session: string;
  path: readonly string[];
  table: string;
  schema?: string;
}

export interface AiMessage {
  role: 'user' | 'assistant';
  text: string;
}

export interface AiContext {
  place?: 'request' | 'sql' | 'mongo';
  request?: Record<string, unknown>;
  response?: Record<string, unknown>;
  collectionId?: string;
  connection?: string;
  connectionId?: string;
  engine?: string;
  database?: string;
  collection?: string;
  script?: string;
  query?: string;
  error?: string;
  plan?: string;
}

export interface AiToolResult {
  id: string;
  text: string;
  error?: boolean;
}

export interface SharedLocation {
  kind: 'folder' | 'url' | 'drive' | 'onedrive';
  path?: string;
  url?: string;
  auth?: {
    scheme: 'basic' | 'bearer';
    user?: string;
    secretName: string;
  };
  file?: string;
  folder?: string;
  name?: string;
  resourceKey?: string;
  drive?: string;
  link?: string;
  address?: string;
  client?: SharedCloudClient;
}

export interface SharedCredential {
  scheme: 'none' | 'basic' | 'bearer';
  user?: string;
  secret?: string;
}

export interface SharedCloudClient {
  id: string;
  secretName?: string;
  tenant?: string;
}

export interface RequestPayload {
  workspace?: string;
  id?: string;
  request?: object;
  item?: object;
  collection?: object;
  variables?: readonly VariableRow[];
  globals?: readonly VariableRow[];
  environment?: string;
  context?: ExecutionContext;
  timeout?: number;
  strictSSL?: boolean;
  followRedirects?: boolean;
  trustRedirectCredentials?: boolean;
  transport?: unknown;
  files?: readonly FileAttachment[];
}

export interface RunPayload {
  workspace?: string;
  action?: 'status';
  id?: string;
  after?: RunCursor;
  request?: object;
  item?: object;
  collection?: object;
  variables?: readonly VariableRow[];
  globals?: readonly VariableRow[];
  environment?: string;
  context?: ExecutionContext;
  data?: readonly unknown[];
  iterations?: number;
  delay?: number;
  globalTimeout?: number;
  timeout?: number;
  strictSSL?: boolean;
  followRedirects?: boolean;
  trustRedirectCredentials?: boolean;
  transport?: unknown;
  files?: readonly FileAttachment[];
}

export interface IdPayload {
  id: string;
  workspace?: string;
}

export interface ImportPayload {
  content: string;
  workspace?: string;
  files?: readonly { path: string; content: string }[];
  archive?: string;
  password?: string;
}

export interface ExportPlanPayload {
  workspace: string;
  documents: readonly string[];
}

export interface ExportBuildPayload {
  workspace: string;
  documents: readonly string[];
  include: readonly string[];
  password?: string;
}

export interface ExportSealPayload {
  password: string;
  contents: readonly unknown[];
}

export interface ApiInspectPayload {
  source: string;
  workspace?: string;
}

export interface ApiDiffPayload {
  base: string;
  source: string;
  workspace?: string;
}

export interface CodegenPayload {
  workspace?: string;
  request?: object;
  language?: string;
  variant?: string;
  followRedirects?: boolean;
}

export interface RealtimeConnectPayload {
  workspace?: string;
  protocol?: string;
  url?: string;
  headers?: Record<string, string> | readonly object[];
  subprotocols?: readonly string[];
  path?: string;
  transports?: string;
  auth?: Record<string, unknown>;
  clientId?: string;
  clean?: boolean;
  username?: string;
  password?: string;
  topic?: string;
  qos?: number;
  strictSSL?: boolean;
  caPem?: string;
  certPem?: string;
  keyPem?: string;
  tls?: boolean;
  saslMechanism?: string;
  query?: string;
  variables?: unknown;
  operationName?: string;
  graphqlProtocol?: string;
  connectionParams?: unknown;
  route?: {
    via?: 'direct' | 'http' | 'socks5' | 'ssh';
    host?: string;
    port?: number | string;
    username?: string;
    password?: string;
    remoteDns?: boolean;
    profile?: string;
  };
}

export interface RealtimeSendPayload {
  id: string;
  workspace?: string;
  action?: string;
  message?: unknown;
  topic?: string;
  event?: string;
  qos?: number;
  retain?: boolean;
  key?: string;
  partition?: number;
  headers?: Record<string, string> | readonly object[];
  from?: 'earliest' | 'latest' | 'offset';
  offset?: number;
}

export interface RealtimePollPayload {
  id: string;
  workspace?: string;
  after?: number;
}

export interface WorkspacePayload {
  workspace?: string;
}

export interface GrpcPayload {
  workspace?: string;
  url?: string;
  proto?: string;
  reflection?: boolean;
  service?: string;
  method?: string;
  tls?: boolean;
  caPem?: string;
  certPem?: string;
  keyPem?: string;
  message?: unknown;
  messages?: readonly unknown[];
  metadata?: unknown;
  timeout?: number;
  route?: {
    via?: 'direct' | 'http' | 'socks5' | 'ssh';
    host?: string;
    port?: number | string;
    username?: string;
    password?: string;
    remoteDns?: boolean;
    profile?: string;
  };
}

export interface SshTestPayload {
  profile: string;
  workspace?: string;
}

export interface SshTrustPayload {
  host: string;
  port: number;
  fingerprint: string;
  workspace?: string;
}

export interface MockStartPayload {
  workspace?: string;
  id?: string;
  port?: number;
  examples?: readonly object[];
}

export interface DatasetQueryPayload {
  id: string;
  sql: string;
  workspace?: string;
}

export interface DatasetRowsPayload {
  workspace?: string;
  id?: string;
  content?: string;
  rows?: readonly unknown[];
}

export interface McpRequestPayload {
  workspace?: string;
  url?: string;
  method?: string;
  params?: unknown;
  headers?: Record<string, string> | readonly object[];
  sessionId?: string;
}

export interface OauthTokenPayload {
  url: string;
  workspace?: string;
  fields?: Record<string, unknown>;
  headers?: Record<string, string> | readonly object[];
}

export interface Oauth2TokenPayload {
  workspace?: string;
  tokenId?: string;
  request?: object;
  item?: object;
  collection?: object;
  variables?: readonly VariableRow[];
  globals?: readonly VariableRow[];
  context?: ExecutionContext;
}

export interface Oauth2AuthorizePayload {
  workspace?: string;
  action?: 'start' | 'status' | 'open' | 'complete' | 'cancel';
  session?: string;
  url?: string;
  openBrowser?: boolean;
  request?: object;
  item?: object;
  collection?: object;
  variables?: readonly VariableRow[];
  globals?: readonly VariableRow[];
  context?: ExecutionContext;
}

export interface Oauth2TokensPayload {
  workspace?: string;
  action?: 'list' | 'details' | 'delete' | 'add';
  id?: string;
  name?: string;
  accessToken?: string;
  refreshToken?: string;
  idToken?: string;
  expiresIn?: number;
}

export interface CookieSetPayload {
  name: string;
  value: string;
  domain: string;
  workspace?: string;
  path?: string;
  expires?: number;
  includeSubdomains?: boolean;
  secure?: boolean;
  httpOnly?: boolean;
  sameSite?: 'Strict' | 'Lax' | 'None';
  original?: CookieKey;
}

export interface CookieDeletePayload {
  domain: string;
  path: string;
  name: string;
  workspace?: string;
}

export interface PerformancePayload {
  workspace?: string;
  action?: 'status';
  id?: string;
  request?: object;
  users?: number;
  duration?: number;
  profile?: string;
  variables?: readonly VariableRow[];
  globals?: readonly VariableRow[];
  environment?: string;
  context?: ExecutionContext;
  strictSSL?: boolean;
  followRedirects?: boolean;
}

export interface AiModelsPayload {
  provider: 'anthropic' | 'openai' | 'gemini' | 'compatible' | 'local';
  workspace?: string;
  baseUrl?: string;
  route?: {
    via?: 'direct' | 'http' | 'socks5' | 'ssh';
    profile?: string;
  };
  caPem?: string;
}

export interface AiChatPayload {
  provider: 'anthropic' | 'openai' | 'gemini' | 'compatible' | 'local';
  model: string;
  messages: readonly AiMessage[];
  workspace?: string;
  baseUrl?: string;
  system?: string;
  effort?: 'low' | 'medium' | 'high' | 'xhigh' | 'max';
  route?: {
    via?: 'direct' | 'http' | 'socks5' | 'ssh';
    profile?: string;
  };
  caPem?: string;
  tools?: 'request' | 'sql' | 'mongo';
}

export interface AiPollPayload {
  id: string;
  workspace?: string;
  after?: number;
  thinkingAfter?: number;
}

export interface AiToolPayload {
  name: string;
  workspace?: string;
  input?: Record<string, unknown>;
  context?: AiContext;
  bodies?: boolean;
}

export interface AiContinuePayload {
  id: string;
  results: readonly AiToolResult[];
  workspace?: string;
}

export interface AiLocalInstallPayload {
  workspace?: string;
  model?: 'qwen3.5-9b' | 'qwen3.5-4b';
}

export interface AiLocalFilePayload {
  path: string;
  workspace?: string;
}

export interface SharedReadPayload {
  location: SharedLocation;
  workspace?: string;
}

export interface SharedWritePayload {
  location: SharedLocation;
  content: Record<string, unknown>;
  workspace?: string;
  expected?: string;
}

export interface SharedStatPayload {
  paths: readonly string[];
  workspace?: string;
}

export interface SharedListPayload {
  location: SharedLocation;
  workspace?: string;
  picked?: readonly string[];
}

export interface SharedDriveSignInPayload {
  pick: readonly string[];
  workspace?: string;
  folder?: boolean;
  provider?: 'drive' | 'onedrive';
  openBrowser?: boolean;
}

export interface SharedSharePayload {
  workspace: string;
  collection: string;
  path?: string;
  url?: string;
  credential?: SharedCredential;
  drive?: string;
  onedrive?: string;
  client?: SharedCloudClient;
  picked?: readonly string[];
  encrypt?: boolean;
  environments?: readonly string[];
}

export interface SharedLinkPayload {
  workspace: string;
  path?: string;
  url?: string;
  credential?: SharedCredential;
  drive?: string;
  onedrive?: string;
  client?: SharedCloudClient;
  picked?: readonly string[];
  key?: string;
}

export interface SharedSignInPayload {
  workspace: string;
  drive?: string;
  onedrive?: string;
  collection?: string;
  client?: SharedCloudClient;
  sharing?: boolean;
  openBrowser?: boolean;
}

export interface SharedCollectionPayload {
  workspace: string;
  collection: string;
}

export interface SharedPollPayload {
  workspace?: string;
  opening?: boolean;
}

export interface SharedResolvePayload {
  workspace: string;
  collection: string;
  id: string;
  keep: 'mine' | 'theirs';
}

export interface MongoConnectionPayload {
  connection: MongoConnection;
  workspace?: string;
}

export interface MongoDatabasePayload {
  connection: MongoConnection;
  database: string;
  workspace?: string;
}

export interface MongoCollectionPayload {
  connection: MongoConnection;
  database: string;
  collection: string;
  workspace?: string;
}

export interface MongoFindPayload {
  connection: MongoConnection;
  id: string;
  database: string;
  collection: string;
  workspace?: string;
  filter?: object;
  projection?: object;
  sort?: object;
  collation?: object;
  hint?: string | object;
  skip?: number;
  limit?: number;
  pageSize?: number;
}

export interface MongoMorePayload {
  cursor: string;
  id: string;
  workspace?: string;
  pageSize?: number;
}

export interface MongoCountPayload {
  connection: MongoConnection;
  id: string;
  database: string;
  collection: string;
  workspace?: string;
  filter?: object;
  collation?: object;
  hint?: string | object;
  skip?: number;
  limit?: number;
}

export interface MongoClosePayload {
  cursor: string;
  workspace?: string;
}

export interface MongoInsertPayload {
  connection: MongoConnection;
  connectionId: string;
  database: string;
  collection: string;
  documents: readonly object[];
  workspace?: string;
  writeConcern?: object;
}

export interface MongoUpdatePayload {
  connection: MongoConnection;
  connectionId: string;
  database: string;
  collection: string;
  filter: object;
  update: object | readonly object[];
  workspace?: string;
  many?: boolean;
  expected?: number;
  writeConcern?: object;
}

export interface MongoReplacePayload {
  connection: MongoConnection;
  connectionId: string;
  database: string;
  collection: string;
  filter: object;
  replacement: object;
  workspace?: string;
  writeConcern?: object;
}

export interface MongoDeletePayload {
  connection: MongoConnection;
  connectionId: string;
  database: string;
  collection: string;
  filter: object;
  workspace?: string;
  many?: boolean;
  expected?: number;
  confirm?: string;
  writeConcern?: object;
}

export interface MongoUndoPayload {
  connection: MongoConnection;
  connectionId: string;
  change: string;
  workspace?: string;
}

export interface MongoCollectionCreatePayload {
  connection: MongoConnection;
  connectionId: string;
  database: string;
  collection: string;
  workspace?: string;
  options?: object;
}

export interface MongoCollectionRenamePayload {
  connection: MongoConnection;
  connectionId: string;
  database: string;
  collection: string;
  to: string;
  workspace?: string;
}

export interface MongoCollectionDropPayload {
  connection: MongoConnection;
  connectionId: string;
  database: string;
  collection: string;
  confirm: string;
  workspace?: string;
}

export interface MongoDatabaseDropPayload {
  connection: MongoConnection;
  connectionId: string;
  database: string;
  confirm: string;
  workspace?: string;
}

export interface MongoIndexCreatePayload {
  connection: MongoConnection;
  connectionId: string;
  database: string;
  collection: string;
  keys: object;
  workspace?: string;
  options?: object;
}

export interface MongoIndexHidePayload {
  connection: MongoConnection;
  connectionId: string;
  database: string;
  collection: string;
  name: string;
  hidden: boolean;
  workspace?: string;
}

export interface MongoIndexDropPayload {
  connection: MongoConnection;
  connectionId: string;
  database: string;
  collection: string;
  name: string;
  confirm: string;
  workspace?: string;
}

export interface MongoExplainPayload {
  connection: MongoConnection;
  id: string;
  database: string;
  collection: string;
  workspace?: string;
  verbosity?: 'queryPlanner' | 'executionStats';
  filter?: object;
  projection?: object;
  sort?: object;
  collation?: object;
  hint?: string | object;
  skip?: number;
  limit?: number;
  pipeline?: readonly object[];
}

export interface MongoProfilePayload {
  connection: MongoConnection;
  database: string;
  workspace?: string;
}

export interface MongoProfileSetPayload {
  connection: MongoConnection;
  connectionId: string;
  database: string;
  level: 0 | 1 | 2;
  workspace?: string;
  slowms?: number;
}

export interface MongoProfileEntriesPayload {
  connection: MongoConnection;
  database: string;
  workspace?: string;
  collection?: string;
  limit?: number;
}

export interface MongoImportPayload {
  connection: MongoConnection;
  connectionId: string;
  database: string;
  collection: string;
  documents: readonly object[];
  workspace?: string;
  mode?: 'insert' | 'upsert';
  key?: readonly string[];
  clearConfirm?: string;
  ordered?: boolean;
  writeConcern?: object;
}

export interface MongoAggregatePayload {
  connection: MongoConnection;
  id: string;
  database: string;
  collection: string;
  pipeline: readonly object[];
  workspace?: string;
  collation?: object;
  hint?: string | object;
  allowDiskUse?: boolean;
  maxTimeMS?: number;
  pageSize?: number;
}

export interface MongoAggregateWritePayload {
  connection: MongoConnection;
  connectionId: string;
  id: string;
  database: string;
  collection: string;
  pipeline: readonly object[];
  confirm: string;
  workspace?: string;
  collation?: object;
  hint?: string | object;
  allowDiskUse?: boolean;
  maxTimeMS?: number;
}

export interface MongoSchemaPayload {
  connection: MongoConnection;
  id: string;
  database: string;
  collection: string;
  workspace?: string;
  size?: number;
  filter?: object;
}

export interface MongoCollectionValidatorPayload {
  connection: MongoConnection;
  connectionId: string;
  database: string;
  collection: string;
  validator: object;
  confirm: string;
  workspace?: string;
  validationLevel?: 'off' | 'strict' | 'moderate';
  validationAction?: 'error' | 'warn';
}

export interface MongoWatchPayload {
  connection: MongoConnection;
  workspace?: string;
  database?: string;
  collection?: string;
  pipeline?: readonly object[];
  fullDocument?: 'default' | 'updateLookup' | 'whenAvailable' | 'required';
  fullDocumentBeforeChange?: 'off' | 'whenAvailable' | 'required';
  resumeAfter?: string | object;
}

export interface MongoShellPayload {
  connection: string;
  database: string;
  command: string;
  workspace?: string;
  confirm?: string;
  variables?: Record<string, string>;
}

export interface MongoSqlPayload {
  sql: string;
  workspace?: string;
}

export interface MongoComparePayload {
  id: string;
  source: MongoCollectionRef;
  target: MongoCollectionRef;
  workspace?: string;
  filter?: object;
  key?: string;
  ignore?: readonly string[];
  kept?: number;
}

export interface MongoSyncPayload {
  connection: MongoConnection;
  connectionId: string;
  id: string;
  database: string;
  collection: string;
  source: MongoCollectionRef;
  confirm: string;
  workspace?: string;
  filter?: object;
  key?: string;
  ignore?: readonly string[];
  remove?: boolean;
}

export interface ModulePayload {
  id: string;
  workspace?: string;
}

export interface ModuleFilePayload {
  content: string;
  workspace?: string;
}

export interface DbTestPayload {
  workspace?: string;
  connectionId?: string;
  connection?: Readonly<Record<string, unknown>>;
  variables?: Readonly<Record<string, string>>;
  password?: string;
}

export interface DbConnectPayload {
  connectionId: string;
  session: string;
  database?: string;
  workspace?: string;
  variables?: Readonly<Record<string, string>>;
  password?: string;
  readOnly?: boolean;
}

export interface DbSessionPayload {
  session: string;
  workspace?: string;
}

export interface DbObjectPayload {
  session: string;
  path?: readonly string[];
  workspace?: string;
}

export interface DbExecutePayload {
  session: string;
  statement: string;
  sql: string;
  params?: readonly unknown[];
  pageRows?: number;
  maxRows?: number;
  confirm?: boolean;
  confirmName?: string;
  workspace?: string;
}

export interface DbCursorPayload {
  session: string;
  cursor: string;
  pageRows?: number;
  workspace?: string;
}

export interface DbCancelPayload {
  session: string;
  statement: string;
  workspace?: string;
}

export interface DbTransactionPayload {
  session: string;
  action: string;
  isolation?: string;
  workspace?: string;
}

export interface DbTransactionsPayload {
  workspace?: string;
}

export interface DbRowsWritePayload {
  session: string;
  table: string;
  changes: readonly unknown[];
  schema?: string;
  optimistic?: boolean;
  confirm?: boolean;
  workspace?: string;
}

export interface DbExplainPayload {
  session: string;
  statement: string;
  sql: string;
  params?: readonly unknown[];
  mode?: 'estimated' | 'actual';
  confirm?: boolean;
  workspace?: string;
}

export interface DbImportPayload {
  session: string;
  table: string;
  columns: readonly string[];
  rows: readonly (readonly unknown[])[];
  schema?: string;
  mode?: 'insert' | 'upsert';
  key?: readonly string[];
  stopOnError?: boolean;
  first?: number;
  confirm?: boolean;
  workspace?: string;
}

export interface DbConvertPayload {
  session: string;
  table: string;
  columns: readonly { name: string; kind: string; typeName?: string; nullable?: boolean }[];
  schema?: string;
  sourceDriver?: string;
  targetDriver?: string;
  workspace?: string;
}

export interface DbCopyPayload {
  source: string;
  target: string;
  table: string;
  sql?: string;
  cursor?: string;
  schema?: string;
  columns?: readonly string[];
  mode?: 'insert' | 'upsert';
  key?: readonly string[];
  stopOnError?: boolean;
  first?: number;
  pageRows?: number;
  confirm?: boolean;
  workspace?: string;
}

export interface DbSearchPayload {
  session: string;
  statement: string;
  text: string;
  mode?: 'metadata' | 'data';
  kinds?: readonly string[];
  code?: boolean;
  schemas?: readonly string[];
  max?: number;
  tables?: readonly { schema?: string; name: string; path?: readonly string[] }[];
  caseSensitive?: boolean;
  wholeWord?: boolean;
  columns?: readonly ('text' | 'number')[];
  maxRows?: number;
  confirm?: boolean;
  workspace?: string;
}

export interface DbDdlModelPayload {
  session: string;
  path?: readonly string[];
  workspace?: string;
}

export interface DbDdlPlanPayload {
  session: string;
  original?: unknown;
  target?: unknown;
  cascade?: boolean;
  workspace?: string;
}

export interface DbAdminPayload {
  session: string;
  statement: string;
  workspace?: string;
}

export interface DbSessionKillPayload {
  session: string;
  statement: string;
  target: string;
  mode: 'cancel' | 'terminate';
  confirm?: boolean;
  confirmName?: string;
  workspace?: string;
}

export interface DbDashboardReadPayload {
  session: string;
  statement: string;
  sql: string;
  workspace?: string;
}

export interface DbSplitPayload {
  script: string;
  dialect?: string;
  offset?: number;
  workspace?: string;
}

export interface DbQueryParsePayload {
  sql: string;
  dialect?: string;
  workspace?: string;
}

export interface DbMockRowsPayload {
  session: string;
  table: string;
  columns: readonly Record<string, unknown>[];
  seed: number;
  first: number;
  count: number;
  schema?: string;
  write?: boolean;
  workspace?: string;
}

export interface DbTaskRunPayload {
  id: string;
  workspace?: string;
}

export interface DbKvScanPayload {
  session: string;
  pattern?: string;
  type?: string;
  cursor?: string;
  count?: number;
  workspace?: string;
}

export interface DbKvGetPayload {
  session: string;
  key: unknown;
  cursor?: string;
  count?: number;
  workspace?: string;
}

export interface DbKvWritePayload {
  session: string;
  key: unknown;
  action: 'set' | 'rename' | 'expire' | 'delete' | 'put' | 'remove';
  type?: string;
  value?: unknown;
  field?: unknown;
  score?: number;
  index?: number;
  fields?: readonly unknown[];
  to?: unknown;
  ttlMs?: number;
  confirm?: boolean;
  workspace?: string;
}

export interface DbKvCommandPayload {
  session: string;
  line?: string;
  args?: readonly unknown[];
  confirm?: boolean;
  confirmName?: string;
  workspace?: string;
}

export interface DbKvSubscribePayload {
  workspace: string;
  connectionId: string;
  channels?: readonly string[];
  patterns?: readonly string[];
  variables?: Readonly<Record<string, string>>;
}

export interface DbRestRequestPayload {
  session: string;
  method: string;
  path: string;
  body?: unknown;
  confirm?: boolean;
  confirmName?: string;
  workspace?: string;
}

export interface DbDriverPayload {
  driver: string;
  workspace?: string;
}

export interface MonitorStatusPayload {
  workspace: string;
  after?: number;
}

export interface MonitorRunPayload {
  workspace: string;
  id: string;
}

export interface ResponseComparePayload {
  source: ComparedResponse;
  target: ComparedResponse;
  workspace?: string;
  ignore?: readonly string[];
  ignoreHeaders?: readonly string[];
}

export interface MaskApplyPayload {
  workspace: string;
  set?: string;
  rules?: readonly { path: string; method: string; keep?: number }[];
  documents?: readonly unknown[];
  columns?: readonly string[];
  rows?: readonly (readonly unknown[])[];
}

export interface SchemaInferPayload {
  samples: readonly unknown[];
  workspace?: string;
  enums?: boolean;
}

export interface NativeLocatePayload {
  connection: string;
  workspace?: string;
  folder?: string;
  need?: 'backup' | 'server' | 'archive' | 'plain' | 'script';
}

export interface NativeRunPayload {
  connection: string;
  options: Readonly<Record<string, unknown>>;
  workspace?: string;
  database?: string;
  variables?: Readonly<Record<string, string>>;
  confirm?: boolean;
  confirmName?: string;
  timeoutSeconds?: number;
}

export interface DbCompareSchemaPayload {
  source: CompareSide;
  target: CompareSide;
  workspace?: string;
  ignoreComments?: boolean;
  ignoreColumnOrder?: boolean;
  ignoreConstraintNames?: boolean;
  drop?: boolean;
  tables?: readonly string[];
}

export interface DbCompareDataPayload {
  source: CompareTable;
  target: CompareTable;
  workspace?: string;
  key?: readonly string[];
  ignore?: readonly string[];
  filter?: string;
  statement?: string;
  delete?: boolean;
  confirm?: boolean;
  confirmName?: string;
  script?: boolean;
}

export interface DbRouteTestPayload {
  workspace?: string;
  connectionId?: string;
  connection?: Readonly<Record<string, unknown>>;
  variables?: Readonly<Record<string, string>>;
  port?: number;
}

export interface GitPayload {
  workspace?: string;
  branch?: string;
  message?: string;
  files?: readonly GitFile[];
  remote?: string;
  url?: string;
  rebase?: boolean;
  forceWithLease?: boolean;
}

/** The payload of each execution operation, checked by the backend. */
export interface OperationPayloads {
  request: RequestPayload;
  run: RunPayload;
  cancel: IdPayload;
  'run.pause': IdPayload;
  'run.resume': IdPayload;
  import: ImportPayload;
  'export.plan': ExportPlanPayload;
  'export.build': ExportBuildPayload;
  'export.seal': ExportSealPayload;
  'api.inspect': ApiInspectPayload;
  'api.diff': ApiDiffPayload;
  codegen: CodegenPayload;
  'realtime.connect': RealtimeConnectPayload;
  'realtime.send': RealtimeSendPayload;
  'realtime.close': IdPayload;
  'realtime.poll': RealtimePollPayload;
  'realtime.list': WorkspacePayload;
  grpc: GrpcPayload;
  'ssh.test': SshTestPayload;
  'ssh.trust': SshTrustPayload;
  'mock.start': MockStartPayload;
  'mock.stop': IdPayload;
  'mock.list': WorkspacePayload;
  'dataset.query': DatasetQueryPayload;
  'dataset.import': DatasetRowsPayload;
  'dataset.schema': IdPayload;
  'dataset.parse': DatasetRowsPayload;
  'dataset.delete': IdPayload;
  'mcp.request': McpRequestPayload;
  'oauth.token': OauthTokenPayload;
  'oauth2.token': Oauth2TokenPayload;
  'oauth2.authorize': Oauth2AuthorizePayload;
  'oauth2.tokens': Oauth2TokensPayload;
  'cookies.list': WorkspacePayload;
  'cookies.clear': WorkspacePayload;
  'cookies.set': CookieSetPayload;
  'cookies.delete': CookieDeletePayload;
  performance: PerformancePayload;
  'performance.cancel': IdPayload;
  'ai.models': AiModelsPayload;
  'ai.chat': AiChatPayload;
  'ai.poll': AiPollPayload;
  'ai.stop': IdPayload;
  'ai.tool': AiToolPayload;
  'ai.continue': AiContinuePayload;
  'ai.local.status': WorkspacePayload;
  'ai.local.install': AiLocalInstallPayload;
  'ai.local.file': AiLocalFilePayload;
  'ai.local.remove': WorkspacePayload;
  'shared.read': SharedReadPayload;
  'shared.write': SharedWritePayload;
  'shared.stat': SharedStatPayload;
  'shared.key.new': WorkspacePayload;
  'shared.list': SharedListPayload;
  'shared.drive.signin': SharedDriveSignInPayload;
  'shared.share': SharedSharePayload;
  'shared.link': SharedLinkPayload;
  'shared.signin': SharedSignInPayload;
  'shared.sync': SharedCollectionPayload;
  'shared.poll': SharedPollPayload;
  'shared.status': WorkspacePayload;
  'shared.resolve': SharedResolvePayload;
  'shared.unlink': SharedCollectionPayload;
  'shared.key': SharedCollectionPayload;
  'mongo.test': MongoConnectionPayload;
  'mongo.databases': MongoConnectionPayload;
  'mongo.collections': MongoDatabasePayload;
  'mongo.stats': MongoCollectionPayload;
  'mongo.find': MongoFindPayload;
  'mongo.more': MongoMorePayload;
  'mongo.count': MongoCountPayload;
  'mongo.cancel': IdPayload;
  'mongo.close': MongoClosePayload;
  'mongo.insert': MongoInsertPayload;
  'mongo.update': MongoUpdatePayload;
  'mongo.replace': MongoReplacePayload;
  'mongo.delete': MongoDeletePayload;
  'mongo.undo': MongoUndoPayload;
  'mongo.collection.create': MongoCollectionCreatePayload;
  'mongo.collection.rename': MongoCollectionRenamePayload;
  'mongo.collection.drop': MongoCollectionDropPayload;
  'mongo.database.drop': MongoDatabaseDropPayload;
  'mongo.indexes': MongoCollectionPayload;
  'mongo.index.create': MongoIndexCreatePayload;
  'mongo.index.hide': MongoIndexHidePayload;
  'mongo.index.drop': MongoIndexDropPayload;
  'mongo.explain': MongoExplainPayload;
  'mongo.profile': MongoProfilePayload;
  'mongo.profile.set': MongoProfileSetPayload;
  'mongo.profile.entries': MongoProfileEntriesPayload;
  'mongo.import': MongoImportPayload;
  'mongo.aggregate': MongoAggregatePayload;
  'mongo.aggregate.write': MongoAggregateWritePayload;
  'mongo.schema': MongoSchemaPayload;
  'mongo.collection.validator': MongoCollectionValidatorPayload;
  'mongo.watch': MongoWatchPayload;
  'mongo.shell': MongoShellPayload;
  'mongo.sql': MongoSqlPayload;
  'mongo.compare': MongoComparePayload;
  'mongo.sync': MongoSyncPayload;
  'modules.list': WorkspacePayload;
  'modules.install': ModulePayload;
  'modules.install.file': ModuleFilePayload;
  'modules.progress': ModulePayload;
  'modules.remove': ModulePayload;
  'db.test': DbTestPayload;
  'db.connect': DbConnectPayload;
  'db.disconnect': DbSessionPayload;
  'db.tree': DbObjectPayload;
  'db.describe': DbObjectPayload;
  'db.ddl': DbObjectPayload;
  'db.execute': DbExecutePayload;
  'db.fetch': DbCursorPayload;
  'db.close': DbCursorPayload;
  'db.cancel': DbCancelPayload;
  'db.transaction': DbTransactionPayload;
  'db.transactions': DbTransactionsPayload;
  'db.rows.write': DbRowsWritePayload;
  'db.explain': DbExplainPayload;
  'db.import': DbImportPayload;
  'db.convert': DbConvertPayload;
  'db.copy': DbCopyPayload;
  'db.search': DbSearchPayload;
  'db.ddl.model': DbDdlModelPayload;
  'db.ddl.plan': DbDdlPlanPayload;
  'db.sessions': DbAdminPayload;
  'db.locks': DbAdminPayload;
  'db.session.kill': DbSessionKillPayload;
  'db.dashboards': DbSessionPayload;
  'db.dashboard.read': DbDashboardReadPayload;
  'db.split': DbSplitPayload;
  'db.query.parse': DbQueryParsePayload;
  'db.mock.rows': DbMockRowsPayload;
  'db.task.run': DbTaskRunPayload;
  'db.kv.scan': DbKvScanPayload;
  'db.kv.get': DbKvGetPayload;
  'db.kv.write': DbKvWritePayload;
  'db.kv.command': DbKvCommandPayload;
  'db.kv.subscribe': DbKvSubscribePayload;
  'db.rest.request': DbRestRequestPayload;
  'db.dialect': DbDriverPayload;
  'monitor.status': MonitorStatusPayload;
  'monitor.run': MonitorRunPayload;
  'response.compare': ResponseComparePayload;
  'mask.apply': MaskApplyPayload;
  'schema.infer': SchemaInferPayload;
  'native.locate': NativeLocatePayload;
  'native.backup': NativeRunPayload;
  'native.restore': NativeRunPayload;
  'native.script': NativeRunPayload;
  'native.status': IdPayload;
  'native.cancel': IdPayload;
  'db.compare.schema': DbCompareSchemaPayload;
  'db.compare.script': DbCompareSchemaPayload;
  'db.compare.data': DbCompareDataPayload;
  'db.sync.data': DbCompareDataPayload;
  'db.route.test': DbRouteTestPayload;
}

/** The payload of an operation. */
export type PayloadOf<O extends ExecutionOperation> = OperationPayloads[O];
