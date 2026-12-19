import { ComponentFixture, TestBed } from '@angular/core/testing';
import { buttons, clickButton, fill } from '../testing/controls';
import { TEST_API, TestApi, testProviders } from '../testing/providers';
import { ImportPassword } from './import-password';
import { WorkspaceState } from './workspace-state';

const WRONG = 'The password does not open the secrets of this file';

describe('ImportPassword', () => {
  let fixture: ComponentFixture<ImportPassword>;
  let api: TestApi;
  let state: WorkspaceState;
  const root = () => fixture.nativeElement as HTMLElement;
  const text = () => root().textContent ?? '';
  const imports = () => api.calls.filter((call) => call.operation === 'import');
  const shown = async () => {
    await new Promise((resolve) => setTimeout(resolve));
    await fixture.whenStable();
  };

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: testProviders({
        import: (payload: Record<string, unknown>) => {
          if (payload['password'] === 'wrong') throw new Error(WRONG);
          return {
            kind: 'collection',
            name: 'Shop',
            value: { info: { name: 'Shop' }, item: [] },
            ...(payload['password'] ? { secretsKept: ['pay key'] } : { sealedSecrets: true }),
          };
        },
      }),
      imports: [ImportPassword],
    });
    api = TestBed.inject(TEST_API);
    state = TestBed.inject(WorkspaceState);
    state.workspaceId.set('local');
    fixture = TestBed.createComponent(ImportPassword);
    await fixture.whenStable();
  });

  it('asks the password of sealed secrets, again after a wrong one, and says what the vault kept', async () => {
    expect(root().querySelector('[role="dialog"]')).toBeNull();
    const importing = state.importContent('{}');
    await shown();
    expect(text()).toContain('This file brings sealed secrets');
    expect(root().querySelector('[role="alert"]')).toBeNull();
    const bring = () => buttons(root(), 'Bring the secrets')[0];
    expect(bring().disabled).toBe(true);
    await fill(fixture, 'Password', 'wrong');
    await clickButton(fixture, 'Bring the secrets');
    await shown();
    expect(root().querySelector('[role="alert"]')?.textContent).toContain(WRONG);
    expect((root().querySelector('input') as HTMLInputElement).value).toBe('');
    await fill(fixture, 'Password', 'right');
    root()
      .querySelector('input')!
      .dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
    expect(await importing).toBe(true);
    await fixture.whenStable();
    expect(root().querySelector('[role="dialog"]')).toBeNull();
    expect(imports().map((call) => call.payload['password'])).toEqual([
      undefined,
      'wrong',
      'right',
    ]);
    expect(state.toast()).toMatchObject({
      kind: 'info',
      title: 'Import completed',
      message: 'toast.secretsKept',
      params: { v0: 'Shop', v1: 'pay key' },
    });
  });

  it('imports without the secrets when the person chooses so', async () => {
    const importing = state.importContent('{}');
    await shown();
    await clickButton(fixture, 'Import without secrets');
    expect(await importing).toBe(true);
    expect(imports()).toHaveLength(1);
    expect(state.toast()).toMatchObject({
      title: 'Imported without its secrets',
      message: 'toast.unsealed',
    });
  });
});
