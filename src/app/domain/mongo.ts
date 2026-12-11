/**
 * MongoDB connections: the stored document, the form that edits it and the URI both come
 * from. The URI is kept without its password, which lives in the vault.
 */

import { StoredRoute, readRoute, storedRoute } from './route';
import { Message } from './messages';

export { formatMongoUri, parseMongoUri } from './mongo/uri';
export type { ParsedUri } from './mongo/uri';
export { parseCompassExport } from './mongo/compass';
export type { ImportedConnection } from './mongo/compass';

/** The value of a `connection` document. */
export interface MongoConnectionValue {
  /** `mongodb://` or `mongodb+srv://`, without a password. */
  uri: string;
  /** A `{{vault:…}}` reference. */
  password?: string;
  /** Certificate authority to trust besides the system's, in PEM. */
  caPem?: string;
  /** Client certificate for TLS authentication, in PEM. */
  certPem?: string;
  /** Its key: a `{{vault:…}}` reference. */
  keyPem?: string;
  folder?: string;
  color?: string;
  /** Writes are refused while it is set. */
  readOnly?: boolean;
  /** MCP agents may read it (never write); no connection is exposed unless set. */
  mcp?: boolean;
  /** Fields masked in what MCP agents and the AI assistant read, at any depth. */
  mcpHidden?: string[];
  /** How it reaches its servers: a SOCKS5 proxy or an SSH tunnel; directly without it. */
  nexoRoute?: StoredRoute;
  /** MONGODB-OIDC settings, kept outside the URI as Compass keeps them. */
  oidc?: MongoOidcSettings;
}

/**
 * MONGODB-OIDC: whether the person trusts the connection's servers with the sign-in of their
 * identity provider (otherwise only MongoDB Atlas and this computer receive it), whether the
 * server takes the ID token instead of the access token, and where the browser sign-in
 * returns (Compass's address when blank).
 */
export interface MongoOidcSettings {
  trusted?: boolean;
  idToken?: boolean;
  redirectUri?: string;
}

/**
 * Where the identity provider returns after the sign-in: Compass's address, so the same
 * application registration serves both.
 */
export const DEFAULT_OIDC_REDIRECT_URI = 'http://localhost:27097/redirect';

/** OIDC settings read defensively; `undefined` when none is set. */
export function oidcSettings(value: unknown): MongoOidcSettings | undefined {
  const source = (value && typeof value === 'object' ? value : {}) as Record<string, unknown>;
  const redirectUri = typeof source['redirectUri'] === 'string' ? source['redirectUri'].trim() : '';
  const settings: MongoOidcSettings = {
    ...(source['trusted'] === true ? { trusted: true } : {}),
    ...(source['idToken'] === true ? { idToken: true } : {}),
    ...(redirectUri ? { redirectUri } : {}),
  };
  return Object.keys(settings).length ? settings : undefined;
}

/** What is wrong with the redirect URI of a MONGODB-OIDC sign-in, if anything. */
export function oidcProblem(auth: AuthChoice, redirectUri: string): string | undefined {
  const uri = redirectUri.trim();
  if (auth !== 'MONGODB-OIDC' || !uri) return undefined;
  return /^https?:\/\/[^/\s]+/i.test(uri)
    ? undefined
    : 'The redirect URI is an http:// or https:// address';
}

/** A server of a connection, as "Test connection" found it. */
export interface DatabaseHost {
  address: string;
  role: string;
  allowed: boolean;
  reason?: string;
  /** The same, as the message to translate. */
  reasonText?: Message;
}
/** What "Test connection" found. */
export interface ConnectionReport {
  serverVersion: string;
  topology: 'standalone' | 'replicaSet' | 'sharded' | 'loadBalanced';
  replicaSet?: string;
  flavor?: string;
  hosts: DatabaseHost[];
  pingMs: number;
  direct: boolean;
  tls: boolean;
  authMechanism?: string;
}

export type AuthChoice =
  'none' | 'default' | 'SCRAM-SHA-256' | 'SCRAM-SHA-1' | 'MONGODB-X509' | 'MONGODB-OIDC';
export const AUTH_CHOICES: readonly AuthChoice[] = [
  'none',
  'default',
  'SCRAM-SHA-256',
  'SCRAM-SHA-1',
  'MONGODB-X509',
  'MONGODB-OIDC',
];
export const READ_PREFERENCES = [
  '',
  'primary',
  'primaryPreferred',
  'secondary',
  'secondaryPreferred',
  'nearest',
] as const;
/** Colours a connection can be marked with. */
export const CONNECTION_COLORS = [
  '#e5534b',
  '#d4a72c',
  '#57ab5a',
  '#39c5cf',
  '#539bf5',
  '#b083f0',
  '#e275ad',
] as const;

/** Everything the connection form edits; text fields stay text so they can be blank. */
export interface ConnectionForm {
  srv: boolean;
  /** One `host[:port]` per line. */
  hosts: string;
  database: string;
  replicaSet: string;
  auth: AuthChoice;
  username: string;
  authSource: string;
  tls: boolean;
  allowInvalidCertificates: boolean;
  readPreference: string;
  /** `dc:east,rack:1`; one tag set. */
  readPreferenceTags: string;
  w: string;
  wtimeoutMS: string;
  journal: boolean;
  connectTimeoutMS: string;
  socketTimeoutMS: string;
  serverSelectionTimeoutMS: string;
  retryWrites: boolean;
  directConnection: boolean;
  loadBalanced: boolean;
  /** Other options of the URI, kept as written: `appName=x&compressors=zlib`. */
  extra: string;
}

export function emptyConnectionForm(): ConnectionForm {
  return {
    srv: false,
    hosts: 'localhost:27017',
    database: '',
    replicaSet: '',
    auth: 'none',
    username: '',
    authSource: '',
    tls: false,
    allowInvalidCertificates: false,
    readPreference: '',
    readPreferenceTags: '',
    w: '',
    wtimeoutMS: '',
    journal: false,
    connectTimeoutMS: '',
    socketTimeoutMS: '',
    serverSelectionTimeoutMS: '',
    retryWrites: true,
    directConnection: false,
    loadBalanced: false,
    extra: '',
  };
}

/** What is wrong with a form before it is tested or saved, if anything. */
export function connectionProblem(form: ConnectionForm): string | undefined {
  const hosts = form.hosts
    .split(/[\n,]/)
    .map((host) => host.trim())
    .filter(Boolean);
  if (!hosts.length) return 'Add at least one host';
  if (form.srv && hosts.length > 1) return 'A DNS seed list (mongodb+srv) has one host name';
  if (form.srv && hosts.some((host) => /:\d+$/.test(host)))
    return 'A DNS seed list (mongodb+srv) has no port';
  if (form.directConnection && hosts.length > 1) return 'A direct connection goes to one host only';
  if (form.loadBalanced && (hosts.length > 1 || form.replicaSet.trim()))
    return 'A load-balanced connection has one host and no replica set';
  if (['SCRAM-SHA-256', 'SCRAM-SHA-1', 'default'].includes(form.auth) && !form.username.trim())
    return 'Add the user name';
  for (const key of [
    'wtimeoutMS',
    'connectTimeoutMS',
    'socketTimeoutMS',
    'serverSelectionTimeoutMS',
  ] as const) {
    if (form[key].trim() && !/^\d+$/.test(form[key].trim()))
      return 'Timeouts are numbers of milliseconds';
  }
  if (
    form.readPreferenceTags.trim() &&
    !/^[^:,]+:[^:,]*(,[^:,]+:[^:,]*)*$/.test(form.readPreferenceTags.trim())
  )
    return 'Write read preference tags as name:value pairs separated by commas';
  return undefined;
}

/**
 * Whether a document is a MongoDB connection: the connections of the database modules name
 * their driver, and MongoDB's do not.
 */
export function isMongoConnection(document: { kind: string; value?: unknown }): boolean {
  if (document.kind !== 'connection') return false;
  const driver = (document.value as { driver?: unknown } | undefined)?.driver;
  return driver === undefined || driver === 'mongodb';
}

/** The connection documents of a workspace, grouped by folder (no folder first), by name. */
export function connectionFolders<T extends { name: string; value: unknown }>(
  documents: readonly T[],
): { folder: string; connections: T[] }[] {
  const groups = new Map<string, T[]>();
  for (const document of [...documents].sort((a, b) => a.name.localeCompare(b.name))) {
    const folder = connectionValue(document.value).folder?.trim() ?? '';
    groups.set(folder, [...(groups.get(folder) ?? []), document]);
  }
  return [...groups.entries()]
    .sort(([a], [b]) => (a === '' ? -1 : b === '' ? 1 : a.localeCompare(b)))
    .map(([folder, connections]) => ({ folder, connections }));
}

/** A stored value read defensively: documents can come from Git or older versions. */
export function connectionValue(value: unknown): MongoConnectionValue {
  const source = (value && typeof value === 'object' ? value : {}) as Record<string, unknown>;
  const text = (key: string) =>
    typeof source[key] === 'string' ? (source[key] as string) : undefined;
  const route = source['nexoRoute'] ? storedRoute(readRoute(source['nexoRoute'])) : undefined;
  const oidc = oidcSettings(source['oidc']);
  return {
    uri: text('uri') ?? '',
    ...(text('password') ? { password: text('password') } : {}),
    ...(text('caPem') ? { caPem: text('caPem') } : {}),
    ...(text('certPem') ? { certPem: text('certPem') } : {}),
    ...(text('keyPem') ? { keyPem: text('keyPem') } : {}),
    ...(text('folder') ? { folder: text('folder') } : {}),
    ...(text('color') ? { color: text('color') } : {}),
    ...(source['readOnly'] === true ? { readOnly: true } : {}),
    ...(source['mcp'] === true ? { mcp: true } : {}),
    ...(Array.isArray(source['mcpHidden'])
      ? {
          mcpHidden: (source['mcpHidden'] as unknown[]).filter(
            (name): name is string => typeof name === 'string',
          ),
        }
      : {}),
    ...(route ? { nexoRoute: route } : {}),
    ...(oidc ? { oidc } : {}),
  };
}

/** Whether a text is only a vault reference. */
export function isVaultReference(text: string | undefined) {
  return !!text && /^\{\{\s*vault:[^{}]+\}\}$/.test(text.trim());
}
