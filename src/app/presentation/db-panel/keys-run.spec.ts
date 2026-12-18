import { describe, expect, it } from 'vitest';
import { KeysRun } from './keys-run';
import type { DbSection } from './section';

interface Scan {
  pattern?: string;
  cursor?: string;
  done: (page: { keys: { key: string }[]; cursor?: string }) => void;
}

/** A keys run whose pages of SCAN come when the test says. */
function keysRun() {
  const scans: Scan[] = [];
  const keyValue = {
    scan: (_workspace: string, _session: string, options: Omit<Scan, 'done'>) =>
      new Promise((done) => scans.push({ ...options, done })),
  };
  const section = {
    state: { workspaceId: () => 'w1', describe: (error: unknown) => String(error) },
    cases: async () => ({ keyValue }),
  } as unknown as DbSection;
  return { run: new KeysRun(section, 'k1'), scans };
}
const settle = () => new Promise((done) => setTimeout(done));

describe('the keys read by a Redis tab', () => {
  it('runs a search made while a page was being read once that page has come', async () => {
    const { run, scans } = keysRun();
    const first = run.load();
    await settle();
    run.pattern.set('user:*');
    void run.load();
    void run.load(true);
    expect(scans).toHaveLength(1);
    scans[0].done({ keys: [{ key: 'bulk:1' }], cursor: '7' });
    await settle();
    expect(scans).toHaveLength(2);
    expect(scans[1]).toMatchObject({ pattern: 'user:*', cursor: undefined });
    scans[1].done({ keys: [{ key: 'user:1' }] });
    // The first read ends with the search it waited for.
    await first;
    expect(run.keys()).toEqual([{ key: 'user:1' }]);
    expect(run.cursor()).toBeUndefined();
    expect(run.loading()).toBe(false);
  });

  it('reads the next page only when none is being read', async () => {
    const { run, scans } = keysRun();
    const first = run.load();
    await settle();
    void run.load(true);
    scans[0].done({ keys: [{ key: 'a' }], cursor: '7' });
    await first;
    expect(scans).toHaveLength(1);
    const more = run.load(true);
    await settle();
    expect(scans[1]).toMatchObject({ cursor: '7' });
    scans[1].done({ keys: [{ key: 'b' }] });
    await more;
    expect(run.keys()).toEqual([{ key: 'a' }, { key: 'b' }]);
  });
});
