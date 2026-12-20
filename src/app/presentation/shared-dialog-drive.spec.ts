import { ComponentFixture, TestBed } from '@angular/core/testing';
import { ApiFailure } from '../application/ports';
import { GOOGLE_CLIENT_SECRET } from '../application/shared-use-cases';
import { SHARED } from '../composition/providers';
import { clickButton, control, fill } from '../testing/controls';
import { TEST_API, TestApi, testProviders } from '../testing/providers';
import { SharedDialog } from './shared-dialog';
import { SharedState } from './shared-state';
import { WorkspaceState } from './workspace-state';

const folder = 'https://drive.google.com/drive/folders/138LlbKjus1nS5Yw2pgRG3av5XHhwXq7l';
const file = 'https://drive.google.com/file/d/1ELSk6NQsZOe9nYCytcpLYhnL5MxAr2qD/view';

describe('SharedDialog with Google Drive', () => {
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

  it('brings in the collections of a folder, signing in when Drive asks, and says those not', async () => {
    TestBed.inject(SHARED).signIns.signInWith(async () => ({ picked: ['p1'] }));
    await open({ mode: 'link' });
    await fill(fixture, 'Where the team keeps it', 'drive');
    expect(text()).toContain("Google's file picker");
    await fill(fixture, 'Link of the file or folder in Google Drive', 'https://example.com/x');
    expect(root().querySelector('[role="status"]')?.textContent).toContain('Share → Copy link');
    expect(button('Bring it in').disabled).toBe(true);
    await fill(fixture, 'Link of the file or folder in Google Drive', ` ${folder} `);
    expect(root().querySelector('[role="status"]')).toBeNull();
    let asked = 0;
    api.responses['shared.link'] = () => {
      if (asked++ === 0) throw new ApiFailure('Pick the shared collections', 'signin', 400);
      return {
        collection: 'c2',
        collections: ['c2', 'c3'],
        skipped: [
          {
            name: 'Old.nexo-collection',
            error: 'This shared collection is encrypted: paste its team key',
            errorText: {
              text: 'This shared collection is encrypted: paste its team key',
              template: 'This shared collection is encrypted: paste its team key',
              params: {},
            },
          },
          { name: '', error: 'Google Drive refused the request (HTTP 400)' },
        ],
      };
    };
    await clickButton(fixture, 'Bring it in');
    expect(calls('shared.link').map((call) => call.payload)).toEqual([
      { workspace: 'local', drive: folder },
      { workspace: 'local', drive: folder, picked: ['p1'] },
    ]);
    expect(state.toast()).toMatchObject({ title: 'Shared collections brought in' });
    // What could not come stays said, each with why, with the dialog open; never by its id.
    const alert = root().querySelector('.shared-skipped')?.textContent ?? '';
    expect(alert).toContain('These did not come in');
    expect(alert).toContain('Old.nexo-collection');
    expect(alert).toContain('paste its team key');
    expect(alert).toContain('A file you picked');
    expect(alert).toContain('HTTP 400');
    expect(shared.dialog()).toEqual({ mode: 'link' });
    // Nothing came in: no toast says it was brought in.
    state.toast.set(undefined);
    api.responses['shared.link'] = {
      collection: null,
      collections: [],
      skipped: [{ name: 'Old.nexo-collection', error: 'x' }],
    };
    await clickButton(fixture, 'Bring it in');
    expect(state.toast()).toBeUndefined();
    expect(root().querySelector('.shared-skipped')?.textContent).toContain('Old.nexo-collection');
    api.responses['shared.link'] = { collection: 'c4' };
    await fill(fixture, 'Link of the file or folder in Google Drive', file);
    await clickButton(fixture, 'Bring it in');
    expect(state.toast()).toMatchObject({ title: 'Shared collection brought in' });
    expect(shared.dialog()).toBeUndefined();
  });

  it('shares the collections of Postman next to them, and gives the new team key once', async () => {
    await open({ mode: 'link' });
    await fill(fixture, 'Where the team keeps it', 'drive');
    await fill(fixture, 'Link of the file or folder in Google Drive', folder);
    const key = `nexo-team-key-${'ab'.repeat(32)}`;
    api.responses['shared.link'] = { collection: 'c2', collections: ['c2'], converted: 1, key };
    await clickButton(fixture, 'Bring it in');
    expect(state.toast()).toMatchObject({
      title: 'Shared collections brought in',
      message: 'shared.converted.toast',
    });
    expect(root().querySelector('.shared-converted')?.textContent).toContain(
      'collection of Postman',
    );
    expect(root().querySelector<HTMLInputElement>('input[readonly]')?.value).toBe(key);
    expect(shared.dialog()).toEqual({ mode: 'link' });
    // Sealed with the team key given, nothing is left to give: the dialog closes.
    api.responses['shared.link'] = { collection: 'c3', converted: 1, key: null };
    await fill(fixture, 'Link of the file or folder in Google Drive', file);
    await clickButton(fixture, 'Bring it in');
    expect(state.toast()).toMatchObject({
      title: 'Shared collection brought in',
      message: 'shared.converted.toast',
    });
    expect(shared.dialog()).toBeUndefined();
  });

  it('keeps the own Google client and signs in with it', async () => {
    await open({ mode: 'link' });
    await fill(fixture, 'Where the team keeps it', 'drive');
    await fill(fixture, 'Client ID', ' mine.apps.googleusercontent.com ');
    await fill(fixture, 'Client secret', 'GOCSPX-secret');
    await clickButton(fixture, 'Save the client');
    expect(state.toast()).toMatchObject({ title: 'Your Google client is saved' });
    expect(api.secretNames).toContain(GOOGLE_CLIENT_SECRET);
    expect((control(root(), 'Client secret') as HTMLInputElement).value).toBe('');
    expect(text()).toContain('with your own Google client');
    await fill(fixture, 'Link of the file or folder in Google Drive', file);
    api.responses['shared.link'] = { collection: 'c2' };
    await clickButton(fixture, 'Bring it in');
    expect(calls('shared.link')[0]?.payload).toEqual({
      workspace: 'local',
      drive: file,
      client: { id: 'mine.apps.googleusercontent.com', secretName: GOOGLE_CLIENT_SECRET },
    });
    // Opened again, it remembers the client; an empty id goes back to Nexo's.
    await open({ mode: 'link' });
    await fill(fixture, 'Where the team keeps it', 'drive');
    expect((control(root(), 'Client ID') as HTMLInputElement).value).toBe(
      'mine.apps.googleusercontent.com',
    );
    await fill(fixture, 'Client ID', '');
    await clickButton(fixture, 'Save the client');
    expect(state.toast()).toMatchObject({ title: "Nexo's Google client is used" });
    expect(api.secretNames).not.toContain(GOOGLE_CLIENT_SECRET);
    expect(text()).not.toContain('with your own Google client');
  });

  it('shares only in a folder of Drive, and signs in again for a collection shared there', async () => {
    await open({ mode: 'share', collection: 'c1' });
    await fill(fixture, 'Where the team keeps it', 'drive');
    expect(text()).toContain('Link of the folder in Google Drive');
    await fill(fixture, 'Link of the folder in Google Drive', file);
    expect(root().querySelector('[role="status"]')?.textContent).toContain(
      'paste the link of the folder',
    );
    expect(button('Share the collection').disabled).toBe(true);
    await fill(fixture, 'Link of the folder in Google Drive', folder);
    api.responses['shared.share'] = { collection: 'c1' };
    await clickButton(fixture, 'Share the collection');
    expect(calls('shared.share')[0]?.payload).toMatchObject({ drive: folder });

    shared.show([
      {
        collection: 'c1',
        name: 'Shop',
        kind: 'drive',
        path: `${folder}/Shop.nexo-collection`,
        encrypted: true,
        environments: [],
        conflicts: [],
        signIn: true,
        error: 'Sign in to Google Drive to reach the shared collection',
      },
    ]);
    await open({ mode: 'manage', collection: 'c1' });
    expect(text()).toContain('Google Drive');
    TestBed.inject(SHARED).signIns.signInWith(async (start) => {
      await start(true);
      return { picked: [] };
    });
    api.responses['shared.sync'] = { links: [] };
    await clickButton(fixture, 'Sign in to Google Drive');
    expect(calls('shared.signin')[0]?.payload).toEqual({
      workspace: 'local',
      collection: 'c1',
      openBrowser: true,
    });
    expect(calls('shared.sync')).toHaveLength(1);
  });
});
