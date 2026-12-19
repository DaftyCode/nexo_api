import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { describe, expect, it, vi } from 'vitest';
import { testProviders } from '../../testing/providers';
import { OAuth2Token, readAuth } from '../../domain/auth';
import { Collection } from '../../domain/models';
import type { WorkspaceState } from '../workspace-state';
import { CollectionsStore } from './collections-store';
import { OAuth2Store } from './oauth2-store';

const browser = (name: string, extra: Record<string, unknown> = {}) => ({
  type: 'oauth2',
  oauth2: Object.entries({
    grant_type: 'authorization_code',
    authUrl: 'https://login.example.com/authorize',
    accessTokenUrl: 'https://login.example.com/token',
    tokenName: name,
    ...extra,
  }).map(([key, value]) => ({ key, value })),
});
const stored = (extra: Partial<OAuth2Token> = {}): OAuth2Token => ({
  id: 't1',
  name: 'SSO',
  hasRefreshToken: false,
  hasIdToken: false,
  reference: '{{vault:nexo-oauth2:t1}}',
  idReference: '{{vault:nexo-oauth2-id:t1}}',
  ...extra,
});

/** The store with a workspace whose active request sends `auth`, and stored `tokens`. */
function setup(options: {
  auth?: unknown;
  inherited?: unknown;
  tokens?: OAuth2Token[];
  renew?: () => Promise<OAuth2Token>;
}) {
  TestBed.configureTestingModule({ providers: testProviders() });
  const renewals: (string | undefined)[] = [];
  const state = {
    workspaceId: signal('w1'),
    environmentRows: signal([]),
    globalRows: signal([]),
    active: () =>
      options.auth === undefined ? undefined : { request: { auth: readAuth(options.auth) } },
    activeInheritance: () =>
      options.inherited ? { source: { auth: readAuth(options.inherited) } } : undefined,
    activeAncestors: () => [{ name: 'API' }],
    cases: {
      oauth2: {
        oauth2Tokens: async () => options.tokens ?? [],
        oauth2Token: async (_auth: unknown, _context: unknown, tokenId?: string) => {
          renewals.push(tokenId);
          return (options.renew ?? (async () => stored()))();
        },
      },
    },
  } as unknown as WorkspaceState;
  const store = TestBed.runInInjectionContext(
    () => new OAuth2Store(state, {} as unknown as CollectionsStore),
  );
  const signIns = vi.spyOn(store, 'token').mockResolvedValue(undefined);
  return { store, signIns, renewals };
}

describe('OAuth2Store, Auto-fetch token', () => {
  it('signs in before sending when a browser grant has no token, on by default', async () => {
    const { store, signIns, renewals } = setup({ auth: browser('SSO') });
    await store.signInBeforeSending();
    expect(signIns).toHaveBeenCalledOnce();
    expect(signIns.mock.calls[0][1]).toEqual([{ name: 'API' }]);
    expect(signIns.mock.calls[0][2]).toBe(false);
    expect(renewals).toEqual([]);
  });

  it('uses a token that lasts, and the authorization inherited from above', async () => {
    const lasting = setup({ auth: browser('SSO'), tokens: [stored()] });
    await lasting.store.signInBeforeSending();
    expect(lasting.signIns).not.toHaveBeenCalled();

    TestBed.resetTestingModule();
    const inherited = setup({ auth: { type: 'inherit' }, inherited: browser('SSO') });
    await inherited.store.signInBeforeSending();
    expect(inherited.signIns).toHaveBeenCalledOnce();
  });

  it('renews an expired token without a word, and signs in when it cannot be', async () => {
    const expired = stored({ expiresAt: Date.now() - 1, hasRefreshToken: true });
    const renewed = setup({ auth: browser('SSO'), tokens: [expired] });
    await renewed.store.signInBeforeSending();
    expect(renewed.renewals).toEqual(['t1']);
    expect(renewed.signIns).not.toHaveBeenCalled();

    TestBed.resetTestingModule();
    const revoked = setup({
      auth: browser('SSO'),
      tokens: [expired],
      renew: () => Promise.reject(new Error('invalid_grant')),
    });
    await revoked.store.signInBeforeSending();
    expect(revoked.renewals).toEqual(['t1']);
    expect(revoked.signIns).toHaveBeenCalledOnce();
  });

  it('leaves the engine the other grants, and does nothing without a request', async () => {
    const machine = setup({ auth: browser('M2M', { grant_type: 'client_credentials' }) });
    await machine.store.signInBeforeSending();
    expect(machine.signIns).not.toHaveBeenCalled();

    TestBed.resetTestingModule();
    const off = setup({ auth: browser('SSO', { autoFetchToken: false }) });
    await off.store.signInBeforeSending();
    expect(off.signIns).not.toHaveBeenCalled();

    TestBed.resetTestingModule();
    const none = setup({});
    await none.store.signInBeforeSending();
    expect(none.signIns).not.toHaveBeenCalled();
  });

  it('signs in before a run once for each token, with the variables of where it is set', async () => {
    const { store, signIns } = setup({});
    const collection: Collection = {
      info: { name: 'API', schema: '' },
      variable: [{ key: 'tenant', value: 'acme' }],
      auth: browser('SSO'),
      item: [
        {
          name: 'Admin',
          auth: browser('ADMIN'),
          item: [{ name: 'Same', request: { auth: browser('ADMIN') } }],
        },
      ],
    };
    await store.signInBeforeRunning(collection);
    expect(signIns).toHaveBeenCalledTimes(2);
    expect(signIns.mock.calls.map((call) => call[1].map((ancestor) => ancestor.name))).toEqual([
      ['API'],
      ['API', 'Admin'],
    ]);
  });
});
