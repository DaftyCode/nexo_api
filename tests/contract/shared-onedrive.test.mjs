// Contract tests of the collections shared in OneDrive (C-02): two Nexo, each signed in to
// Microsoft with the person's own client (the builds of the tests carry no client of
// Nexo's), keep one folder of OneDrive, played here with Microsoft Graph, its sign-in and its
// tokens. One shares a collection sealed with a team key in the folder; the other brings in
// every collection of the folder; what each saves reaches the other on Reload or when the
// workspace opens, a save never writes over a teammate's, and a collection added to the
// folder later comes in too.
import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { fixture, startServer } from './server.mjs';

const DRIVE = 'b!drive-1';
const FOLDER = '01FOLDER';
const LINK = 'https://1drv.ms/f/s!AmB2c3D4e5F6g7H8';
const CLIENT = { id: '11111111-2222-3333-4444-555555555555', tenant: 'contoso.com' };

/** OneDrive's items, the links that name them, the tokens it gave and what it was asked. */
const graph = {
  items: new Map([[FOLDER, { name: 'Team', parent: '', folder: true, bytes: '', version: 0 }]]),
  links: new Map([[`u!${Buffer.from(LINK).toString('base64url')}`, FOLDER]]),
  tokens: new Set(),
  asked: [],
  authorizations: [],
  next: 0,
};
let microsoft;
let ana;
let ben;

const answer = (response, status, value) =>
  response.writeHead(status, { 'content-type': 'application/json' }).end(JSON.stringify(value));
const described = (id) => {
  const item = graph.items.get(id);
  return {
    id,
    name: item.name,
    cTag: `c:${id},${item.version}`,
    eTag: `e:${id},${item.version}`,
    webUrl: `https://onedrive.test/${id}`,
    parentReference: { driveId: DRIVE, id: item.parent },
    [item.folder ? 'folder' : 'file']: {},
  };
};
const write = (id, bytes) => {
  const item = graph.items.get(id);
  item.bytes = bytes;
  item.version = ++graph.next;
  return described(id);
};
const files = () => [...graph.items.values()].filter((item) => !item.folder);

before(async () => {
  microsoft = await fixture((request, body, response) => {
    const address = new URL(request.url, 'http://graph');
    const path = decodeURIComponent(address.pathname);
    if (path === '/auth') {
      const query = Object.fromEntries(address.searchParams);
      graph.authorizations.push(query);
      const back = new URL(query.redirect_uri);
      back.search = new URLSearchParams({ code: 'code-1', state: query.state }).toString();
      return response.writeHead(302, { location: back.toString() }).end();
    }
    if (path === '/token') {
      const form = Object.fromEntries(new URLSearchParams(body));
      // A public client: no secret, the PKCE verifier instead.
      if (form.client_secret || !form.code_verifier) return answer(response, 401, {});
      const token = `access-${++graph.next}`;
      graph.tokens.add(token);
      return answer(response, 200, {
        access_token: token,
        refresh_token: 'refresh-1',
        expires_in: 3600,
        token_type: 'Bearer',
      });
    }
    // The bytes come from a signed address, asked without a token.
    const [, download] = /^\/download\/([^/]+)$/.exec(path) ?? [];
    if (download) {
      graph.asked.push(`DOWNLOAD ${request.headers.authorization ? 'with' : 'without'} token`);
      return response.writeHead(200).end(graph.items.get(download).bytes);
    }
    graph.asked.push(`${request.method} ${path}`);
    const token = (request.headers.authorization ?? '').replace(/^Bearer /, '');
    if (!graph.tokens.has(token))
      return answer(response, 401, { error: { code: 'InvalidAuthenticationToken' } });
    const [, share] = /^\/shares\/([^/]+)\/driveItem$/.exec(path) ?? [];
    if (share) {
      const id = graph.links.get(share);
      return id ? answer(response, 200, described(id)) : answer(response, 404, {});
    }
    const [, folder, name] =
      /^\/drives\/[^/]+\/items\/([^/:]+):\/([^/]+):\/content$/.exec(path) ?? [];
    if (folder) {
      if (files().some((item) => item.parent === folder && item.name === name))
        return answer(response, 409, { error: { code: 'nameAlreadyExists' } });
      const id = `01NEW${++graph.next}`;
      graph.items.set(id, { name, parent: folder, folder: false, bytes: '', version: 0 });
      return answer(response, 201, write(id, body));
    }
    const [, id, part] =
      /^\/drives\/[^/]+\/items\/([^/]+)(\/content|\/children)?$/.exec(path) ?? [];
    if (!graph.items.has(id)) return answer(response, 404, { error: { code: 'itemNotFound' } });
    if (part === '/children') {
      const value = [...graph.items.keys()]
        .filter((each) => graph.items.get(each).parent === id)
        .map(described);
      return answer(response, 200, { value });
    }
    if (part === '/content' && request.method === 'PUT') {
      if (request.headers['if-match'] !== described(id).eTag)
        return answer(response, 412, { error: { code: 'resourceModified' } });
      return answer(response, 200, write(id, body));
    }
    if (part === '/content')
      return response.writeHead(302, { location: `${microsoft.url}/download/${id}` }).end();
    return answer(response, 200, described(id));
  });
  const environment = { NEXO_MICROSOFT_API_URL: microsoft.url };
  [ana, ben] = await Promise.all([startServer(environment), startServer(environment)]);
});
after(async () => {
  await ana?.stop();
  await ben?.stop();
  await microsoft?.close();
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

/** Runs an operation; when OneDrive asks to sign in, signs in in the browser played here. */
async function signedIn(server, operation, payload) {
  const tried = await server.api('POST', `/execute/${operation}`, {
    workspace: 'local',
    ...payload,
  });
  if (tried.status === 200) return tried.body;
  assert.equal(tried.body.code, 'signin', JSON.stringify(tried.body));
  const started = await server.execute('shared.signin', {
    onedrive: payload.onedrive,
    client: CLIENT,
    openBrowser: false,
  });
  assert.equal(started.systemBrowser, true);
  assert.equal(started.provider, 'onedrive');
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

test('a collection shared in a folder of OneDrive is kept in step through Graph', async () => {
  await save(ana, collection('c1', 'Shop', [request('r1', '/orders')]));
  const shared = await signedIn(ana, 'shared.share', {
    collection: 'c1',
    onedrive: LINK,
    client: CLIENT,
  });
  assert.match(shared.key, /^nexo-team-key-[0-9a-f]{64}$/);
  // The own client of the directory signs in with PKCE, on a loopback port, for the files.
  const [asked] = graph.authorizations;
  assert.equal(asked.client_id, CLIENT.id);
  assert.equal(asked.scope, 'https://graph.microsoft.com/Files.ReadWrite.All offline_access');
  assert.equal(asked.code_challenge_method, 'S256');
  assert.equal(asked.prompt, 'select_account');
  assert.match(asked.redirect_uri, /^http:\/\/localhost:\d+\/$/);
  const [file] = files();
  assert.equal(file.name, 'Shop.nexo-collection');
  assert.equal(file.parent, FOLDER);
  for (const secret of ['/orders', shared.key]) assert.ok(!file.bytes.includes(secret));
  const links = JSON.stringify((await ana.execute('shared.status', {})).links);
  assert.ok(!links.includes('access-'), links);

  // Ben brings in the folder, with the key; the bytes come without his token.
  const linked = await signedIn(ben, 'shared.link', {
    onedrive: LINK,
    client: CLIENT,
    key: shared.key,
  });
  assert.equal(linked.collections.length, 1);
  assert.ok(graph.asked.includes('DOWNLOAD without token'));
  assert.ok(!graph.asked.includes('DOWNLOAD with token'));
  const bens = await read(ben, linked.collection);
  assert.equal(bens.value.item[0].request.url, '/orders');
  bens.value.item.push(request('r2', '/customers'));
  await save(ben, bens);

  // Ana's look every few seconds leaves OneDrive alone; Reload brings the change.
  const quiet = graph.asked.length;
  assert.deepEqual((await ana.execute('shared.poll', {})).changed, []);
  assert.equal(graph.asked.length, quiet);
  await ana.execute('shared.sync', { collection: 'c1' });
  assert.deepEqual(
    (await read(ana, 'c1')).value.item.map((item) => item.id),
    ['r1', 'r2'],
  );

  // Ana writes; Ben's save from the version before is refused by the eTag and joins both.
  const anas = await read(ana, 'c1');
  anas.value.item[0].request.url = '/orders?by=ana';
  await save(ana, anas);
  const mine = await read(ben, linked.collection);
  mine.value.item[1].request.url = '/customers?by=ben';
  await save(ben, mine);
  await ben.execute('shared.poll', { opening: true });
  await ana.execute('shared.sync', { collection: 'c1' });
  assert.deepEqual(
    (await read(ana, 'c1')).value.item.map((item) => item.request.url),
    ['/orders?by=ana', '/customers?by=ben'],
  );

  // A collection Ana adds to the folder comes to Ben when his workspace opens.
  await save(ana, collection('c2', 'Billing', [request('b1', '/invoices')]));
  await ana.execute('shared.share', {
    collection: 'c2',
    onedrive: LINK,
    client: CLIENT,
    encrypt: false,
  });
  const opened = await ben.execute('shared.poll', { opening: true });
  const names = opened.links.map((link) => link.name).sort();
  assert.deepEqual(names, ['Billing', 'Shop']);

  // Another collection with the name of a file already in the folder is not written over it.
  await save(ana, collection('c3', 'Shop', [request('s1', '/other')]));
  const taken = await ana.api('POST', '/execute/shared.share', {
    workspace: 'local',
    collection: 'c3',
    onedrive: LINK,
    client: CLIENT,
  });
  assert.equal(
    taken.body.template,
    'A shared collection is already there: bring it in with Import → From a shared location',
  );
  assert.equal(files().filter((item) => item.name === 'Shop.nexo-collection').length, 1);
});
