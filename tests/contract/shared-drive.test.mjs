// Contract tests of the collections shared in Google Drive (C-02): two Nexo, each signed in
// to Google with the person's own client (the builds of the tests carry no client of Nexo's),
// keep one folder of Drive, played here with its API, its sign-in and its tokens. One shares
// a collection sealed with a team key in the folder; the other brings in every collection of
// the folder; what each saves reaches the other on Reload or when the workspace opens, a save
// never writes over a teammate's, and a collection added to the folder later comes in too.
// The files picked in the folder come in by their names even when its listing leaves them
// out, as Drive does with Nexo's own client, and those that cannot say why.
import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { CLIENT, FOLDER, LINK, head, signedIn, startDrive } from './drive-fixture.mjs';

let drive;
let ana;
let ben;
let stop;

before(async () => {
  ({ drive, ana, ben, stop } = await startDrive());
});
after(async () => {
  await stop?.();
});

const request = (id, url) => ({ id, name: id, request: { method: 'GET', url } });
const read = async (server, id) => (await server.api('GET', `/documents/${id}`)).body;
const save = async (server, document) => {
  const saved = await server.api('PUT', '/documents', document);
  assert.equal(saved.status, 200, JSON.stringify(saved.body));
  return saved.body;
};
const collection = (id, name, items) => ({
  id,
  workspace_id: 'local',
  kind: 'collection',
  name,
  revision: 0,
  updated_at: 0,
  value: { info: { name, schema: '' }, item: items },
});

test('a collection shared in a folder of Google Drive is kept in step through its API', async () => {
  await save(ana, collection('c1', 'Shop', [request('r1', '/orders')]));
  const shared = await signedIn(ana, 'shared.share', {
    collection: 'c1',
    drive: LINK,
    client: CLIENT,
  });
  assert.match(shared.key, /^nexo-team-key-[0-9a-f]{64}$/);
  // The own client asks for every file, offline, with no picker.
  const [asked] = drive.authorizations;
  assert.equal(asked.scope, 'https://www.googleapis.com/auth/drive');
  assert.equal(asked.access_type, 'offline');
  assert.equal(asked.trigger_onepick, undefined);
  assert.match(asked.redirect_uri, /^http:\/\/127\.0\.0\.1:\d+\/$/);
  const [file] = drive.files.values();
  assert.equal(file.name, 'Shop.nexo-collection');
  assert.equal(file.parent, FOLDER);
  for (const secret of ['/orders', shared.key]) assert.ok(!head(file).body.includes(secret));
  // The link keeps the client, never its secret.
  const links = JSON.stringify((await ana.execute('shared.status', {})).links);
  assert.ok(!links.includes('GOCSPX-own'), links);

  // Ben brings in the folder, with the key.
  const linked = await signedIn(ben, 'shared.link', {
    drive: LINK,
    client: CLIENT,
    key: shared.key,
  });
  assert.equal(linked.collections.length, 1);
  assert.deepEqual(linked.skipped, []);
  const bens = await read(ben, linked.collection);
  assert.equal(bens.value.item[0].request.url, '/orders');
  bens.value.item.push(request('r2', '/customers'));
  await save(ben, bens);
  assert.equal(file.revisions.length, 2);

  // Ana's look every few seconds leaves Drive alone; Reload brings the change.
  const quiet = drive.asked.length;
  assert.deepEqual((await ana.execute('shared.poll', {})).changed, []);
  assert.equal(drive.asked.length, quiet);
  await ana.execute('shared.sync', { collection: 'c1' });
  assert.deepEqual(
    (await read(ana, 'c1')).value.item.map((item) => item.id),
    ['r1', 'r2'],
  );

  // Ana writes; Ben's save from the version before finds it and joins both at his next look.
  const anas = await read(ana, 'c1');
  anas.value.item[0].request.url = '/orders?by=ana';
  await save(ana, anas);
  const mine = await read(ben, linked.collection);
  mine.value.item[1].request.url = '/customers?by=ben';
  await save(ben, mine);
  assert.equal(file.revisions.length, 3);
  assert.deepEqual((await ben.execute('shared.poll', {})).changed, [linked.collection]);
  assert.equal(file.revisions.length, 4);
  await ana.execute('shared.sync', { collection: 'c1' });
  assert.deepEqual(
    (await read(ana, 'c1')).value.item.map((item) => item.request.url),
    ['/orders?by=ana', '/customers?by=ben'],
  );

  // A collection Ana adds to the folder comes to Ben when his workspace opens.
  await save(ana, collection('c2', 'Billing', [request('b1', '/invoices')]));
  await ana.execute('shared.share', {
    collection: 'c2',
    drive: LINK,
    client: CLIENT,
    encrypt: false,
  });
  const opened = await ben.execute('shared.poll', { opening: true });
  const names = opened.links.map((link) => link.name).sort();
  assert.deepEqual(names, ['Billing', 'Shop']);
});

test('the files picked in a folder of Google Drive come by their names, and those that cannot say why', async () => {
  await save(ana, collection('c3', 'Payments', [request('p1', '/pay')]));
  await ana.execute('shared.share', {
    collection: 'c3',
    drive: LINK,
    client: CLIENT,
    encrypt: false,
  });
  const file = [...drive.files.values()].find((each) => each.name === 'Payments.nexo-collection');
  drive.unlisted.add(file.id);
  // Not listed, it does not come by itself; picked, it comes by its name.
  const alone = await ben.api('POST', '/execute/shared.link', {
    workspace: 'local',
    drive: LINK,
    client: CLIENT,
  });
  assert.equal(alone.status, 400, JSON.stringify(alone.body));
  const missing = 'missingBBBBBBBBBB';
  const linked = await ben.execute('shared.link', {
    drive: LINK,
    client: CLIENT,
    picked: [file.id, missing, FOLDER],
  });
  assert.equal(linked.collections.length, 1);
  assert.equal((await read(ben, linked.collection)).name, 'Payments');
  assert.ok(drive.asked.includes(`GET /drive/v3/files/${missing}`));
  // One Drive does not show goes without a name, never with its id, and says why.
  assert.equal(linked.skipped.length, 1);
  assert.equal(linked.skipped[0].name, '');
  assert.match(linked.skipped[0].error, /Google Drive/);
  assert.equal(typeof linked.skipped[0].errorText.template, 'string');
});
