import {
  DEFAULT_OIDC_REDIRECT_URI,
  connectionProblem,
  connectionValue,
  emptyConnectionForm,
  formatMongoUri,
  oidcProblem,
  oidcSettings,
  parseCompassExport,
  parseMongoUri,
} from './mongo';

describe('MONGODB-OIDC connections', () => {
  it('reads and writes the mechanism in the URI, with the user name optional', () => {
    const { form } = parseMongoUri('mongodb://ana@db.test/?authMechanism=MONGODB-OIDC');
    expect(form.auth).toBe('MONGODB-OIDC');
    expect(form.username).toBe('ana');
    expect(formatMongoUri(form)).toBe('mongodb://ana@db.test/?authMechanism=MONGODB-OIDC');
    const anonymous = { ...emptyConnectionForm(), auth: 'MONGODB-OIDC' as const };
    expect(connectionProblem(anonymous)).toBeUndefined();
    expect(formatMongoUri(anonymous)).toBe('mongodb://localhost:27017/?authMechanism=MONGODB-OIDC');
  });

  it('keeps only the OIDC settings that are set, read defensively', () => {
    expect(oidcSettings(undefined)).toBeUndefined();
    expect(oidcSettings({ trusted: false, redirectUri: '  ' })).toBeUndefined();
    expect(
      oidcSettings({ trusted: true, idToken: 'yes', redirectUri: ' http://localhost:8080/cb ' }),
    ).toEqual({ trusted: true, redirectUri: 'http://localhost:8080/cb' });
    expect(connectionValue({ uri: 'mongodb://db', oidc: { idToken: true } }).oidc).toEqual({
      idToken: true,
    });
    expect(connectionValue({ uri: 'mongodb://db', oidc: 'x' }).oidc).toBeUndefined();
  });

  it('checks the redirect URI only for OIDC connections', () => {
    expect(DEFAULT_OIDC_REDIRECT_URI).toBe('http://localhost:27097/redirect');
    expect(oidcProblem('MONGODB-OIDC', '')).toBeUndefined();
    expect(oidcProblem('MONGODB-OIDC', 'https://app.test/callback')).toBeUndefined();
    expect(oidcProblem('MONGODB-OIDC', 'localhost:27097')).toBe(
      'The redirect URI is an http:// or https:// address',
    );
    expect(oidcProblem('SCRAM-SHA-256', 'localhost:27097')).toBeUndefined();
  });

  it('imports the OIDC options of MongoDB Compass', () => {
    const file = JSON.stringify({
      type: 'Compass Connections',
      connections: [
        {
          favorite: { name: 'Corp' },
          connectionOptions: {
            connectionString: 'mongodb://db.corp.test/?authMechanism=MONGODB-OIDC',
            oidc: {
              redirectURI: 'http://localhost:9000/cb',
              enableUntrustedEndpoints: true,
              passIdTokenAsAccessToken: true,
            },
          },
        },
        {
          connectionOptions: { connectionString: 'mongodb://plain.test', oidc: {} },
        },
      ],
    });
    const [corp, plain] = parseCompassExport(file);
    expect(corp.oidc).toEqual({
      trusted: true,
      idToken: true,
      redirectUri: 'http://localhost:9000/cb',
    });
    expect(corp.uri).toBe('mongodb://db.corp.test/?authMechanism=MONGODB-OIDC');
    expect(plain.oidc).toBeUndefined();
  });
});
