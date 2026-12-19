import {
  ExportItem,
  exportSections,
  groupState,
  passwordProblem,
  readExportItems,
  sealsSecrets,
  withGroup,
  withItem,
} from './export-choice';

const item = (id: string, document: string, group: 'variable' | 'secret'): ExportItem => ({
  id,
  document,
  group,
  origin: 'variable',
  label: id,
  place: [],
});

describe('export choice', () => {
  const items = [item('a', 'c1', 'variable'), item('b', 'c1', 'secret'), item('c', 'e1', 'secret')];

  it('reads the items of the plan and leaves out what is not one', () => {
    expect(
      readExportItems([
        {
          id: 'c1#/variable/0/value',
          document: 'c1',
          group: 'secret',
          origin: 'header',
          label: 'X-API-Key',
          place: ['Users', 7, 'Get'],
        },
        { id: 'x', document: 'c1', group: 'other', origin: 'variable' },
        { id: 'y', document: 'c1', group: 'secret', origin: 'script' },
        { document: 'c1', group: 'secret', origin: 'vault' },
        { id: 'z', document: 'c1', group: 'variable', origin: 'vault', label: 3, place: 'no' },
        null,
        'item',
      ]),
    ).toEqual([
      {
        id: 'c1#/variable/0/value',
        document: 'c1',
        group: 'secret',
        origin: 'header',
        label: 'X-API-Key',
        place: ['Users', 'Get'],
      },
      { id: 'z', document: 'c1', group: 'variable', origin: 'vault', label: '', place: [] },
    ]);
    expect(readExportItems({ items: [] })).toEqual([]);
  });

  it('groups the items by document in the order they came', () => {
    expect(exportSections(items).map((s) => [s.document, s.items.map((i) => i.id)])).toEqual([
      ['c1', ['a', 'b']],
      ['e1', ['c']],
    ]);
  });

  it('ticks a group whole or item by item, and says how much of it is ticked', () => {
    let chosen: ReadonlySet<string> = new Set();
    expect(groupState(items, chosen, 'secret')).toBe('none');
    chosen = withItem(chosen, 'b', true);
    expect(groupState(items, chosen, 'secret')).toBe('some');
    expect(sealsSecrets(items, chosen)).toBe(true);
    chosen = withGroup(items, chosen, 'secret', true);
    expect(groupState(items, chosen, 'secret')).toBe('all');
    expect(groupState(items, chosen, 'variable')).toBe('none');
    chosen = withGroup(items, withItem(chosen, 'a', true), 'secret', false);
    expect([...chosen]).toEqual(['a']);
    expect(sealsSecrets(items, chosen)).toBe(false);
    expect([...withItem(chosen, 'a', false)]).toEqual([]);
    expect(groupState([], chosen, 'variable')).toBe('none');
  });

  it('asks for a password, written twice, that the backend takes', () => {
    expect(passwordProblem('', '')).toBe('Write a password to seal the secrets');
    expect(passwordProblem('x'.repeat(1025), 'x'.repeat(1025))).toBe(
      'The password can have at most 1024 characters',
    );
    expect(passwordProblem('secret', 'secrets')).toBe('The passwords do not match');
    expect(passwordProblem('secret', 'secret')).toBe('');
  });
});
