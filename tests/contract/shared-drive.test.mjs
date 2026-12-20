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
import { fixture, startServer } from './server.mjs';

const FOLDER = '138LlbKjus1nS5Yw2pgRG3av5XHhwXq7l';
const LINK = `https://drive.google.com/drive/folders/${FOLDER}?usp=sharing`;
const CLIENT = { id: 'own.apps.googleusercontent.com', secretName: 'Google Drive client secret' };

/**
 * Drive's files with their revisions, those its listing leaves out, the tokens it gave and
 * what it was asked.
 */
const drive = {
  files: new Map(),
  unlisted: new Set(),
  tokens: new Set(),
  asked: [],
  authorizations: [],
  next: 0,
};
let google;
let ana;
let ben;

const head = (file) => file.revisions.at(-1);
const answer = (response, status, value) =>
  response.writeHead(status, { 'content-type': 'application/json' }).end(JSON.stringify(value));

/** The two parts of an upload of a new file: its name and folder, then its bytes. */
function parts(request, body) {
  const boundary = /boundary=([^;]+)/.exec(request.headers['content-type'])[1];
  const [, metadata, bytes] = body.split(`--${boundary}`);
  const content = (part) => part.slice(part.indexOf('\r\n\r\n') + 4, part.lastIndexOf('\r\n'));
  return [JSON.parse(content(metadata)), content(bytes)];
}

function revise(file, body) {
  file.revisions.push({ id: `rev-${++drive.next}`, body });
  return { id: file.id, headRevisionId: head(file).id };
}

before(async () => {
  google = await fixture((request, body, response) => {
    const address = new URL(request.url, 'http://drive');
    const path = address.pathname;
    if (path === '/auth') {
      const query = Object.fromEntries(address.searchParams);
      drive.authorizations.push(query);
      const back = new URL(query.redirect_uri);
      back.search = new URLSearchParams({ code: 'code-1', state: query.state }).toString();
      return response.writeHead(302, { location: back.toString() }).end();
    }
    if (path === '/token') {
      const form = new URLSearchParams(body);
      if (form.get('client_secret') !== 'GOCSPX-own') return answer(response, 401, {});
      const token = `access-${++drive.next}`;
      drive.tokens.add(token);
      return answer(response, 200, {
        access_token: token,
        refresh_token: 'refresh-1',
        expires_in: 3600,
        token_type: 'Bearer',
      });
    }
    drive.asked.push(`${request.method} ${path}`);
    const token = (request.headers.authorization ?? '').replace(/^Bearer /, '');
    if (!drive.tokens.has(token)) return answer(response, 401, { error: { code: 401 } });
    // Shared drives are reached too.
    if (address.searchParams.get('supportsAllDrives') !== 'true') return answer(response, 400, {});
    if (path === '/drive/v3/files' && request.method === 'GET') {
      const [, folder] = /'([^']+)' in parents/.exec(address.searchParams.get('q'));
      const named = /name = '([^']+)'/.exec(address.searchParams.get('q'))?.[1];
      const files = [...drive.files.values()]
        .filter((file) => file.parent === folder && !drive.unlisted.has(file.id))
        .filter((file) => !named || file.name === named)
        .map((file) => ({ id: file.id, name: file.name, headRevisionId: head(file).id }));
      return answer(response, 200, { files });
    }
    if (path === '/upload/drive/v3/files' && request.method === 'POST') {
      const [metadata, bytes] = parts(request, body);
      const file = { id: `file-${++drive.next}xxxxxxxx`, name: metadata.name, revisions: [] };
      file.parent = metadata.parents[0];
      drive.files.set(file.id, file);
      return answer(response, 200, revise(file, bytes));
    }
    const [, upload, id, revisions, revision] =
      /^(\/upload)?\/drive\/v3\/files\/([^/]+)(\/revisions)?(?:\/([^/]+))?$/.exec(path) ?? [];
    const file = drive.files.get(id);
    if (!file) return answer(response, 404, { error: { code: 404 } });
    if (upload) return answer(response, 200, revise(file, body));
    if (revisions && !revision)
      return answer(response, 200, { revisions: file.revisions.map(({ id }) => ({ id })) });
    if (address.searchParams.get('alt') === 'media') {
      const found = revision ? file.revisions.find((each) => each.id === revision) : head(file);
      return response.writeHead(200).end(found.body);
    }
    return answer(response, 200, {
      id: file.id,
      name: file.name,
      mimeType: 'application/json',
      headRevisionId: head(file).id,
      trashed: false,
    });
  });
  const environment = { NEXO_GOOGLE_API_URL: google.url };
  [ana, ben] = await Promise.all([startServer(environment), startServer(environment)]);
  for (const server of [ana, ben])
    await server.api('PUT', `/secrets/${encodeURIComponent(CLIENT.secretName)}`, {
      value: 'GOCSPX-own',
    });
});
after(async () => {
  await ana?.stop();
  await ben?.stop();
  await google?.close();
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

/** Runs an operation; when Drive asks to sign in, signs in in the browser played here. */
async function signedIn(server, operation, payload) {
  const tried = await server.api('POST', `/execute/${operation}`, {
    workspace: 'local',
    ...payload,
  });
  if (tried.status === 200) return tried.body;
  assert.equal(tried.body.code, 'signin', JSON.stringify(tried.body));
  const started = await server.execute('shared.signin', {
    drive: payload.drive,
    client: CLIENT,
    openBrowser: false,
  });
  assert.equal(started.systemBrowser, true);
  assert.equal(started.picker, false);
  const back = await fetch(started.authorizationUrl, { redirect: 'manual' });
  assert.equal((await fetch(back.headers.get('location'))).status, 200);
  for (let attempt = 0; attempt < 50; attempt++) {
    const status = await server.execute('oauth2.authorize', {
      action: 'status',
      session: started.session,
    });
    if (status.state === 'done') return server.execute(operation, payload);
    assert.equal(status.state, 'waiting', JSON.stringify(status));
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error('The sign-in did not finish');
}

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
