// Contract tests for the messages Nexo writes (T-01): an error comes with its stable code,
// its English text (for the CLI, the logs and MCP clients) and the template and values the
// interface says it from in the person's language; a message inside an answer brings the
// same next to its English text.
import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { startServer } from './server.mjs';

let server;
before(async () => {
  server = await startServer({ NEXO_EGRESS: 'deny-private' });
});
after(async () => {
  await server?.stop();
});

test('an error with data comes with its code, its template and its values', async () => {
  const { status, body } = await server.api('POST', '/execute/mock.start', {
    workspace: 'local',
    examples: [{ path: '/x', status: 1000 }],
  });
  assert.equal(status, 400);
  assert.deepEqual(body, {
    error: 'Example 1: status must be an integer between 100 and 599',
    code: 'validation',
    template: '{position}: status must be an integer between 100 and 599',
    // A message inside a message is translated too.
    params: {
      position: { text: 'Example 1', template: 'Example {number}', params: { number: '1' } },
    },
  });
});

test('a fixed message and a missing resource bring their template too', async () => {
  const unknown = await server.api('POST', '/execute/no.such.operation', { workspace: 'local' });
  assert.equal(unknown.status, 400);
  assert.deepEqual(unknown.body, {
    error: 'Unknown execution operation',
    code: 'validation',
    template: 'Unknown execution operation',
  });
  const missing = await server.api('GET', '/documents/not-there');
  assert.equal(missing.status, 404);
  assert.equal(missing.body.code, 'not_found');
  assert.equal(missing.body.template, 'Resource not found');
});

test('a message inside an answer brings the form the interface translates', async () => {
  const blocked = await server.execute('request', { request: { url: 'http://127.0.0.1:9/' } });
  assert.equal(blocked.status, 0);
  assert.match(blocked.error, /blocked by the egress policy/);
  assert.equal(
    blocked.errorText.template,
    'Destination {host} ({address}) is blocked by the egress policy',
  );
  assert.equal(blocked.errorText.params.host, '127.0.0.1');
  assert.equal(blocked.errorText.text, blocked.error);
});
