import { ApiFailure, failureCode } from './ports';

/**
 * MONGODB-OIDC sign-ins. When a MongoDB server asks for a token Nexo does not have, the
 * engine answers `database.oidc` with what to sign in to; the interface signs in in the
 * browser, as an OAuth 2.0 authorization code with PKCE, and keeps the token under the name
 * the engine looks for. The engine renews it from then on.
 */

/** What to sign in to: the detail of a `database.oidc` failure, and where the browser returns. */
export interface OidcSignInRequest {
  issuer: string;
  clientId?: string;
  scopes: string[];
  /** The name the token is kept under, where the engine finds it. */
  tokenName: string;
  authorizationEndpoint: string;
  tokenEndpoint: string;
  redirectUri: string;
}

/** Signs in; whether a token was obtained (`false` when the person cancels). */
export type OidcSignIn = (request: OidcSignInRequest) => Promise<boolean>;

/** Who signs in, and the sign-ins under way. */
export class OidcSignIns {
  private handler?: OidcSignIn;
  private readonly running = new Map<string, Promise<boolean>>();

  /** The interface signs in with `handler` once it can show the sign-in. */
  signInWith(handler: OidcSignIn) {
    this.handler = handler;
  }

  /**
   * Signs in once for every call that needs the same token at the same time; `false` when
   * nobody can show a sign-in.
   */
  signIn(request: OidcSignInRequest): Promise<boolean> {
    const handler = this.handler;
    if (!handler) return Promise.resolve(false);
    const running = this.running.get(request.tokenName);
    if (running) return running;
    const started = handler(request).finally(() => this.running.delete(request.tokenName));
    this.running.set(request.tokenName, started);
    return started;
  }
}

/** The sign-in a failure asks for, when it is a MONGODB-OIDC one. */
export function oidcSignInOf(error: unknown, redirectUri: string): OidcSignInRequest | undefined {
  if (failureCode(error) !== 'database.oidc') return undefined;
  const detail = (error as ApiFailure).detail as { oidc?: Partial<OidcSignInRequest> } | undefined;
  const oidc = detail?.oidc;
  if (!oidc?.issuer || !oidc.tokenName || !oidc.authorizationEndpoint || !oidc.tokenEndpoint)
    return undefined;
  return {
    issuer: oidc.issuer,
    ...(oidc.clientId ? { clientId: oidc.clientId } : {}),
    scopes: Array.isArray(oidc.scopes) ? oidc.scopes.filter((s) => typeof s === 'string') : [],
    tokenName: oidc.tokenName,
    authorizationEndpoint: oidc.authorizationEndpoint,
    tokenEndpoint: oidc.tokenEndpoint,
    redirectUri,
  };
}

/**
 * The OAuth 2.0 authorization the browser sign-in runs with, in Postman's rows: an
 * authorization code with PKCE for a public client (its id in the body, no secret).
 */
export function oidcAuthorization(request: OidcSignInRequest) {
  const row = (key: string, value: string) => ({ key, value, type: 'string' });
  return {
    type: 'oauth2',
    oauth2: [
      row('grant_type', 'authorization_code_with_pkce'),
      row('authUrl', request.authorizationEndpoint),
      row('accessTokenUrl', request.tokenEndpoint),
      row('clientId', request.clientId ?? ''),
      row('scope', request.scopes.join(' ')),
      row('redirect_uri', request.redirectUri),
      row('client_authentication', 'body'),
      row('challengeAlgorithm', 'S256'),
      row('tokenName', request.tokenName),
    ],
  };
}
