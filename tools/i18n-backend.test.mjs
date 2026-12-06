import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  catalogKey,
  decodeString,
  messagesOf,
  placeholders,
  withoutComments,
  withoutTests,
} from './i18n-backend.mjs';

test('a template becomes its catalog key', () => {
  assert.equal(
    catalogKey('The {module} module is not installed'),
    'The {{module}} module is not installed',
  );
  assert.equal(catalogKey('Use {{"$match": 1}} on {name}'), 'Use {"$match": 1} on {{name}}');
  assert.deepEqual(placeholders('{a} and {b}, {a} again, {{not}}'), ['a', 'b']);
});

test('Rust strings are read as Rust writes them', () => {
  assert.equal(decodeString('"a \\"b\\" \\u{b5}s\\n"'), 'a "b" µs\n');
  assert.equal(decodeString('"one \\\n        two"'), 'one two');
  assert.equal(decodeString('r#"raw "text""#'), 'raw "text"');
});

test('comments and test code are not messages', () => {
  const code = [
    '/// text!("In a doc comment")',
    'let url = "https://x"; // text!("After code")',
    '/* text!("In a block") */',
    'fn real() { text!("Kept {name}", name) }',
    '#[cfg(test)]',
    'mod tests { fn t() { text!("A test") } }',
    '#[cfg(test)]',
    'mod more;',
  ].join('\n');
  const kept = withoutTests(withoutComments(code));
  assert.ok(kept.includes('https://x'));
  assert.ok(!kept.includes('In a doc comment') && !kept.includes('A test'));
  const { found, problems } = messagesOf(code, 'x.rs');
  assert.deepEqual(found, [{ template: 'Kept {name}', params: ['name'], where: 'x.rs:4' }]);
  assert.deepEqual(problems, []);
});

test('every call, multi-line or qualified, is found with the values it names', () => {
  const code = `
    nexo_driver_sdk::text!(
        "Cannot connect to {host}:{port}: {error}",
        host,
        port = address.port(),
        error = format!("{:?}", error),
    );
    crate::text!("{{literal}} braces");
    text!($template); // inside a macro of its own
  `;
  const { found } = messagesOf(code, 'y.rs');
  assert.deepEqual(
    found.map(({ template, params }) => [template, params]),
    [
      ['Cannot connect to {host}:{port}: {error}', ['host', 'port', 'error']],
      ['{{literal}} braces', []],
    ],
  );
});

test("Nexo's own words cannot skip translation through Text::verbatim", () => {
  const code = `
    Text::verbatim("Nexo wrote this");
    Text::verbatim(format!("Nexo wrote {this}"));
    Text::verbatim(format!("{a}: {b}"));
    Text::verbatim(error.to_string());
    text!(message);
  `;
  const { problems } = messagesOf(code, 'z.rs');
  assert.deepEqual(problems, [
    'z.rs:6: text! takes its template as a string literal',
    "z.rs:2: Nexo's own words go through text!, not Text::verbatim",
    "z.rs:3: Nexo's own words go through text!, not Text::verbatim",
  ]);
});
