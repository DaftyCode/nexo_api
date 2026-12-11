import {
  ConnectionForm,
  MongoConnectionValue,
  emptyConnectionForm,
  oidcSettings,
} from '../../domain/mongo';
import { Route, emptyRoute, storedRoute } from '../../domain/route';

/** What the form of a MongoDB connection edits. */
export interface PanelModel extends ConnectionForm {
  name: string;
  folder: string;
  color: string;
  readOnly: boolean;
  /** Exposed to MCP agents, read-only, and the fields they never see. */
  mcp: boolean;
  mcpHidden: string;
  /** Typed here; blank keeps what the vault has. */
  password: string;
  caPem: string;
  certPem: string;
  /** Typed here; blank keeps what the vault has. */
  keyPem: string;
  /** A URI pasted to fill the form. */
  paste: string;
  route: Route;
  /** MONGODB-OIDC: trust the servers with the sign-in, send the ID token, and where the
   * browser returns (Compass's address when blank). */
  oidcTrusted: boolean;
  oidcIdToken: boolean;
  oidcRedirectUri: string;
}

export function emptyModel(): PanelModel {
  return {
    ...emptyConnectionForm(),
    name: 'Local MongoDB',
    folder: '',
    color: '',
    readOnly: false,
    mcp: false,
    mcpHidden: '',
    password: '',
    caPem: '',
    certPem: '',
    keyPem: '',
    paste: '',
    route: emptyRoute(),
    oidcTrusted: false,
    oidcIdToken: false,
    oidcRedirectUri: '',
  };
}

/** Whether a mechanism signs in with a password. */
const usesPassword = (model: PanelModel) => model.auth !== 'none' && model.auth !== 'MONGODB-OIDC';

/** The OIDC settings of the form, only for a connection that signs in with MONGODB-OIDC. */
function oidcOf(model: PanelModel) {
  if (model.auth !== 'MONGODB-OIDC') return undefined;
  return oidcSettings({
    trusted: model.oidcTrusted,
    idToken: model.oidcIdToken,
    redirectUri: model.oidcRedirectUri,
  });
}

/**
 * The connection as it is saved: the form's URI and fields, with the vault references it
 * already had (`stored`) where nothing new was typed.
 */
export function storedValue(
  model: PanelModel,
  stored: MongoConnectionValue,
  uri: string,
): MongoConnectionValue {
  const route = storedRoute(model.route);
  const hidden = model.mcpHidden
    .split(',')
    .map((name) => name.trim())
    .filter(Boolean);
  const oidc = oidcOf(model);
  return {
    uri,
    ...(stored.password && usesPassword(model) ? { password: stored.password } : {}),
    ...(model.caPem.trim() ? { caPem: model.caPem.trim() } : {}),
    ...(model.certPem.trim() ? { certPem: model.certPem.trim() } : {}),
    ...(stored.keyPem && model.certPem.trim() ? { keyPem: stored.keyPem } : {}),
    ...(model.folder.trim() ? { folder: model.folder.trim() } : {}),
    ...(model.color ? { color: model.color } : {}),
    ...(model.readOnly ? { readOnly: true } : {}),
    ...(model.mcp ? { mcp: true } : {}),
    ...(hidden.length ? { mcpHidden: hidden } : {}),
    ...(route ? { nexoRoute: route } : {}),
    ...(oidc ? { oidc } : {}),
  };
}

/** The secrets typed in the form, which go to the vault. */
export function typedSecrets(model: PanelModel) {
  return {
    ...(usesPassword(model) && model.password ? { password: model.password } : {}),
    ...(model.keyPem.trim() ? { keyPem: model.keyPem } : {}),
  };
}

/** The OIDC fields of the form from a saved connection. */
export function oidcFields(value: MongoConnectionValue) {
  return {
    oidcTrusted: !!value.oidc?.trusted,
    oidcIdToken: !!value.oidc?.idToken,
    oidcRedirectUri: value.oidc?.redirectUri ?? '',
  };
}
