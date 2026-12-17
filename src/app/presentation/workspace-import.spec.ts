// Importing the exports of other API clients: their report, and Bruno collection folders.
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { TEST_API, TestApi, testProviders } from '../testing/providers';
import { clickButton, fill } from '../testing/controls';
import { Workspace } from './workspace';
import { WorkspaceState } from './workspace-state';

describe('Workspace imports from other tools', () => {
  let fixture: ComponentFixture<Workspace>;
  let state: WorkspaceState;
  let api: TestApi;
  const root = () => fixture.nativeElement as HTMLElement;
  const dialog = () => root().querySelector<HTMLElement>('[role="dialog"]');
  const settle = async () => {
    for (let i = 0; i < 4; i++) await fixture.whenStable();
  };
  /** Files of a chosen folder, with their paths inside it. */
  const folder = (entries: [string, string][]) =>
    entries.map(([path, content]) => {
      const file = new File([content], path.split('/').at(-1)!);
      Object.defineProperty(file, 'webkitRelativePath', { value: path });
      return file;
    });
  const choose = async (files: File[]) => {
    const input = dialog()!.querySelector<HTMLInputElement>('input[webkitdirectory]')!;
    Object.defineProperty(input, 'files', { value: files, configurable: true });
    input.dispatchEvent(new Event('change'));
    await settle();
  };

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      providers: testProviders(),
      imports: [Workspace],
    }).compileComponents();
    fixture = TestBed.createComponent(Workspace);
    api = TestBed.inject(TEST_API);
    state = TestBed.inject(WorkspaceState);
    await state.initialize();
    await settle();
  });

  it('creates the environments that came with a collection and shows the report', async () => {
    api.responses['import'] = {
      kind: 'collection',
      name: 'Shop API',
      value: { info: { name: 'Shop API' }, item: [] },
      more: [
        { kind: 'environment', name: 'Development', value: { name: 'Development', values: [] } },
      ],
      report: {
        source: 'insomnia',
        requests: 4,
        folders: 1,
        environments: 1,
        notes: [{ code: 'script', item: 'List users' }],
      },
    };
    await clickButton(fixture, 'Import');
    await fill(fixture, 'Import content', '{"_type": "export"}', dialog()!);
    await clickButton(fixture, /^\s*Import\s*$/, dialog()!.querySelector('.modal-actions')!);
    await settle();
    expect(state.collections().map((c) => c.name)).toContain('Shop API');
    expect(state.environments().map((e) => e.name)).toContain('Development');
    expect(dialog()?.getAttribute('aria-label')).toBe('Import report');
    expect(dialog()!.textContent).toContain(
      'Imported from Insomnia. Requests: 4, folders: 1, environments: 1.',
    );
    expect(dialog()!.textContent).toContain('List users');
    expect(dialog()!.querySelector('.modal-actions .primary')).toBeNull();
    await clickButton(fixture, 'Close', dialog()!);
    expect(dialog()).toBeNull();
  });

  it('sends the files of a Bruno collection folder and leaves the rest out', async () => {
    api.responses['import'] = {
      kind: 'collection',
      name: 'Pet Store',
      value: { info: { name: 'Pet Store' }, item: [] },
      report: { source: 'bruno', requests: 1, folders: 0, environments: 0, notes: [] },
    };
    await clickButton(fixture, 'Import');
    await choose(
      folder([
        ['pets/bruno.json', '{"name": "Pet Store"}'],
        ['pets/Get.bru', 'get {\n  url: http://a.test\n}\n'],
        ['pets/node_modules/x/b.bru', 'never'],
        ['pets/readme.md', 'never'],
      ]),
    );
    const call = api.calls.find((c) => c.operation === 'import');
    expect(call?.payload).toEqual({
      content: '',
      files: [
        { path: 'pets/bruno.json', content: '{"name": "Pet Store"}' },
        { path: 'pets/Get.bru', content: 'get {\n  url: http://a.test\n}\n' },
      ],
    });
    expect(dialog()!.textContent).toContain('Everything came as it was.');
  });

  it('sends the YAML files of a folder of a Bruno collection, chosen alone', async () => {
    api.responses['import'] = {
      kind: 'collection',
      name: 'Shop',
      value: { info: { name: 'Shop' }, item: [] },
      report: { source: 'bruno', requests: 1, folders: 1, environments: 0, notes: [] },
    };
    await clickButton(fixture, 'Import');
    await choose(
      folder([
        ['shop/folder.yml', 'info:\n  name: Shop\n'],
        ['shop/sac/Get.yml', 'info:\n  type: http\n'],
        ['shop/.github/ci.yml', 'never'],
      ]),
    );
    const call = api.calls.find((c) => c.operation === 'import');
    expect(call?.payload).toEqual({
      content: '',
      files: [
        { path: 'shop/folder.yml', content: 'info:\n  name: Shop\n' },
        { path: 'shop/sac/Get.yml', content: 'info:\n  type: http\n' },
      ],
    });
    expect(state.collections().map((c) => c.name)).toContain('Shop');
  });

  it('says that a folder without the file of a collection or folder is not Bruno’s', async () => {
    await clickButton(fixture, 'Import');
    await choose(folder([['pets/Get.bru', 'get {\n}\n']]));
    expect(state.toast()).toMatchObject({
      kind: 'error',
      title: 'The import failed',
      detail:
        'Choose the folder of a Bruno collection (the one with bruno.json or opencollection.yml) or one of its folders',
    });
    expect(api.calls.some((c) => c.operation === 'import')).toBe(false);
    await choose([]);
    expect(dialog()?.getAttribute('aria-label')).toBe('Import your work');
  });

  it('imports every document of a ZIP chosen as a file, and shows its report', async () => {
    api.responses['import'] = {
      kind: 'collection',
      name: 'Shop',
      value: { info: { name: 'Shop' }, item: [] },
      more: [{ kind: 'environment', name: 'Local', value: { name: 'Local', values: [] } }],
      report: { source: 'archive', requests: 2, folders: 1, environments: 1, notes: [] },
    };
    await clickButton(fixture, 'Import');
    const file = dialog()!.querySelector<HTMLInputElement>(
      'input[type="file"]:not([webkitdirectory])',
    )!;
    expect(file.accept).toContain('.zip');
    Object.defineProperty(file, 'files', { value: [new File(['PK'], 'Team.ZIP')] });
    file.dispatchEvent(new Event('change'));
    await settle();
    const call = api.calls.find((c) => c.operation === 'import');
    expect(call?.payload).toEqual({ content: '', archive: btoa('PK') });
    expect(state.environments().map((e) => e.name)).toContain('Local');
    expect(dialog()!.textContent).toContain(
      'Imported from ZIP. Requests: 2, folders: 1, environments: 1.',
    );
  });

  it('exports the whole workspace as a ZIP from the bar, or says it has nothing', async () => {
    const exportButton = () =>
      root().querySelector<HTMLButtonElement>('button[title^="Download every collection"]')!;
    expect(exportButton().textContent?.trim()).toBe('Export');
    exportButton().click();
    await settle();
    expect(state.toast()).toMatchObject({
      kind: 'error',
      detail: 'This workspace has no collections or environments',
    });
    await state.createCollection('Shop');
    exportButton().click();
    await settle();
    expect(api.downloads.map((d) => d.name)).toEqual(['Test workspace.zip']);
    expect(state.toast()).toMatchObject({ title: 'File downloaded' });
  });

  it('closes when an import without a report ends, from a file too', async () => {
    api.responses['import'] = {
      kind: 'collection',
      name: 'Plain',
      value: { info: { name: 'Plain' }, item: [] },
    };
    await clickButton(fixture, 'Import');
    const file = dialog()!.querySelector<HTMLInputElement>(
      'input[type="file"]:not([webkitdirectory])',
    )!;
    Object.defineProperty(file, 'files', { value: [new File(['{}'], 'plain.json')] });
    file.dispatchEvent(new Event('change'));
    await settle();
    expect(dialog()).toBeNull();
    expect(state.imported()).toBeUndefined();
  });
});
