// Contract tests of a collection of Postman in a folder of Google Drive, played here
// (drive-fixture.mjs): the first Nexo that brings the folder in shares it as a
// `.nexo-collection` next to it (credentials masked, sealed with a new team key it shows
// once) and keeps its own credentials; the file of Postman stays as it was; a teammate with
// the key brings that shared collection in, and the collection of Postman is not converted
// again.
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

const TOKEN = 'postman-secret-token';
const exported = JSON.stringify({
  info: {
    _postman_id: 'b2f0c7a4-0000-4000-8000-000000000001',
    name: 'Europha',
    schema: 'https://schema.getpostman.com/json/collection/v2.1.0/collection.json',
  },
  item: [
    {
      name: 'List',
      request: {
        method: 'GET',
        url: 'https://api.europha.test/list',
        auth: { type: 'bearer', bearer: [{ key: 'token', value: TOKEN, type: 'string' }] },
      },
    },
  ],
});
const read = async (server, id) => (await server.api('GET', `/documents/${id}`)).body;
const named = (name) => [...drive.files.values()].filter((file) => file.name === name);

test('a collection of Postman in a folder of Google Drive is shared next to it once', async () => {
  const postman = drive.put('Europha.postman_collection.json', FOLDER, exported);
  const linked = await signedIn(ana, 'shared.link', { drive: LINK, client: CLIENT });
  assert.equal(linked.collections.length, 1, JSON.stringify(linked));
  assert.equal(linked.converted, 1);
  assert.match(linked.key, /^nexo-team-key-[0-9a-f]{64}$/);
  // Ana's collection keeps its token; the shared file has it masked, sealed with the key.
  const anas = await read(ana, linked.collection);
  assert.equal(anas.name, 'Europha');
  assert.equal(anas.value.item[0].request.auth.bearer[0].value, TOKEN);
  const [shared] = named('Europha.nexo-collection');
  assert.equal(shared.parent, FOLDER);
  const body = head(shared).body;
  assert.match(body, /"sealed"/);
  for (const secret of [TOKEN, 'api.europha.test', linked.key]) assert.ok(!body.includes(secret));
  // The file of Postman stays as it was.
  assert.equal(postman.revisions.length, 1);
  assert.equal(head(postman).body, exported);

  // Ben, with the key, brings the shared collection in; the one of Postman is not converted
  // again.
  const bens = await signedIn(ben, 'shared.link', {
    drive: LINK,
    client: CLIENT,
    key: linked.key,
  });
  assert.equal(bens.collections.length, 1, JSON.stringify(bens));
  assert.equal(bens.converted, 0);
  assert.equal(bens.key, null);
  assert.deepEqual(bens.skipped, []);
  const his = await read(ben, bens.collection);
  assert.equal(his.value.item[0].request.url, 'https://api.europha.test/list');
  assert.notEqual(his.value.item[0].request.auth.bearer[0].value, TOKEN);
  assert.equal(named('Europha.nexo-collection').length, 1);
  // Opening Ana's workspace converts nothing again either.
  await ana.execute('shared.poll', { opening: true });
  assert.equal(named('Europha.nexo-collection').length, 1);

  // A file that is not a collection, picked on its own, says so.
  const notes = drive.put('notes.json', FOLDER, '{"notes": []}');
  const refused = await ana.api('POST', '/execute/shared.link', {
    workspace: 'local',
    drive: `https://drive.google.com/file/d/${notes.id}/view`,
    client: CLIENT,
  });
  assert.equal(refused.status, 400, JSON.stringify(refused.body));
  assert.equal(refused.body.template, 'This file is not a collection that Nexo can bring in');
});
