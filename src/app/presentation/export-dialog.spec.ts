import { ComponentFixture, TestBed } from '@angular/core/testing';
import { buttons, clickButton, control, fill } from '../testing/controls';
import { TEST_API, TestApi, testProviders } from '../testing/providers';
import { ExportDialog } from './export-dialog';
import { WorkspaceState } from './workspace-state';

const items = [
  {
    id: 'c1#/variable/0/value',
    document: 'c1',
    group: 'variable',
    origin: 'variable',
    label: 'base',
    place: [],
  },
  {
    id: 'c1#/auth/oauth2/1/value',
    document: 'c1',
    group: 'secret',
    origin: 'auth',
    label: 'clientSecret',
    place: [],
  },
  {
    id: 'c1#/item/0/request/header/0/value',
    document: 'c1',
    group: 'secret',
    origin: 'header',
    label: 'X-API-Key',
    place: ['Users', 'Get user'],
  },
  {
    id: 'vault:pay key',
    document: 'gone',
    group: 'secret',
    origin: 'vault',
    label: 'pay key',
    place: [],
  },
];

describe('ExportDialog', () => {
  let fixture: ComponentFixture<ExportDialog>;
  let api: TestApi;
  let state: WorkspaceState;
  const root = () => fixture.nativeElement as HTMLElement;
  const text = () => root().textContent ?? '';
  const box = (label: string) => control(root(), label) as HTMLInputElement;
  const exportButton = () =>
    buttons(root(), /^Export$/).find((b) => b.classList.contains('primary'))!;
  const builds = () => api.calls.filter((call) => call.operation === 'export.build');
  const tick = async (label: string) => {
    box(label).click();
    await fixture.whenStable();
  };

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: testProviders({
        'export.plan': { items },
        'export.build': { documents: [{ id: 'c1', kind: 'collection', name: 'Shop', value: {} }] },
      }),
      imports: [ExportDialog],
    });
    api = TestBed.inject(TEST_API);
    state = TestBed.inject(WorkspaceState);
    state.workspaceId.set('local');
    api.documentsStore.push({
      id: 'c1',
      workspace_id: 'local',
      kind: 'collection',
      name: 'Shop',
      revision: 1,
      updated_at: 0,
      value: { info: { name: 'Shop' }, item: [] },
    });
    await state.refresh();
    fixture = TestBed.createComponent(ExportDialog);
    await fixture.whenStable();
  });

  it('lists what may go, nothing ticked, and exports without values by default', async () => {
    await state.export(state.collections()[0]);
    await fixture.whenStable();
    expect(api.calls.find((call) => call.operation === 'export.plan')?.payload).toEqual({
      workspace: 'local',
      documents: ['c1'],
    });
    expect(text()).toContain('Include variable values (1)');
    expect(text()).toContain('Include secrets (3)');
    expect(text()).toContain('Shop');
    expect(text()).toContain('Users / Get user');
    expect(text()).toContain('gone');
    expect(root().querySelectorAll('input[type="checkbox"]:checked')).toHaveLength(0);
    expect(root().querySelector('input[type="password"]')).toBeNull();
    await clickButton(fixture, 'Cancel');
    expect(root().querySelector('[role="dialog"]')).toBeNull();
    await state.export(state.collections()[0]);
    await fixture.whenStable();
    exportButton().click();
    await fixture.whenStable();
    expect(builds()[0].payload).toEqual({ workspace: 'local', documents: ['c1'], include: [] });
    expect(api.downloads[0].name).toBe('Shop.collection.json');
    expect(state.toast()).toMatchObject({ title: 'File downloaded' });
    expect(root().querySelector('[role="dialog"]')).toBeNull();
  });

  it('ticks a group or an item, and seals ticked secrets with a password written twice', async () => {
    await state.export(state.collections()[0]);
    await fixture.whenStable();
    await tick('Include secrets');
    expect(root().querySelectorAll('.export-items input:checked')).toHaveLength(3);
    await tick('X-API-Key');
    expect(box('Include secrets').indeterminate).toBe(true);
    await tick('Include secrets');
    await tick('Include secrets');
    expect(root().querySelectorAll('.export-items input:checked')).toHaveLength(0);
    await tick('base');
    expect(box('Include variable values').checked).toBe(true);
    expect(exportButton().disabled).toBe(false);
    await tick('clientSecret');
    expect(text()).toContain('sealed with this password');
    expect(exportButton().disabled).toBe(true);
    await fill(fixture, 'Password', 'team secret');
    expect(text()).toContain('The passwords do not match');
    await fill(fixture, 'Repeat the password', 'team secret');
    expect(text()).not.toContain('The passwords do not match');
    exportButton().click();
    await fixture.whenStable();
    expect(builds()[0].payload).toEqual({
      workspace: 'local',
      documents: ['c1'],
      include: ['c1#/variable/0/value', 'c1#/auth/oauth2/1/value'],
      password: 'team secret',
    });
  });

  it('exports at once when nothing may go with it, and starts again empty', async () => {
    api.responses['export.plan'] = { items: [] };
    await state.initialize();
    await state.export();
    expect(builds()[0].payload).toEqual({ workspace: 'local', documents: ['c1'], include: [] });
    expect(api.downloads[0].name).toBe('Test workspace.zip');
    api.responses['export.plan'] = { items };
    await state.export();
    await fixture.whenStable();
    await tick('Include variable values');
    await clickButton(fixture, 'Close dialog');
    await state.export();
    await fixture.whenStable();
    expect(box('Include variable values').checked).toBe(false);
    expect(await state.saves.exports.download([], '')).toBe(true);
    expect(await state.saves.exports.download([], '')).toBe(false);
  });
});
