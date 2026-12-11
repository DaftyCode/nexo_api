// Contract tests for MONGODB-OIDC: a server that asks for it (played on loopback, as only
// MongoDB Enterprise and Atlas have it), the sign-in the interface runs when Nexo asks for
// one, and the token renewed when the server wants a new one.
import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { fixture, freePort } from './server.mjs';
import { server } from './mongo-fixture.mjs';
import { decode, encode, failure, fakeMongo, hello } from './mongo-wire-fixture.mjs';

let idp;
let mongo;
/** What the identity provider received: authorization requests and token requests. */
const authorizations = [];
const exchanges = [];
/** What the server received: principal names, tokens, and the tokens it no longer takes. */
const principals = [];
const tokens = [];
const expired = new Set();

before(async () => {
  idp = await fixture((request, body, response) => {
    const address = new URL(request.url, 'http://idp');
    response.setHeader('content-type', 'application/json');
    if (address.pathname === '/.well-known/openid-configuration') {
      return response.end(
        JSON.stringify({
          issuer: idp.url,
          authorization_endpoint: `${idp.url}/authorize`,
          token_endpoint: `${idp.url}/token`,
        }),
      );
    }
    if (address.pathname === '/authorize') {
      const query = Object.fromEntries(address.searchParams);
      authorizations.push(query);
      const back = new URL(query.redirect_uri);
      back.search = new URLSearchParams({ code: 'code-1', state: query.state }).toString();
      response.writeHead(302, { location: back.toString() });
      return response.end();
    }
    const form = Object.fromEntries(new URLSearchParams(body));
    exchanges.push(form);
    const challenge = createHash('sha256')
      .update(form.code_verifier ?? '')
      .digest('base64url');
    if (
      form.grant_type === 'authorization_code' &&
      challenge === authorizations.at(-1)?.code_challenge
    ) {
      return response.end(
        JSON.stringify({
          access_token: 'jwt-1',
          refresh_token: 'refresh-1',
          token_type: 'Bearer',
          expires_in: 3600,
        }),
      );
    }
    if (form.grant_type === 'refresh_token' && form.refresh_token === 'refresh-1') {
      return response.end(
        JSON.stringify({ access_token: 'jwt-2', token_type: 'Bearer', expires_in: 3600 }),
      );
    }
    response.statusCode = 400;
    response.end(JSON.stringify({ error: 'invalid_grant' }));
  });
  mongo = await fakeMongo((command, connection) => {
    const name = Object.keys(command)[0];
    if (['hello', 'isMaster', 'ismaster'].includes(name)) return hello();
    if (name === 'saslStart' || name === 'saslContinue') {
      if (name === 'saslStart' && command.mechanism !== 'MONGODB-OIDC')
        return failure(334, 'MechanismUnavailable', 'Only MONGODB-OIDC is enabled');
      const payload = decode(command.payload);
      if (payload.jwt === undefined) {
        // The first step: the server names the provider to sign in with.
        principals.push(payload.n ?? null);
        const provider = { issuer: idp.url, clientId: 'nexo-test', requestScopes: ['mongo.read'] };
        return { conversationId: 1, done: false, payload: encode(provider), ok: 1 };
      }
      tokens.push(payload.jwt);
      if (!['jwt-1', 'jwt-2'].includes(payload.jwt))
        return failure(18, 'AuthenticationFailed', 'Authentication failed.');
      connection.token = payload.jwt;
      return { conversationId: 1, done: true, payload: Buffer.alloc(0), ok: 1 };
    }
    if (name === 'endSessions') return { ok: 1 };
    if (!connection.token) return failure(13, 'Unauthorized', `${name} requires authentication`);
    if (expired.has(connection.token))
      return failure(391, 'ReauthenticationRequired', 'The access token expired');
    if (name === 'buildInfo') return { version: '7.0.14', ok: 1 };
    if (name === 'listDatabases') {
      const sales = { name: 'sales', sizeOnDisk: 8192, empty: false };
      return { databases: [sales], totalSize: 8192, ok: 1 };
    }
    return { ok: 1 };
  });
});
after(async () => {
  await Promise.all([idp?.close(), mongo?.close()]);
});

const connection = () => ({
  uri: `mongodb://127.0.0.1:${mongo.port}/?authMechanism=MONGODB-OIDC&serverSelectionTimeoutMS=3000`,
});
const execute = (operation) =>
  server.api('POST', `/execute/${operation}`, { workspace: 'local', connection: connection() });

/** The browser sign-in the interface runs (`oidcAuthorization`), the browser played here. */
async function signIn(asked, redirectUri) {
  const row = (key, value) => ({ key, value, type: 'string' });
  const auth = {
    type: 'oauth2',
    oauth2: [
      row('grant_type', 'authorization_code_with_pkce'),
      row('authUrl', asked.authorizationEndpoint),
      row('accessTokenUrl', asked.tokenEndpoint),
      row('clientId', asked.clientId ?? ''),
      row('scope', asked.scopes.join(' ')),
      row('redirect_uri', redirectUri),
      row('client_authentication', 'body'),
      row('challengeAlgorithm', 'S256'),
      row('tokenName', asked.tokenName),
    ],
  };
  const started = await server.execute('oauth2.authorize', {
    request: {
      name: 'OAuth 2.0',
      request: { method: 'GET', url: 'https://oauth2.invalid/', auth },
    },
    variables: [],
    globals: [],
    context: { ancestors: [] },
    action: 'start',
    openBrowser: false,
  });
  assert.equal(started.mode, 'loopback');
  const back = await fetch(started.authorizationUrl, { redirect: 'manual' });
  assert.equal((await fetch(back.headers.get('location'))).status, 200);
  for (let attempt = 0; attempt < 50; attempt++) {
    const status = await server.execute('oauth2.authorize', {
      action: 'status',
      session: started.session,
    });
    if (status.state !== 'waiting') return status;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error('The sign-in did not finish');
}

test('a server that asks for MONGODB-OIDC gets the token of the browser sign-in', async () => {
  const refused = await execute('mongo.test');
  assert.equal(refused.status, 400);
  assert.equal(refused.body.code, 'database.oidc');
  assert.match(refused.body.error, /Sign in with http:\/\/127\.0\.0\.1:\d+ to use this connection/);
  const asked = refused.body.detail.oidc;
  assert.deepEqual(asked, {
    issuer: idp.url,
    clientId: 'nexo-test',
    scopes: ['openid', 'offline_access', 'mongo.read'],
    tokenName: `MONGODB-OIDC ${idp.url} nexo-test`,
    authorizationEndpoint: `${idp.url}/authorize`,
    tokenEndpoint: `${idp.url}/token`,
  });
  // No user name: the server is asked who signs in without one.
  assert.deepEqual(principals, [null]);

  const signedIn = await signIn(asked, `http://127.0.0.1:${await freePort()}/redirect`);
  assert.equal(signedIn.state, 'done');
  const authorization = authorizations.at(-1);
  assert.equal(authorization.client_id, 'nexo-test');
  assert.equal(authorization.scope, 'openid offline_access mongo.read');
  assert.equal(authorization.code_challenge_method, 'S256');
  const exchange = exchanges.at(-1);
  assert.equal(exchange.grant_type, 'authorization_code');
  assert.equal(exchange.client_id, 'nexo-test');
  assert.equal(exchange.client_secret, undefined);

  // The call again, as the interface makes it after the sign-in.
  const tested = await execute('mongo.test');
  assert.equal(tested.status, 200, JSON.stringify(tested.body));
  assert.equal(tested.body.serverVersion, '7.0.14');
  assert.equal(tested.body.authMechanism, 'MONGODB-OIDC');
  assert.deepEqual(tokens, ['jwt-1']);
});

test('a token the server no longer takes is renewed with its refresh token', async () => {
  const listed = await execute('mongo.databases');
  assert.equal(listed.status, 200, JSON.stringify(listed.body));
  assert.match(JSON.stringify(listed.body), /"sales"/);
  expired.add('jwt-1');
  const again = await execute('mongo.databases');
  assert.equal(again.status, 200, JSON.stringify(again.body));
  assert.equal(tokens.at(-1), 'jwt-2');
  const renewal = exchanges.at(-1);
  assert.equal(renewal.grant_type, 'refresh_token');
  assert.equal(renewal.client_id, 'nexo-test');
  // Renewed in place: still one token under the name the engine looks for.
  const { tokens: kept } = await server.execute('oauth2.tokens', { action: 'list' });
  assert.equal(kept.filter((token) => token.name.startsWith('MONGODB-OIDC')).length, 1);
  assert.doesNotMatch(server.logs(), /jwt-1|jwt-2|refresh-1/);
});

test('MONGODB-OIDC takes no workload identity: Nexo signs in in the browser', async () => {
  const uri = `mongodb://127.0.0.1:${mongo.port}/?authMechanism=MONGODB-OIDC&authMechanismProperties=ENVIRONMENT:azure,TOKEN_RESOURCE:nexo`;
  await assert.rejects(
    server.execute('mongo.test', { connection: { uri } }),
    /the azure environment \(workload identity\) is not supported/,
  );
});
