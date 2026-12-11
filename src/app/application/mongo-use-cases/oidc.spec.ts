import { ApiFailure } from '../ports';
import { OidcSignIns } from '../oidc-sign-ins';
import { withOidcSignIn } from './oidc';
import { connectionPayload } from './payload';
import type { MongoPorts } from './payload';

const oidc = {
  issuer: 'https://idp.test',
  scopes: ['openid'],
  tokenName: 'MONGODB-OIDC https://idp.test',
  authorizationEndpoint: 'https://idp.test/authorize',
  tokenEndpoint: 'https://idp.test/token',
};
const signInNeeded = () =>
  new ApiFailure('Sign in with https://idp.test to use this connection', 'database.oidc', 400, {
    oidc,
  });

/** An engine that fails with `failures` in turn, then answers `ok`. */
function engine(...failures: unknown[]) {
  const execute = vi.fn(async () => {
    const failure = failures.shift();
    if (failure) throw failure;
    return 'ok';
  });
  const others = {
    save: vi.fn(async () => ({})),
    remove: vi.fn(async () => undefined),
    document: vi.fn(async () => ({})),
    putSecret: vi.fn(async () => undefined),
    removeSecret: vi.fn(async () => undefined),
  };
  return { execute, ...others } as unknown as MongoPorts &
    typeof others & { execute: typeof execute };
}

const databases = (redirectUri?: string) =>
  [
    'mongo.databases',
    { connection: { uri: 'mongodb://db', ...(redirectUri ? { oidc: { redirectUri } } : {}) } },
  ] as const;

describe('MONGODB-OIDC calls', () => {
  it('signs in when the server asks and runs the call once more', async () => {
    const api = engine(signInNeeded());
    const signIns = new OidcSignIns();
    const handler = vi.fn(async () => true);
    signIns.signInWith(handler);
    expect(await withOidcSignIn(api, signIns).execute<string>(...databases())).toBe('ok');
    expect(api.execute).toHaveBeenCalledTimes(2);
    expect(handler).toHaveBeenCalledWith({
      ...oidc,
      redirectUri: 'http://localhost:27097/redirect',
    });
    await withOidcSignIn(engine(signInNeeded()), signIns).execute(
      ...databases('http://localhost:9000/cb'),
    );
    expect(handler).toHaveBeenLastCalledWith(
      expect.objectContaining({ redirectUri: 'http://localhost:9000/cb' }),
    );
  });

  it('says what the server said when the sign-in does not happen or is not asked for', async () => {
    const cancelled = new OidcSignIns();
    cancelled.signInWith(async () => false);
    const api = engine(signInNeeded());
    await expect(withOidcSignIn(api, cancelled).execute(...databases())).rejects.toThrow(
      'Sign in with https://idp.test to use this connection',
    );
    expect(api.execute).toHaveBeenCalledTimes(1);

    const handler = vi.fn(async () => true);
    const signIns = new OidcSignIns();
    signIns.signInWith(handler);
    const refused = new ApiFailure('Authentication failed', 'validation', 400);
    await expect(withOidcSignIn(engine(refused), signIns).execute(...databases())).rejects.toBe(
      refused,
    );
    expect(handler).not.toHaveBeenCalled();
  });

  it('leaves the connection documents and the vault as they are', async () => {
    const api = engine();
    const wrapped = withOidcSignIn(api, new OidcSignIns());
    const document = { id: 'd' } as never;
    await wrapped.save(document);
    await wrapped.remove(document);
    await wrapped.document('d');
    await wrapped.putSecret('s', 'v');
    await wrapped.removeSecret('s');
    expect(api.save).toHaveBeenCalledWith(document);
    expect(api.remove).toHaveBeenCalledWith(document);
    expect(api.document).toHaveBeenCalledWith('d');
    expect(api.putSecret).toHaveBeenCalledWith('s', 'v');
    expect(api.removeSecret).toHaveBeenCalledWith('s');
  });

  it('sends the OIDC settings of a connection with it', () => {
    const scopes = { environment: [], collection: [], globals: [] };
    const oidcSettings = { trusted: true, redirectUri: 'http://localhost:9000/cb' };
    expect(connectionPayload({ uri: 'mongodb://db', oidc: oidcSettings }, scopes)).toEqual({
      uri: 'mongodb://db',
      oidc: oidcSettings,
    });
    expect(connectionPayload({ uri: 'mongodb://db' }, scopes)).toEqual({ uri: 'mongodb://db' });
  });
});
