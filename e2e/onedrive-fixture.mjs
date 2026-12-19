// A OneDrive for the end-to-end tests (C-02): the sign-in, the tokens and the calls of
// Microsoft Graph a shared collection makes, on loopback. nexo-server reaches it through
// `NEXO_MICROSOFT_API_URL`, which only the tests set.
import http from 'node:http';

export const ONEDRIVE_FOLDER = 'https://1drv.ms/f/s!AmE2eFolder';
const FOLDER = '01E2EFOLDER';

/** Starts it; `items` holds each file of the folder, and a teammate may write one. */
export async function fakeOneDrive() {
  const items = new Map();
  const tokens = new Set();
  const share = `u!${Buffer.from(ONEDRIVE_FOLDER).toString('base64url')}`;
  let next = 0;
  let base = '';
  const json = (response, status, value) =>
    response.writeHead(status, { 'content-type': 'application/json' }).end(JSON.stringify(value));
  const described = (id) => {
    const item = items.get(id);
    return {
      id,
      name: item?.name ?? 'Team',
      cTag: `c:${id},${item?.version ?? 0}`,
      eTag: `e:${id},${item?.version ?? 0}`,
      webUrl: `https://onedrive.test/${id}`,
      parentReference: { driveId: 'b!e2e', id: item?.parent ?? '' },
      [item ? 'file' : 'folder']: {},
    };
  };
  const write = (id, body) => {
    const item = items.get(id);
    item.body = body;
    item.version = ++next;
    return described(id);
  };
  const server = http.createServer((request, response) => {
    let body = '';
    request.on('data', (chunk) => (body += chunk));
    request.on('end', () => {
      const address = new URL(request.url, 'http://graph');
      const path = decodeURIComponent(address.pathname);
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
      const [, download] = /^\/download\/([^/]+)$/.exec(path) ?? [];
      if (download) return response.writeHead(200).end(items.get(download).body);
      if (!tokens.has((request.headers.authorization ?? '').replace(/^Bearer /, '')))
        return json(response, 401, { error: { code: 'InvalidAuthenticationToken' } });
      if (path === `/shares/${share}/driveItem`) return json(response, 200, described(FOLDER));
      const [, folder, name] =
        /^\/drives\/[^/]+\/items\/([^/:]+):\/([^/]+):\/content$/.exec(path) ?? [];
      if (folder) {
        const id = `01E2E${++next}`;
        items.set(id, { name, parent: folder, body: '', version: 0 });
        return json(response, 201, write(id, body));
      }
      const [, id, part] =
        /^\/drives\/[^/]+\/items\/([^/]+)(\/content|\/children)?$/.exec(path) ?? [];
      if (part === '/children')
        return json(response, 200, {
          value: [...items.keys()].filter((each) => items.get(each).parent === id).map(described),
        });
      if (id !== FOLDER && !items.has(id)) return json(response, 404, {});
      if (part === '/content' && request.method === 'PUT') {
        if (request.headers['if-match'] !== described(id).eTag) return json(response, 412, {});
        return json(response, 200, write(id, body));
      }
      if (part === '/content')
        return response.writeHead(302, { location: `${base}/download/${id}` }).end();
      return json(response, 200, described(id));
    });
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  base = `http://127.0.0.1:${server.address().port}`;
  return {
    server,
    url: base,
    items,
    /** A teammate's Nexo writes the file `id`. */
    write,
  };
}
