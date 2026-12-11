import { ApiFailure } from './ports';
import { OidcSignInRequest, OidcSignIns, oidcAuthorization, oidcSignInOf } from './oidc-sign-ins';

const asked = {
  issuer: 'https://idp.test',
  clientId: 'app',
  scopes: ['openid', 'offline_access', 'read'],
  tokenName: 'MONGODB-OIDC https://idp.test app',
  authorizationEndpoint: 'https://idp.test/authorize',
  tokenEndpoint: 'https://idp.test/token',
};
const request: OidcSignInRequest = { ...asked, redirectUri: 'http://localhost:27097/redirect' };
const failure = (detail: unknown, code = 'database.oidc') =>
  new ApiFailure('Sign in with https://idp.test to use this connection', code, 400, detail);

describe('MONGODB-OIDC sign-ins', () => {
  it('reads the sign-in a failure asks for, and nothing else', () => {
    expect(oidcSignInOf(failure({ oidc: asked }), request.redirectUri)).toEqual(request);
    expect(oidcSignInOf(failure({ oidc: asked }, 'validation'), 'x')).toBeUndefined();
    expect(oidcSignInOf(new Error('x'), 'x')).toBeUndefined();
    expect(oidcSignInOf(failure(undefined), 'x')).toBeUndefined();
    expect(oidcSignInOf(failure({ oidc: { ...asked, tokenEndpoint: '' } }), 'x')).toBeUndefined();
    const { clientId: _client, ...publicClient } = asked;
    const read = oidcSignInOf(failure({ oidc: { ...publicClient, scopes: ['a', 3] } }), 'u');
    expect(read).toEqual({ ...publicClient, scopes: ['a'], redirectUri: 'u' });
    expect(oidcSignInOf(failure({ oidc: { ...asked, scopes: 'x' } }), 'u')?.scopes).toEqual([]);
  });

  it('signs in with PKCE as a public client, keeping the token under its name', () => {
    const rows = oidcAuthorization(request).oauth2;
    const value = (key: string) => rows.find((row) => row.key === key)?.value;
    expect(oidcAuthorization(request).type).toBe('oauth2');
    expect(value('grant_type')).toBe('authorization_code_with_pkce');
    expect(value('authUrl')).toBe('https://idp.test/authorize');
    expect(value('accessTokenUrl')).toBe('https://idp.test/token');
    expect(value('scope')).toBe('openid offline_access read');
    expect(value('redirect_uri')).toBe('http://localhost:27097/redirect');
    expect(value('client_authentication')).toBe('body');
    expect(value('tokenName')).toBe(request.tokenName);
    expect(oidcAuthorization({ ...request, clientId: undefined }).oauth2[3].value).toBe('');
  });

  it('signs in once for the calls that need the same token, and not without a handler', async () => {
    const signIns = new OidcSignIns();
    expect(await signIns.signIn(request)).toBe(false);
    let finish: (done: boolean) => void = () => {};
    const handler = vi.fn(() => new Promise<boolean>((resolve) => (finish = resolve)));
    signIns.signInWith(handler);
    const first = signIns.signIn(request);
    const second = signIns.signIn(request);
    expect(handler).toHaveBeenCalledTimes(1);
    finish(true);
    expect(await first).toBe(true);
    expect(await second).toBe(true);
    // Done: the next one signs in again.
    const third = signIns.signIn(request);
    expect(handler).toHaveBeenCalledTimes(2);
    finish(false);
    expect(await third).toBe(false);
  });
});
