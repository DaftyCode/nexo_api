import { ComponentFixture, TestBed } from '@angular/core/testing';
import { TEST_API, TestApi, testProviders } from '../testing/providers';
import { clickButton, exerciseControls, fill, renderDeferred } from '../testing/controls';
import { ApiFailure } from '../application/ports';
import { MongoPanel } from './mongo-panel';
import { WorkspaceState } from './workspace-state';
import { mongoReport as report } from '../testing/mongo-report';

const oidc = {
  issuer: 'https://idp.test',
  clientId: 'app',
  scopes: ['openid', 'offline_access'],
  tokenName: 'MONGODB-OIDC https://idp.test app',
  authorizationEndpoint: 'https://idp.test/authorize',
  tokenEndpoint: 'https://idp.test/token',
};

describe('MongoPanel with MONGODB-OIDC', () => {
  let fixture: ComponentFixture<MongoPanel>;
  let api: TestApi;
  const root = () => fixture.nativeElement as HTMLElement;
  const text = () => root().textContent ?? '';
  const settle = async () => {
    for (let i = 0; i < 4; i++) await fixture.whenStable();
    await renderDeferred(fixture);
  };
  const click = async (label: string | RegExp) => {
    await clickButton(fixture, label);
    await settle();
  };
  const choose = async (value: string) => {
    const select = root().querySelector<HTMLSelectElement>('select')!;
    select.value = value;
    select.dispatchEvent(new Event('input'));
    select.dispatchEvent(new Event('change'));
    await settle();
  };
  const box = (label: string) =>
    [...root().querySelectorAll('label')]
      .find((l) => l.textContent?.trim().startsWith(label))
      ?.querySelector('input') as HTMLInputElement;
  const tick = async (label: string) => {
    box(label).click();
    await settle();
  };

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      providers: testProviders(),
      imports: [MongoPanel],
    }).compileComponents();
    api = TestBed.inject(TEST_API);
    TestBed.inject(WorkspaceState).workspaceId.set('local');
    fixture = TestBed.createComponent(MongoPanel);
    await settle();
  });

  it('signs in without a password and keeps its settings outside the URI', async () => {
    await fill(fixture, 'Hosts', 'db.corp.test:27017');
    await click(/^Authentication$/);
    await choose('MONGODB-OIDC');
    expect(text()).toContain('Username (optional)');
    expect(text()).toContain('You sign in with your identity provider in the browser');
    expect(root().querySelector('input[type="password"]')).toBeNull();
    expect(text()).not.toContain('Authentication database');
    await tick('Trust this server with the sign-in');
    await tick('Send the ID token instead of the access token');
    await fill(fixture, 'Redirect URI', 'localhost:9000');
    expect(text()).toContain('The redirect URI is an http:// or https:// address');
    await fill(fixture, 'Redirect URI', 'http://localhost:9000/cb');
    await fill(fixture, 'Connection name', 'Corp');
    await click('Save connection');
    const [saved] = api.documentsStore;
    expect(saved.value).toEqual({
      uri: 'mongodb://db.corp.test:27017/?authMechanism=MONGODB-OIDC',
      oidc: { trusted: true, idToken: true, redirectUri: 'http://localhost:9000/cb' },
    });

    // Opened again, it shows them; another mechanism drops them.
    fixture.componentRef.setInput('connectionId', saved.id);
    await settle();
    await click(/^Authentication$/);
    expect(box('Trust this server with the sign-in').checked).toBe(true);
    await choose('SCRAM-SHA-256');
    await fill(fixture, 'Username', 'ana');
    await click('Save connection');
    expect(api.documentsStore[0].value).not.toHaveProperty('oidc');
  });

  it('every OIDC control reaches the form', async () => {
    await click(/^Authentication$/);
    await choose('MONGODB-OIDC');
    const unchanged = await exerciseControls(fixture, () => fixture.componentInstance['model'](), {
      skip: (control) =>
        (control as HTMLInputElement).type === 'file' ||
        // Its value fills the form only when "Use URI" is pressed.
        control.getAttribute('placeholder')?.startsWith('mongodb+srv://user') === true,
    });
    expect(unchanged).toEqual([]);
  });

  it('signs in with the identity provider when the server asks, then tests again', async () => {
    let asked = 0;
    api.responses['mongo.test'] = () => {
      if (asked++ === 0)
        throw new ApiFailure('Sign in with https://idp.test', 'database.oidc', 400, { oidc });
      return report;
    };
    api.responses['oauth2.authorize'] = (payload: Record<string, unknown>) =>
      payload['action'] === 'start'
        ? {
            session: 's1',
            mode: 'local',
            opened: true,
            authorizationUrl: 'https://idp.test/authorize?x',
            redirectUri: 'http://localhost:27097/redirect',
          }
        : { state: 'done', token: { id: 't1', name: oidc.tokenName } };
    await fill(fixture, 'Hosts', 'db.corp.test:27017');
    await click(/^Authentication$/);
    await choose('MONGODB-OIDC');
    await click('Test connection');
    await new Promise((resolve) => setTimeout(resolve, 800));
    await settle();
    expect(asked).toBe(2);
    const start = api.calls.find((call) => call.operation === 'oauth2.authorize')!;
    const rows = (start.payload['request'] as { request: { auth: { oauth2: unknown[] } } }).request
      .auth.oauth2;
    expect(rows).toContainEqual({ key: 'tokenName', value: oidc.tokenName, type: 'string' });
    expect(rows).toContainEqual({
      key: 'redirect_uri',
      value: 'http://localhost:27097/redirect',
      type: 'string',
    });
    expect(text()).toContain(report.serverVersion);
  });
});
