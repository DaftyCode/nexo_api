import { ApiPort, FilePort } from '../ports';
import { WorkspaceDocument } from '../../domain/models';
import { ExportCases } from './exports';

const document = (kind: string, name: string, value: unknown): WorkspaceDocument => ({
  id: `${kind}-${name}`,
  workspace_id: 'w',
  kind,
  name,
  revision: 1,
  updated_at: 0,
  value,
});

function fixture(listed: WorkspaceDocument[], built: WorkspaceDocument[] = []) {
  const executed: { operation: string; payload: Record<string, unknown> }[] = [];
  const downloads: { name: string; content: string | Blob }[] = [];
  const api = {
    async execute(operation: string, payload: Record<string, unknown>) {
      executed.push({ operation, payload });
      if (operation === 'export.plan')
        return {
          items: [
            { id: 'c#/variable/0/value', document: 'c', group: 'secret', origin: 'variable' },
            { id: 'odd' },
          ],
        };
      return { documents: built };
    },
    documents: async () => listed,
  } as unknown as ApiPort;
  const files: FilePort = {
    id: () => 'id',
    read: async () => '',
    readBase64: async () => '',
    download: (name, content) => void downloads.push({ name, content }),
  };
  return { cases: new ExportCases(api, files), executed, downloads };
}

describe('ExportCases', () => {
  it('lists what may go with an export, without any value', async () => {
    const { cases, executed } = fixture([]);
    const items = await cases.plan({ workspace: 'w', documents: ['c'] });
    expect(items.map((item) => item.id)).toEqual(['c#/variable/0/value']);
    expect(executed).toEqual([
      { operation: 'export.plan', payload: { workspace: 'w', documents: ['c'] } },
    ]);
  });

  it('downloads one document as JSON with what was ticked and the password', async () => {
    const shop = document('collection', 'Shop: v2', { info: { name: 'Shop' }, nexoSecrets: {} });
    const { cases, executed, downloads } = fixture([], [shop]);
    const request = { workspace: 'w', documents: [shop.id] };
    expect(await cases.download(request, ['c#/variable/0/value'], 'pw')).toBe(
      'Shop_ v2.collection.json',
    );
    expect(executed[0]).toEqual({
      operation: 'export.build',
      payload: {
        workspace: 'w',
        documents: [shop.id],
        include: ['c#/variable/0/value'],
        password: 'pw',
      },
    });
    expect(JSON.parse(downloads[0].content as string)).toEqual(shop.value);
    const local = document('environment', 'Local', { name: 'Local', values: [] });
    const other = fixture([], [local]);
    expect(await other.cases.download({ workspace: 'w', documents: [local.id] }, [])).toBe(
      'Local.environment.json',
    );
    expect(other.executed[0].payload).not.toHaveProperty('password');
  });

  it('downloads the collections, environments and globals of a workspace as a ZIP', async () => {
    const listed = [
      document('collection', 'Shop', undefined),
      document('environment', 'Local', { name: 'Local', values: [] }),
      document('mock', 'Pets', {}),
    ];
    const built = [
      document('collection', 'Shop', { info: { name: 'Shop' } }),
      document('environment', 'Local', { name: 'Local', values: [] }),
    ];
    const { cases, downloads } = fixture(listed, built);
    const request = await cases.workspace('w', 'Team: API');
    expect(request).toEqual({
      workspace: 'w',
      documents: ['collection-Shop', 'environment-Local'],
      archive: 'Team: API',
    });
    expect(await cases.download(request, [])).toBe('Team_ API.zip');
    const archive = downloads[0].content as Blob;
    expect(archive.type).toBe('application/zip');
    const text = new TextDecoder().decode(await archive.arrayBuffer());
    expect(text).toContain('collections/Shop.postman_collection.json');
    expect(text).toContain('environments/Local.postman_environment.json');
    expect(text).not.toContain('Pets');
  });

  it('says so when a workspace has nothing to export', async () => {
    const { cases } = fixture([document('mock', 'Pets', {})]);
    await expect(cases.workspace('w', 'Empty')).rejects.toThrow(
      'This workspace has no collections or environments',
    );
  });
});
