import { OAuth2Token, autoFetches, browserAuthorizations, readAuth, tokenStep } from '../auth';

describe('automatic OAuth 2.0 tokens', () => {
  it('says what a browser grant needs before sending: nothing, a renewal or a sign-in', () => {
    const now = 1_000_000;
    const auth = (values: Record<string, unknown>) =>
      readAuth({
        type: 'oauth2',
        oauth2: Object.entries({
          grant_type: 'authorization_code',
          authUrl: 'https://login.example.com/authorize',
          tokenName: 'SSO',
          ...values,
        }).map(([key, value]) => ({ key, value })),
      });
    const token = (extra: Partial<OAuth2Token>): OAuth2Token => ({
      id: 't1',
      name: 'SSO',
      hasRefreshToken: false,
      hasIdToken: false,
      reference: '{{vault:nexo-oauth2:t1}}',
      idReference: '{{vault:nexo-oauth2-id:t1}}',
      ...extra,
    });
    const signIn = { kind: 'signIn' };
    const none = { kind: 'none' };
    // On by default.
    const fetching = auth({});
    expect(autoFetches(fetching)).toBe(true);
    expect(tokenStep(fetching, [], now)).toEqual(signIn);
    expect(tokenStep(fetching, [token({ expiresAt: now + 120_000 })], now)).toEqual(none);
    expect(tokenStep(fetching, [token({})], now)).toEqual(none);
    // About to expire: renewed when it can be, else a new sign-in.
    expect(tokenStep(fetching, [token({ expiresAt: now + 30_000 })], now)).toEqual(signIn);
    expect(
      tokenStep(fetching, [token({ expiresAt: now - 1, hasRefreshToken: true })], now),
    ).toEqual({ kind: 'refresh', tokenId: 't1' });
    expect(
      tokenStep(
        auth({ autoRefreshToken: false }),
        [token({ expiresAt: now - 1, hasRefreshToken: true })],
        now,
      ),
    ).toEqual(signIn);
    // Another name does not count; the selected token does.
    expect(tokenStep(fetching, [token({ name: 'OTHER' })], now)).toEqual(signIn);
    expect(tokenStep(auth({ oauth2TokenId: 't1' }), [token({ name: 'OTHER' })], now)).toEqual(none);
    // Turned off, a custom token, nothing to sign in with, or a grant without a browser.
    expect(tokenStep(auth({ autoFetchToken: false }), [], now)).toEqual(none);
    expect(tokenStep(auth({ autoFetchToken: 'false' }), [], now)).toEqual(none);
    expect(tokenStep(auth({ accessToken: 'typed' }), [], now)).toEqual(none);
    expect(tokenStep(auth({ authUrl: ' ' }), [], now)).toEqual(none);
    expect(tokenStep(auth({ grant_type: 'client_credentials' }), [], now)).toEqual(none);
    expect(tokenStep(readAuth({ type: 'bearer' }), [], now)).toEqual(none);
    expect(tokenStep(undefined, [], now)).toEqual(none);
  });

  it('lists the browser sign-ins a run needs, one per token', () => {
    const oauth2 = (name: string, grant = 'authorization_code', extra = {}) => ({
      type: 'oauth2',
      oauth2: Object.entries({
        grant_type: grant,
        authUrl: 'https://login.example.com',
        tokenName: name,
        ...extra,
      }).map(([key, value]) => ({ key, value })),
    });
    const collection = {
      info: { name: 'API', schema: '' },
      auth: oauth2('SSO'),
      item: [
        {
          name: 'Admin',
          auth: oauth2('ADMIN'),
          item: [
            { name: 'Same', request: { auth: oauth2('ADMIN') } },
            { name: 'Machine', request: { auth: oauth2('M2M', 'client_credentials') } },
          ],
        },
        { name: 'Off', request: { auth: oauth2('OFF', 'implicit', { autoFetchToken: false }) } },
        { name: 'Plain', request: 'https://example.com' },
        { name: 'Own', request: { auth: oauth2('OWN', 'implicit') } },
      ],
    };
    const found = browserAuthorizations(collection);
    expect(found.map(({ auth, path }) => [auth.values['tokenName'], path])).toEqual([
      ['SSO', [0]],
      ['ADMIN', [0, 0]],
      ['OWN', [3]],
    ]);
  });
});
