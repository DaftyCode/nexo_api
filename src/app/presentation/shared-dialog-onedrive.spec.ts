import { ComponentFixture, TestBed } from '@angular/core/testing';
import { ApiFailure } from '../application/ports';
import { SHARED } from '../composition/providers';
import { clickButton, control, fill } from '../testing/controls';
import { TEST_API, TestApi, testProviders } from '../testing/providers';
import { SharedDialog } from './shared-dialog';
import { SharedState } from './shared-state';
import { WorkspaceState } from './workspace-state';

const folder = 'https://1drv.ms/f/s!AmB2c3D4e5F6g7H8';
const file = 'https://contoso.sharepoint.com/:u:/s/Team/EaBcDeF?e=4Gh';

describe('SharedDialog with OneDrive', () => {
  let fixture: ComponentFixture<SharedDialog>;
  let api: TestApi;
  let state: WorkspaceState;
  let shared: SharedState;
  const root = () => fixture.nativeElement as HTMLElement;
  const text = () => root().textContent ?? '';
  const open = async (dialog: Parameters<SharedState['dialog']['set']>[0]) => {
    shared.dialog.set(dialog);
    await fixture.whenStable();
  };
  const calls = (operation: string) => api.calls.filter((each) => each.operation === operation);
  const button = (label: string) =>
    [...root().querySelectorAll('button')].find((each) => each.textContent?.includes(label))!;
  const status = () => root().querySelector('[role="status"]')?.textContent ?? '';

  beforeEach(async () => {
    TestBed.configureTestingModule({ providers: testProviders(), imports: [SharedDialog] });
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
    shared = TestBed.inject(SharedState);
    fixture = TestBed.createComponent(SharedDialog);
    await fixture.whenStable();
  });

  it('brings in a folder of OneDrive, signing in when Microsoft asks', async () => {
    TestBed.inject(SHARED).signIns.signInWith(async () => ({ picked: [] }));
    await open({ mode: 'link' });
    await fill(fixture, 'Where the team keeps it', 'onedrive');
    expect(text()).toContain('Microsoft Graph');
    await fill(fixture, 'Link of the file or folder in OneDrive', 'https://example.com/f/x');
    expect(status()).toContain('OneDrive or SharePoint');
    expect(button('Bring it in').disabled).toBe(true);
    await fill(fixture, 'Link of the file or folder in OneDrive', ` ${folder} `);
    expect(root().querySelector('[role="status"]')).toBeNull();
    let asked = 0;
    api.responses['shared.link'] = () => {
      if (asked++ === 0) throw new ApiFailure('Sign in to OneDrive', 'signin', 400);
      return { collection: 'c2', collections: ['c2'] };
    };
    await clickButton(fixture, 'Bring it in');
    expect(calls('shared.link').map((call) => call.payload)).toEqual([
      { workspace: 'local', onedrive: folder },
      { workspace: 'local', onedrive: folder },
    ]);
    expect(state.toast()).toMatchObject({ title: 'Shared collections brought in' });
    expect(shared.dialog()).toBeUndefined();
  });

  it('keeps the own Microsoft client, with its directory, and goes back to Nexo’s', async () => {
    await open({ mode: 'link' });
    await fill(fixture, 'Where the team keeps it', 'onedrive');
    expect(() => control(root(), 'Client secret')).toThrow();
    await fill(fixture, 'Client ID', ' 11111111-2222-3333-4444-555555555555 ');
    await fill(fixture, 'Directory (tenant)', 'contoso.com');
    await clickButton(fixture, 'Save the client');
    expect(state.toast()).toMatchObject({ title: 'Your Microsoft client is saved' });
    expect(text()).toContain('with your own Microsoft client');
    await fill(fixture, 'Link of the file or folder in OneDrive', file);
    api.responses['shared.link'] = { collection: 'c2' };
    await clickButton(fixture, 'Bring it in');
    expect(calls('shared.link')[0]?.payload).toEqual({
      workspace: 'local',
      onedrive: file,
      client: { id: '11111111-2222-3333-4444-555555555555', tenant: 'contoso.com' },
    });
    // Opened again it remembers it; switching to Drive shows the Google client instead.
    await open({ mode: 'link' });
    await fill(fixture, 'Where the team keeps it', 'onedrive');
    expect((control(root(), 'Directory (tenant)') as HTMLInputElement).value).toBe('contoso.com');
    await fill(fixture, 'Where the team keeps it', 'drive');
    expect((control(root(), 'Client ID') as HTMLInputElement).value).toBe('');
    await fill(fixture, 'Where the team keeps it', 'onedrive');
    await fill(fixture, 'Client ID', '');
    await clickButton(fixture, 'Save the client');
    expect(state.toast()).toMatchObject({ title: "Nexo's Microsoft client is used" });
    expect(text()).not.toContain('with your own Microsoft client');
  });

  it('shares only in a folder of OneDrive, and signs in again for a collection there', async () => {
    await open({ mode: 'share', collection: 'c1' });
    await fill(fixture, 'Where the team keeps it', 'onedrive');
    await fill(fixture, 'Link of the folder in OneDrive', file);
    expect(status()).toContain('Share in a folder of OneDrive');
    expect(button('Share the collection').disabled).toBe(true);
    // A link whose path does not say what it names is asked to Graph.
    await fill(fixture, 'Link of the folder in OneDrive', 'https://onedrive.live.com/?id=ABC');
    expect(button('Share the collection').disabled).toBe(false);
    await fill(fixture, 'Link of the folder in OneDrive', folder);
    api.responses['shared.share'] = { collection: 'c1' };
    await clickButton(fixture, 'Share the collection');
    expect(calls('shared.share')[0]?.payload).toMatchObject({ onedrive: folder });

    shared.show([
      {
        collection: 'c1',
        name: 'Shop',
        kind: 'onedrive',
        path: 'https://onedrive.live.com/Shop.nexo-collection',
        encrypted: false,
        environments: [],
        conflicts: [],
        signIn: true,
        error: 'Sign in to OneDrive to reach the shared collection',
      },
    ]);
    await open({ mode: 'manage', collection: 'c1' });
    expect(root().querySelector('dt')?.textContent).toContain('OneDrive');
    TestBed.inject(SHARED).signIns.signInWith(async (start) => {
      await start(true);
      return { picked: [] };
    });
    api.responses['shared.sync'] = { links: [] };
    await clickButton(fixture, 'Sign in to OneDrive');
    expect(calls('shared.signin')[0]?.payload).toEqual({
      workspace: 'local',
      collection: 'c1',
      openBrowser: true,
    });
  });
});
