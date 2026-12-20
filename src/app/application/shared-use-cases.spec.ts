import { ApiFailure } from './ports';
import { CloudSignIns } from './cloud-sign-ins';
import { GOOGLE_CLIENT_SECRET, SharedUseCases } from './shared-use-cases';

describe('SharedUseCases', () => {
  it('asks the backend for each part of sharing, without a team key it was not given', async () => {
    const calls: { operation: string; payload: Record<string, unknown> }[] = [];
    const link = { collection: 'c1', name: 'Shop', path: 'D:/x.nexo-collection' };
    const answers: Record<string, unknown> = {
      'shared.status': { links: [link] },
      'shared.poll': {},
      'shared.share': { collection: 'c1', key: 'nexo-team-key-1' },
      'shared.link': { collection: 'c2' },
      'shared.sync': { links: [link] },
      'shared.resolve': { links: [] },
      'shared.unlink': { links: [] },
      'shared.key': {},
    };
    const cases = new SharedUseCases({
      execute: async <T>(operation: string, payload: Record<string, unknown>) => {
        calls.push({ operation, payload });
        return answers[operation] as T;
      },
    } as never);
    expect(await cases.status('local')).toEqual([link]);
    expect(await cases.poll('local')).toEqual({ changed: [], links: [] });
    await cases.poll('local', true);
    expect(
      await cases.share('local', 'c1', { path: 'D:/x.nexo-collection' }, true, ['e1']),
    ).toEqual({
      collection: 'c1',
      key: 'nexo-team-key-1',
    });
    await cases.link('local', { path: 'D:/y.nexo-collection' }, ' nexo-team-key-2 ');
    await cases.link(
      'local',
      { url: 'https://dav.test/y.nexo-collection', credential: { scheme: 'bearer', secret: 't' } },
      '  ',
    );
    expect(await cases.sync('local', 'c1')).toEqual([link]);
    expect(await cases.resolve('local', 'c1', 'r1', 'mine')).toEqual([]);
    expect(await cases.unlink('local', 'c1')).toEqual([]);
    expect(await cases.key('local', 'c1')).toBe('');
    expect(calls.map((call) => [call.operation, call.payload])).toEqual([
      ['shared.status', { workspace: 'local' }],
      ['shared.poll', { workspace: 'local' }],
      ['shared.poll', { workspace: 'local', opening: true }],
      [
        'shared.share',
        {
          workspace: 'local',
          collection: 'c1',
          path: 'D:/x.nexo-collection',
          encrypt: true,
          environments: ['e1'],
        },
      ],
      ['shared.link', { workspace: 'local', path: 'D:/y.nexo-collection', key: 'nexo-team-key-2' }],
      [
        'shared.link',
        {
          workspace: 'local',
          url: 'https://dav.test/y.nexo-collection',
          credential: { scheme: 'bearer', secret: 't' },
        },
      ],
      ['shared.sync', { workspace: 'local', collection: 'c1' }],
      ['shared.resolve', { workspace: 'local', collection: 'c1', id: 'r1', keep: 'mine' }],
      ['shared.unlink', { workspace: 'local', collection: 'c1' }],
      ['shared.key', { workspace: 'local', collection: 'c1' }],
    ]);
  });

  it('keeps the own Google client on this device and its secret in the vault', async () => {
    const values = new Map<string, string>();
    const preferences = {
      read: (key: string) => values.get(key),
      write: (key: string, value: string) => void values.set(key, value),
    };
    const vault = {
      putSecret: vi.fn(async () => {}),
      removeSecret: vi.fn(async () => {
        throw new Error('not there');
      }),
    };
    const cases = new SharedUseCases({} as never, preferences, vault as never);
    expect(cases.googleClient()).toBeUndefined();
    await cases.saveGoogleClient(' mine.apps.googleusercontent.com ', 's3cret');
    expect(cases.googleClient()).toEqual({
      id: 'mine.apps.googleusercontent.com',
      secretName: GOOGLE_CLIENT_SECRET,
    });
    expect(vault.putSecret).toHaveBeenCalledWith(GOOGLE_CLIENT_SECRET, 's3cret');
    // A new id keeps the secret already in the vault.
    await cases.saveGoogleClient('other.apps.googleusercontent.com', '');
    expect(vault.putSecret).toHaveBeenCalledTimes(1);
    await cases.saveGoogleClient(' ', 'ignored');
    expect(cases.googleClient()).toBeUndefined();
    expect(vault.removeSecret).toHaveBeenCalledWith(GOOGLE_CLIENT_SECRET);
    // Without a vault nothing breaks.
    await new SharedUseCases({} as never).saveGoogleClient('x', 'y');
  });

  it('signs in to Google Drive when it asks, and tries once more with what was picked', async () => {
    const calls: [string, Record<string, unknown>][] = [];
    const signIn = new ApiFailure('Sign in to Google Drive', 'signin', 400);
    let refuse = 1;
    const api = {
      execute: async (operation: string, payload: Record<string, unknown>) => {
        calls.push([operation, payload]);
        if (operation === 'shared.signin') return { session: 's', authorizationUrl: 'https://x' };
        if (refuse-- > 0) throw signIn;
        return { collection: 'c1' };
      },
    };
    const values = new Map([['shared.google.client', 'mine']]);
    const preferences = { read: (key: string) => values.get(key), write: () => {} };
    const signIns = new CloudSignIns();
    signIns.signInWith(async (start) => {
      await start(false);
      return { picked: ['f1'] };
    });
    const cases = new SharedUseCases(api as never, preferences, undefined, signIns);
    const client = { id: 'mine', secretName: GOOGLE_CLIENT_SECRET };
    expect(
      await cases.link('local', { drive: 'https://drive.google.com/drive/folders/f' }),
    ).toEqual({ collection: 'c1' });
    expect(calls).toEqual([
      [
        'shared.link',
        { workspace: 'local', drive: 'https://drive.google.com/drive/folders/f', client },
      ],
      [
        'shared.signin',
        {
          workspace: 'local',
          drive: 'https://drive.google.com/drive/folders/f',
          client,
          openBrowser: false,
        },
      ],
      [
        'shared.link',
        {
          workspace: 'local',
          drive: 'https://drive.google.com/drive/folders/f',
          client,
          picked: ['f1'],
        },
      ],
    ]);
    calls.length = 0;
    expect(await cases.signIn('local', 'c1')).toBe(true);
    expect(calls).toEqual([
      ['shared.signin', { workspace: 'local', collection: 'c1', openBrowser: false }],
    ]);
    // To share in a folder, the picker lets the person pick the folder itself.
    calls.length = 0;
    refuse = 1;
    await cases.share(
      'local',
      'c1',
      { drive: 'https://drive.google.com/drive/folders/f' },
      false,
      [],
    );
    expect(calls.map(([operation, payload]) => [operation, payload['sharing']])).toEqual([
      ['shared.share', undefined],
      ['shared.signin', true],
      ['shared.share', undefined],
    ]);
  });

  it('asks Google Drive once more to pick the folder, with what was picked before', async () => {
    const calls: [string, Record<string, unknown>][] = [];
    const signIn = new ApiFailure('Sign in and pick the folder', 'signin', 400);
    let refuse = 3;
    const api = {
      execute: async (operation: string, payload: Record<string, unknown>) => {
        calls.push([operation, payload]);
        if (operation === 'shared.signin') return { session: 's', authorizationUrl: 'https://x' };
        if (refuse-- > 0) throw signIn;
        return { collection: 'c1' };
      },
    };
    const picks = [['p1'], ['folder']];
    const signIns = new CloudSignIns();
    signIns.signInWith(async (start) => {
      await start(false);
      return { picked: picks.shift() ?? [] };
    });
    const cases = new SharedUseCases(api as never, undefined, undefined, signIns);
    // A third refusal is not asked again.
    const drive = 'https://drive.google.com/drive/folders/f';
    await expect(cases.link('local', { drive })).rejects.toBe(signIn);
    expect(
      calls.map(([operation, payload]) => [operation, payload['picked'], payload['sharing']]),
    ).toEqual([
      ['shared.link', undefined, undefined],
      ['shared.signin', undefined, undefined],
      ['shared.link', ['p1'], undefined],
      ['shared.signin', undefined, true],
      ['shared.link', ['p1', 'folder'], undefined],
    ]);
    // OneDrive has no picker: it is asked once.
    calls.length = 0;
    refuse = 2;
    await expect(cases.link('local', { onedrive: 'https://1drv.ms/f/s!x' })).rejects.toBe(signIn);
    expect(calls.map(([operation]) => operation)).toEqual([
      'shared.link',
      'shared.signin',
      'shared.link',
    ]);
  });

  it('gives up when nobody signs in, and asks no sign-in for other places or failures', async () => {
    const signIn = new ApiFailure('Sign in to Google Drive', 'signin', 400);
    const other = new ApiFailure('Gone', 'not_found', 404);
    const failing = (error: unknown) =>
      new SharedUseCases({
        execute: async (operation: string) => {
          if (operation === 'shared.signin') return {};
          throw error;
        },
      } as never);
    const drive = { drive: 'https://drive.google.com/file/d/1ELSk6NQsZOe9nYCytcpLYhnL5MxAr2qD' };
    await expect(failing(signIn).link('local', drive)).rejects.toBe(signIn);
    await expect(failing(signIn).link('local', { path: 'D:/x.nexo-collection' })).rejects.toBe(
      signIn,
    );
    await expect(failing(other).share('local', 'c1', drive, true, [])).rejects.toBe(other);
    expect(await failing(other).signIn('local', 'c1')).toBe(false);
  });

  it('keeps the own Microsoft client, with its directory, and signs in to OneDrive with it', async () => {
    const values = new Map<string, string>();
    const preferences = {
      read: (key: string) => values.get(key),
      write: (key: string, value: string) => void values.set(key, value),
    };
    const calls: [string, Record<string, unknown>][] = [];
    let refuse = 1;
    const api = {
      execute: async (operation: string, payload: Record<string, unknown>) => {
        calls.push([operation, payload]);
        if (operation === 'shared.signin') return { session: 's', authorizationUrl: 'https://x' };
        if (refuse-- > 0) throw new ApiFailure('Sign in to OneDrive', 'signin', 400);
        return { collection: 'c1' };
      },
    };
    const signIns = new CloudSignIns();
    signIns.signInWith(async (start) => {
      await start(true);
      return { picked: [] };
    });
    const cases = new SharedUseCases(api as never, preferences, undefined, signIns);
    expect(cases.microsoftClient()).toBeUndefined();
    cases.saveMicrosoftClient(' app-id ', ' contoso.com ');
    expect(cases.microsoftClient()).toEqual({ id: 'app-id', tenant: 'contoso.com' });
    cases.saveMicrosoftClient('app-id', '');
    expect(cases.microsoftClient()).toEqual({ id: 'app-id' });
    cases.saveMicrosoftClient('app-id', 'contoso.com');

    const onedrive = 'https://1drv.ms/f/s!Am';
    const client = { id: 'app-id', tenant: 'contoso.com' };
    expect(await cases.link('local', { onedrive })).toEqual({ collection: 'c1' });
    expect(calls).toEqual([
      ['shared.link', { workspace: 'local', onedrive, client }],
      ['shared.signin', { workspace: 'local', onedrive, client, openBrowser: true }],
      // Microsoft has no file picker: the same call again, signed in.
      ['shared.link', { workspace: 'local', onedrive, client }],
    ]);

    // No id forgets the client and its directory.
    cases.saveMicrosoftClient(' ', 'contoso.com');
    expect(cases.microsoftClient()).toBeUndefined();
    expect(values.get('shared.microsoft.tenant')).toBe('');
  });
});
