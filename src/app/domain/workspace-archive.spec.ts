import { WorkspaceDocument } from './models';
import { fileName, workspaceArchive } from './workspace-archive';

const document = (kind: string, name: string, value: unknown): WorkspaceDocument => ({
  id: `${kind}-${name}`,
  workspace_id: 'w',
  kind,
  name,
  revision: 1,
  updated_at: 0,
  value,
});

describe('the export of a workspace', () => {
  it('names each file as Postman does, in its folder, and numbers names that repeat', () => {
    const files = workspaceArchive([
      document('collection', 'Shop', { info: { name: 'Shop' }, item: [] }),
      document('collection', 'shop', { info: { name: 'shop' }, item: [] }),
      document('environment', 'Local', { name: 'Local', values: [{ key: 'a', value: '1' }] }),
      document('globals', 'Globals', { name: 'Globals', values: [] }),
      document('mock', 'Pets', {}),
      document('environment', 'Empty', null),
    ]);
    expect(files.map((file) => file.path)).toEqual([
      'collections/Shop.postman_collection.json',
      'collections/shop (2).postman_collection.json',
      'environments/Local.postman_environment.json',
      'globals.postman_globals.json',
      'environments/Empty.postman_environment.json',
    ]);
    expect(JSON.parse(files[0].content)).toEqual({ info: { name: 'Shop' }, item: [] });
    expect(JSON.parse(files[2].content)).toEqual({
      name: 'Local',
      values: [{ key: 'a', value: '1' }],
      _postman_variable_scope: 'environment',
    });
    expect(JSON.parse(files[3].content)._postman_variable_scope).toBe('globals');
    expect(JSON.parse(files[4].content)).toEqual({ _postman_variable_scope: 'environment' });
  });

  it('writes names as every system takes them', () => {
    expect(fileName('API: v2/users?')).toBe('API_ v2_users_');
    expect(fileName('Pedidos de ñandú')).toBe('Pedidos de ñandú');
    expect(fileName(' Notes. ')).toBe('Notes');
    expect(fileName('CON')).toBe('_CON');
    expect(fileName('lpt1')).toBe('_lpt1');
    expect(fileName('Console')).toBe('Console');
    expect(fileName('a\u0007b')).toBe('a_b');
    expect(fileName(' ... ')).toBe('Untitled');
  });
});
