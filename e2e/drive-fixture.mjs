// A Google Drive for the end-to-end tests (C-02): the sign-in, the tokens and the calls of the
// Drive API a shared collection makes, on loopback. nexo-server reaches it through
// `NEXO_GOOGLE_API_URL`, which only the tests set.
import http from 'node:http';

/** Starts it; `files` holds each file with its revisions, and a teammate may add one. */
export async function fakeDrive() {
  const files = new Map();
  const tokens = new Set();
  let next = 0;
  const head = (file) => file.revisions.at(-1);
  const revise = (file, body) => {
    file.revisions.push({ id: `rev-${++next}`, body });
    return { id: file.id, headRevisionId: head(file).id };
  };
  const json = (response, status, value) =>
    response.writeHead(status, { 'content-type': 'application/json' }).end(JSON.stringify(value));
  const server = http.createServer((request, response) => {
    let body = '';
    request.on('data', (chunk) => (body += chunk));
    request.on('end', () => {
      const address = new URL(request.url, 'http://drive');
      const path = address.pathname;
      if (path === '/auth') {
        const back = new URL(address.searchParams.get('redirect_uri'));
        back.search = new URLSearchParams({
          code: 'code-1',
          state: address.searchParams.get('state'),
        }).toString();
        return response.writeHead(302, { location: back.toString() }).end();
      }
      if (path === '/token') {
        const token = `access-${++next}`;
        tokens.add(token);
        return json(response, 200, { access_token: token, refresh_token: 'r', expires_in: 3600 });
      }
      if (!tokens.has((request.headers.authorization ?? '').replace(/^Bearer /, '')))
        return json(response, 401, { error: { code: 401 } });
      if (path === '/drive/v3/files' && request.method === 'GET') {
        const query = address.searchParams.get('q');
        const folder = /'([^']+)' in parents/.exec(query)[1];
        const named = /name = '([^']+)'/.exec(query)?.[1];
        const listed = [...files.values()]
          .filter((file) => file.parent === folder && (!named || file.name === named))
          .map((file) => ({ id: file.id, name: file.name, headRevisionId: head(file).id }));
        return json(response, 200, { files: listed });
      }
      if (path === '/upload/drive/v3/files' && request.method === 'POST') {
        const boundary = /boundary=([^;]+)/.exec(request.headers['content-type'])[1];
        const [, metadata, bytes] = body
          .split(`--${boundary}`)
          .map((part) => part.slice(part.indexOf('\r\n\r\n') + 4, part.lastIndexOf('\r\n')));
        const { name, parents } = JSON.parse(metadata);
        const file = { id: `file-${++next}-drive`, name, parent: parents[0], revisions: [] };
        files.set(file.id, file);
        return json(response, 200, revise(file, bytes));
      }
      const [, upload, id, revisions, revision] =
        /^(\/upload)?\/drive\/v3\/files\/([^/]+)(\/revisions)?(?:\/([^/]+))?$/.exec(path) ?? [];
      const file = files.get(id);
      if (!file) return json(response, 404, { error: { code: 404 } });
      if (upload) return json(response, 200, revise(file, body));
      if (revisions && !revision)
        return json(response, 200, { revisions: file.revisions.map((each) => ({ id: each.id })) });
      if (address.searchParams.get('alt') === 'media') {
        const found = revision ? file.revisions.find((each) => each.id === revision) : head(file);
        return response.writeHead(200).end(found.body);
      }
      return json(response, 200, { id: file.id, headRevisionId: head(file).id, trashed: false });
    });
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  return {
    server,
    url: `http://127.0.0.1:${server.address().port}`,
    files,
    /** A teammate's Nexo writes a new revision of `file`. */
    write: (file, body) => revise(file, body),
  };
}
