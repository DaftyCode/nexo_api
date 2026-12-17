import { ApiPort, FilePort } from '../ports';
import { WorkspaceDocument } from '../../domain/models';
import { ImportCases } from './imports';
import { VariableCases } from './variables';

const document = (kind: string, name: string, value: unknown): WorkspaceDocument => ({
  id: `${kind}-${name}`,
  workspace_id: 'w',
  kind,
  name,
  revision: 1,
  updated_at: 0,
  value,
});

function fixture(listed: WorkspaceDocument[] = [], answer: unknown = {}) {
  const saved: WorkspaceDocument[] = [];
  const executed: { operation: string; payload: Record<string, unknown> }[] = [];
  const downloads: { name: string; content: string | Blob }[] = [];
  const api = {
    async save(document: WorkspaceDocument) {
      saved.push(document);
      return { ...document, revision: document.revision + 1 };
    },
    async execute(operation: string, payload: Record<string, unknown>) {
      executed.push({ operation, payload });
      return answer;
    },
    documents: async () => listed,
    document: async (id: string) => {
      const found = listed.find((d) => d.id === id)!;
      return {
        ...found,
        value:
          found.kind === 'globals'
            ? { name: 'Globals', values: [{ key: 'kept', value: 'yes' }] }
            : { info: { name: id }, item: [] },
      };
    },
  } as unknown as ApiPort;
  let id = 0;
  const files: FilePort = {
    id: () => `id-${++id}`,
    read: async () => '',
    readBase64: async () => 'UEsFBg==',
    download: (name, content) => void downloads.push({ name, content }),
  };
  const preferences = { read: () => undefined, write: () => undefined };
  const cases = new ImportCases(api, files, new VariableCases(api, files, preferences));
  return { cases, saved, executed, downloads };
}

describe('ImportCases', () => {
  it('creates what came and joins imported globals to those of the workspace', async () => {
    const globals = document('globals', 'Globals', {
      name: 'Globals',
      values: [
        { key: 'a', value: '1' },
        { key: 'b', value: '2' },
      ],
    });
    const { cases, saved } = fixture([globals], {
      kind: 'collection',
      name: 'Shop',
      value: { info: { name: 'Shop' }, item: [] },
      more: [
        {
          kind: 'globals',
          name: 'Globals',
          value: {
            values: [
              { key: 'b', value: '3' },
              { key: 'c', value: '4', type: 'secret' },
            ],
          },
        },
      ],
      report: { source: 'archive', requests: 0, folders: 0, environments: 0, notes: [] },
    });
    const { document: first, report } = await cases.import('w', { content: '' });
    expect(first.name).toBe('Shop');
    expect(report?.source).toBe('ZIP');
    expect(saved.map((d) => d.kind)).toEqual(['collection', 'globals']);
    expect(saved[1].id).toBe(globals.id);
    expect((saved[1].value as { values: unknown }).values).toEqual([
      { key: 'a', value: '1', enabled: true },
      { key: 'b', value: '3', enabled: true },
      { key: 'c', value: '4', enabled: true, type: 'secret' },
    ]);
  });

  it('reads globals listed without their values before joining them', async () => {
    const { cases, saved } = fixture([document('globals', 'Globals', undefined)], {
      kind: 'globals',
      name: 'Globals',
      value: { values: [{ key: 'g', value: '1' }] },
    });
    await cases.import('w', { content: '{}' });
    expect((saved[0].value as { values: unknown }).values).toEqual([
      { key: 'kept', value: 'yes', enabled: true },
      { key: 'g', value: '1', enabled: true },
    ]);
  });

  it('creates the globals of a workspace that had none', async () => {
    const { cases, saved } = fixture([], {
      kind: 'globals',
      name: 'Globals',
      value: { values: [{ key: 'g', value: '1' }] },
    });
    await cases.import('w', { content: '{}' });
    expect(saved).toMatchObject([{ kind: 'globals', name: 'Globals', workspace_id: 'w' }]);
  });

  it('sends the bytes of a ZIP to the engine, unless it is larger than it reads', async () => {
    const { cases, executed } = fixture([], { kind: 'collection', name: 'A', value: {} });
    await cases.archive('w', new File(['zip'], 'export.zip'));
    expect(executed).toEqual([
      { operation: 'import', payload: { content: '', archive: 'UEsFBg==' } },
    ]);
    const large = new File([''], 'large.zip');
    Object.defineProperty(large, 'size', { value: 32 * 1024 * 1024 + 1 });
    await expect(cases.archive('w', large)).rejects.toThrow('A ZIP file can have at most 32 MB');
  });

  it('downloads the collections, environments and globals of a workspace as a ZIP', async () => {
    const { cases, downloads } = fixture([
      document('collection', 'Shop', undefined),
      document('environment', 'Local', { name: 'Local', values: [] }),
      document('mock', 'Pets', {}),
    ]);
    expect(await cases.exportWorkspace('w', 'Team: API')).toBe('Team_ API.zip');
    expect(downloads).toHaveLength(1);
    const archive = downloads[0].content as Blob;
    expect(archive.type).toBe('application/zip');
    const text = new TextDecoder().decode(await archive.arrayBuffer());
    expect(text).toContain('collections/Shop.postman_collection.json');
    expect(text).toContain('"name": "collection-Shop"');
    expect(text).toContain('environments/Local.postman_environment.json');
    expect(text).not.toContain('Pets');
  });

  it('says so when a workspace has nothing to export', async () => {
    const { cases, downloads } = fixture([document('mock', 'Pets', {})]);
    await expect(cases.exportWorkspace('w', 'Empty')).rejects.toThrow(
      'This workspace has no collections or environments',
    );
    expect(downloads).toEqual([]);
  });
});
