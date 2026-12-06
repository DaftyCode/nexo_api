import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { ApiFailure } from '../application/ports';
import { desktopFailure, invoke } from './desktop-command';

// The desktop app is mocked at its IPC, as Tauri recommends: the spec files share their
// modules (the unit-test builder runs Vitest with isolate: false), so a mock of the Tauri
// module could come after another file had already loaded this helper with the real one.
describe('commands of the desktop app', () => {
  afterEach(() => {
    clearMocks();
    delete (window as unknown as Record<string, unknown>)['__TAURI_INTERNALS__'];
  });

  it('answers what the command answers', async () => {
    const calls: unknown[] = [];
    mockIPC((command, args) => {
      calls.push([command, args]);
      return '/data/shop.db';
    });
    expect(await invoke<string>('db_file_choose', { create: false })).toBe('/data/shop.db');
    expect(calls).toEqual([['db_file_choose', { create: false }]]);
  });

  it("fails with the app's message, to say it in the person's language", async () => {
    const said = { text: 'The file is not open', template: 'The file is not open' };
    mockIPC(() => Promise.reject(said));
    const failure = await invoke('transfer_close').catch((error: unknown) => error);
    expect(failure).toBeInstanceOf(ApiFailure);
    expect([(failure as ApiFailure).message, (failure as ApiFailure).said]).toEqual([
      'The file is not open',
      said,
    ]);
  });

  it('keeps the words of the system as they came', () => {
    const system = desktopFailure({ text: 'Access is denied. (os error 5)' }, 'unavailable');
    expect([system.message, system.code, system.said]).toEqual([
      'Access is denied. (os error 5)',
      'unavailable',
      undefined,
    ]);
    expect(desktopFailure('plain words').message).toBe('plain words');
    expect(desktopFailure(42).message).toBe('42');
  });
});
