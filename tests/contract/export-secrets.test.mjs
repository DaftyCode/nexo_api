// Contract tests of an export with the values of variables and the secrets chosen (C-03): Ana
// exports a collection and an environment, nothing but what she ticks leaving, the secrets
// sealed with a password and the vault's values out of every answer; Ben imports them in
// another Nexo with that password, after a wrong one, and the vault secrets go to his vault,
// those he already has with another value kept as they were.
import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { startServer } from './server.mjs';

let ana;
let ben;

const document = (id, kind, name, value) => ({
  id,
  workspace_id: 'local',
  kind,
  name,
  revision: 0,
  updated_at: 0,
  value,
});
const collection = {
  info: {
    name: 'Payments',
    schema: 'https://schema.getpostman.com/json/collection/v2.1.0/collection.json',
  },
  variable: [
    { key: 'base', value: 'https://pay.test' },
    { key: 'client_secret', value: 's3cret' },
    { key: 'token', value: '{{vault:ssh-p1}}' },
  ],
  auth: {
    type: 'oauth2',
    oauth2: [
      { key: 'clientId', value: 'shop', type: 'string' },
      { key: 'clientSecret', value: 'oauth-secret', type: 'string' },
    ],
  },
  item: [
    {
      name: 'Charge',
      request: {
        method: 'POST',
        url: '{{base}}/charge',
        header: [{ key: 'X-Signed', value: '{{vault:signing key}}' }],
      },
    },
  ],
};
const environment = {
  name: 'Dev',
  values: [
    { key: 'user', value: 'ana', type: 'default', enabled: true },
    { key: 'pin', value: '1234', type: 'secret', enabled: true },
  ],
};
const SECRETS = ['s3cret', 'oauth-secret', '1234', 'k-123', 'personal-token'];

before(async () => {
  [ana, ben] = await Promise.all([startServer(), startServer()]);
  for (const saved of [
    document('c1', 'collection', 'Payments', collection),
    document('e1', 'environment', 'Dev', environment),
  ])
    assert.equal((await ana.api('PUT', '/documents', saved)).status, 200);
  const stored = [
    ['signing key', { value: 'k-123', allowedHosts: ['pay.test'] }],
    ['ssh-p1', { value: 'personal-token' }],
  ];
  for (const [name, secret] of stored)
    assert.equal(
      (await ana.api('PUT', `/secrets/${encodeURIComponent(name)}`, secret)).status,
      200,
    );
});
after(async () => {
  await Promise.all([ana?.stop(), ben?.stop()]);
});

const failure = (promise, message) => assert.rejects(promise, { message });

test('an export lists what may go, and only what is ticked leaves, its secrets sealed', async () => {
  const documents = ['c1', 'e1'];
  const { items } = await ana.execute('export.plan', { documents });
  assert.deepEqual(
    items.map((item) => [item.id, item.group, item.label]),
    [
      ['c1#/variable/0/value', 'variable', 'base'],
      ['c1#/variable/1/value', 'secret', 'client_secret'],
      ['c1#/auth/oauth2/1/value', 'secret', 'clientSecret'],
      ['vault:signing key', 'secret', 'signing key'],
      ['e1#/values/0/value', 'variable', 'user'],
      ['e1#/values/1/value', 'secret', 'pin'],
    ],
  );
  for (const secret of SECRETS) assert.ok(!JSON.stringify(items).includes(secret), secret);

  const plain = await ana.execute('export.build', { documents, include: [] });
  const [shop, dev] = plain.documents;
  assert.deepEqual(
    shop.value.variable.map((variable) => variable.value),
    ['', '', '{{vault:ssh-p1}}'],
  );
  assert.equal(shop.value.auth.oauth2[0].value, 'shop');
  assert.equal(shop.value.auth.oauth2[1].value, '');
  assert.deepEqual(
    dev.value.values.map((variable) => variable.value),
    ['', ''],
  );
  assert.ok(!('nexoSecrets' in shop.value) && !('nexoSecrets' in dev.value));

  const include = items.map((item) => item.id);
  await failure(
    ana.execute('export.build', { documents, include }),
    'Write a password to seal the secrets',
  );
  await failure(
    ana.execute('export.build', { documents: ['c1', 'missing'], include, password: 'pw' }),
    'Resource not found',
  );
  const sealed = await ana.execute('export.build', { documents, include, password: 'team pw' });
  const text = JSON.stringify(sealed);
  for (const secret of SECRETS) assert.ok(!text.includes(secret), secret);
  assert.equal(sealed.documents[0].value.variable[0].value, 'https://pay.test');
  assert.equal(sealed.documents[1].value.values[0].value, 'ana');
  assert.equal(sealed.documents[0].value.nexoSecrets.nexo, 'nexo-secrets');
  assert.equal(sealed.documents[1].value.nexoSecrets.kdf.alg, 'PBKDF2-HMAC-SHA256');
  // Sealing is the engine's, asked only by Nexo itself.
  const seal = await ana.api('POST', '/execute/export.seal', { password: 'pw', contents: [] });
  assert.equal(seal.body.error, "This operation is Nexo's own");

  // Ben brings them in: without the password they come without the secrets.
  const content = (index) => JSON.stringify(sealed.documents[index].value);
  const closed = await ben.execute('import', { content: content(0) });
  assert.equal(closed.sealedSecrets, true);
  assert.equal(closed.value.variable[1].value, '');
  assert.ok(!('nexoSecrets' in closed.value));
  await failure(
    ben.execute('import', { content: content(0), password: 'wrong pw' }),
    'The password does not open the secrets of this file',
  );
  const opened = await ben.execute('import', { content: content(0), password: 'team pw' });
  assert.equal(opened.value.variable[1].value, 's3cret');
  assert.equal(opened.value.auth.oauth2[1].value, 'oauth-secret');
  assert.equal(opened.secretsAdded, 1);
  assert.ok(!('vault' in opened) && !JSON.stringify(opened).includes('k-123'));
  const listed = (await ben.api('GET', '/secrets')).body.secrets;
  assert.deepEqual(listed, [{ name: 'signing key', allowedHosts: ['pay.test'] }]);
  const env = await ben.execute('import', { content: content(1), password: 'team pw' });
  assert.equal(env.value.values[1].value, '1234');

  // What his vault already has with another value stays as it was.
  assert.equal((await ben.api('PUT', '/secrets/signing%20key', { value: 'his-own' })).status, 200);
  const again = await ben.execute('import', { content: content(0), password: 'team pw' });
  assert.deepEqual(again.secretsKept, ['signing key']);
  assert.equal(again.secretsAdded, 0);
});
