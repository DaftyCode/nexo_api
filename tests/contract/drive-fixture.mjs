// A Google Drive played here for the contract tests of the collections shared there (C-02):
// its API, its sign-in and its tokens, files with their revisions in folders, those its
// listing leaves out (as Drive does with Nexo's own client), and what it was asked. Two Nexo
// are signed in with the person's own client: the builds of the tests carry no client of
// Nexo's.
import assert from 'node:assert/strict';
import { fixture, startServer } from './server.mjs';

export const FOLDER = '138LlbKjus1nS5Yw2pgRG3av5XHhwXq7l';
export const LINK = `https://drive.google.com/drive/folders/${FOLDER}?usp=sharing`;
export const CLIENT = {
  id: 'own.apps.googleusercontent.com',
  secretName: 'Google Drive client secret',
};

export const head = (file) => file.revisions.at(-1);
const answer = (response, status, value) =>
  response.writeHead(status, { 'content-type': 'application/json' }).end(JSON.stringify(value));

/** The two parts of an upload of a new file: its name and folder, then its bytes. */
function parts(request, body) {
  const boundary = /boundary=([^;]+)/.exec(request.headers['content-type'])[1];
  const [, metadata, bytes] = body.split(`--${boundary}`);
  const content = (part) => part.slice(part.indexOf('\r\n\r\n') + 4, part.lastIndexOf('\r\n'));
  return [JSON.parse(content(metadata)), content(bytes)];
}

/**
 * Starts Drive and two Nexo that reach it, each with the secret of the own client in its
 * vault: Drive's files, those its listing leaves out, the tokens it gave, what it was asked
 * and the sign-ins it saw; `put` adds a file a teammate wrote.
 */
export async function startDrive() {
  const drive = {
    files: new Map(),
    unlisted: new Set(),
    tokens: new Set(),
    asked: [],
    authorizations: [],
    next: 0,
  };
  const revise = (file, body) => {
    file.revisions.push({ id: `rev-${++drive.next}`, body });
    return { id: file.id, headRevisionId: head(file).id };
  };
  drive.put = (name, parent, body) => {
    const file = { id: `file-${++drive.next}xxxxxxxx`, name, parent, revisions: [] };
    drive.files.set(file.id, file);
    revise(file, body);
    return file;
  };
  const google = await fixture((request, body, response) => {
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
      parents: [file.parent],
    });
  });
  const environment = { NEXO_GOOGLE_API_URL: google.url };
  const [ana, ben] = await Promise.all([startServer(environment), startServer(environment)]);
  for (const server of [ana, ben])
    await server.api('PUT', `/secrets/${encodeURIComponent(CLIENT.secretName)}`, {
      value: 'GOCSPX-own',
    });
  const stop = async () => {
    await ana.stop();
    await ben.stop();
    await google.close();
  };
  return { drive, ana, ben, stop };
}

/** Runs an operation; when Drive asks to sign in, signs in in the browser played here. */
export async function signedIn(server, operation, payload) {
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
