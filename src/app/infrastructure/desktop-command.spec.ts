import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { ApiFailure } from '../application/ports';
import { desktopFailure, invoke } from './desktop-command';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

describe('commands of the desktop app', () => {
  it('answers what the command answers', async () => {
    vi.mocked(tauriInvoke).mockResolvedValueOnce('/data/shop.db');
    expect(await invoke<string>('db_file_choose', { create: false })).toBe('/data/shop.db');
    expect(tauriInvoke).toHaveBeenCalledWith('db_file_choose', { create: false }, undefined);
  });

  it("fails with the app's message, to say it in the person's language", async () => {
    const said = { text: 'The file is not open', template: 'The file is not open' };
    vi.mocked(tauriInvoke).mockRejectedValueOnce(said);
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
