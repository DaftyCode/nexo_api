// The messages the backend and the drivers write for people: every `text!` template in the
// Rust code outside tests, with the values it names. `check-i18n.mjs` requires each one in
// every catalog, under its key (`{name}` written `{{name}}`), so no message reaches the
// interface in English only.
import { readdir, readFile } from 'node:fs/promises';

/** Rust source with comments blanked out; strings and their positions stay as they are. */
export function withoutComments(source) {
  let out = '';
  let i = 0;
  while (i < source.length) {
    const rest = source.slice(i);
    const raw = /^r(#*)"/.exec(rest);
    if (raw) {
      const end = source.indexOf(`"${raw[1]}`, i + raw[0].length);
      const stop = end < 0 ? source.length : end + 1 + raw[1].length;
      out += source.slice(i, stop);
      i = stop;
    } else if (source[i] === '"') {
      let j = i + 1;
      while (j < source.length && source[j] !== '"') j += source[j] === '\\' ? 2 : 1;
      out += source.slice(i, j + 1);
      i = j + 1;
    } else if (/^'(?:[^'\\\n]|\\[^\n]+?)'/.test(rest)) {
      const literal = /^'(?:[^'\\\n]|\\[^\n]+?)'/.exec(rest)[0];
      out += literal;
      i += literal.length;
    } else if (rest.startsWith('//')) {
      const end = source.indexOf('\n', i);
      const stop = end < 0 ? source.length : end;
      out += ' '.repeat(stop - i);
      i = stop;
    } else if (rest.startsWith('/*')) {
      const end = source.indexOf('*/', i + 2);
      const stop = end < 0 ? source.length : end + 2;
      out += source.slice(i, stop).replace(/[^\n]/g, ' ');
      i = stop;
    } else {
      out += source[i];
      i += 1;
    }
  }
  return out;
}

/** The index just past the bracket that closes the one at `open`, strings skipped. */
function closing(code, open) {
  let depth = 0;
  for (let i = open; i < code.length; i += 1) {
    const c = code[i];
    if (c === '"') {
      i += 1;
      while (i < code.length && code[i] !== '"') i += code[i] === '\\' ? 2 : 1;
    } else if ('([{'.includes(c)) depth += 1;
    else if (')]}'.includes(c)) {
      depth -= 1;
      if (depth === 0) return i + 1;
    }
  }
  return code.length;
}

/** The code with its `#[cfg(test)]` items (a test module, a test helper) blanked out. */
export function withoutTests(code) {
  let out = code;
  for (;;) {
    const at = out.indexOf('#[cfg(test)]');
    if (at < 0) return out;
    const brace = out.indexOf('{', at);
    const semicolon = out.indexOf(';', at);
    const end =
      semicolon >= 0 && (brace < 0 || semicolon < brace) ? semicolon + 1 : closing(out, brace);
    out = out.slice(0, at) + out.slice(at, end).replace(/[^\n]/g, ' ') + out.slice(end);
  }
}

/** The value of a Rust string literal written in the code. */
export function decodeString(literal) {
  const raw = /^r(#*)"([\s\S]*)"\1$/.exec(literal);
  if (raw) return raw[2];
  return literal
    .slice(1, -1)
    .replace(/\\\r?\n\s*/g, '')
    .replace(/\\(u\{([0-9a-fA-F]+)\}|x([0-9a-fA-F]{2})|.)/g, (_, escape, unicode, hex) => {
      if (unicode) return String.fromCodePoint(parseInt(unicode, 16));
      if (hex) return String.fromCharCode(parseInt(hex, 16));
      return { n: '\n', t: '\t', r: '\r', 0: '\0' }[escape] ?? escape;
    });
}

/** The values a template names, in order, without repeats; `{{` and `}}` are braces. */
export function placeholders(template) {
  const names = [];
  for (const match of template.replace(/\{\{|\}\}/g, '').matchAll(/\{([^{}]*)\}/g))
    if (!names.includes(match[1])) names.push(match[1]);
  return names;
}

/** The catalog key of a template: `{name}` becomes `{{name}}`, `{{` and `}}` braces. */
export function catalogKey(template) {
  return template
    .split(/(\{\{|\}\})/)
    .map((part) =>
      part === '{{' ? '{' : part === '}}' ? '}' : part.replace(/\{([a-z_][a-z0-9_]*)\}/g, '{{$1}}'),
    )
    .join('');
}

/** Top-level arguments of a macro call, split at commas outside brackets and strings. */
function argumentsOf(inside) {
  const parts = [];
  let depth = 0;
  let current = '';
  for (let i = 0; i < inside.length; i += 1) {
    const c = inside[i];
    if (c === '"') {
      let j = i + 1;
      while (j < inside.length && inside[j] !== '"') j += inside[j] === '\\' ? 2 : 1;
      current += inside.slice(i, j + 1);
      i = j;
      continue;
    }
    if ('([{'.includes(c)) depth += 1;
    if (')]}'.includes(c)) depth -= 1;
    if (c === ',' && depth === 0) {
      parts.push(current.trim());
      current = '';
    } else current += c;
  }
  if (current.trim()) parts.push(current.trim());
  return parts;
}

/**
 * The `text!` calls of a Rust file outside tests, and the Nexo-written words that skip them:
 * a literal or `format!` passed to `Text::verbatim`.
 */
export function messagesOf(source, file) {
  const code = withoutTests(withoutComments(source));
  const found = [];
  const problems = [];
  const line = (index) => code.slice(0, index).split('\n').length;
  for (const match of code.matchAll(/(?<![\w])text!\(/g)) {
    const open = match.index + match[0].length - 1;
    const inside = code.slice(open + 1, closing(code, open) - 1);
    const [literal, ...rest] = argumentsOf(inside);
    if (!literal || /^[@$]/.test(literal)) continue;
    const where = `${file}:${line(match.index)}`;
    if (!/^r?#*"/.test(literal)) {
      problems.push(`${where}: text! takes its template as a string literal`);
      continue;
    }
    const template = decodeString(literal);
    const params = rest.map((each) => /^([A-Za-z_]\w*)/.exec(each)?.[1]);
    found.push({ template, params, where });
  }
  // Words written in the code (outside `{…}`) are Nexo's own: they go through text!.
  for (const match of code.matchAll(/verbatim\(\s*(?:format!\(\s*)?("(?:[^"\\]|\\.)*")/g))
    if (/[A-Za-z]{2,}/.test(decodeString(match[1]).replace(/\{[^{}]*\}/g, '')))
      problems.push(
        `${file}:${line(match.index)}: Nexo's own words go through text!, not Text::verbatim`,
      );
  return { found, problems };
}

/** Every message of the Rust code under `roots` (the backend, the drivers and the desktop app),
 * and what is wrong with any of them. */
export async function backendMessages(
  roots = ['backend/crates', 'backend/drivers', 'src-tauri/src'],
) {
  const messages = [];
  const problems = [];
  for (const root of roots) {
    const names = await readdir(root, { recursive: true });
    for (const name of names.map((each) => each.replaceAll('\\', '/'))) {
      // Tests and the fakes they share (`testing/`) write no message for people.
      if (!name.endsWith('.rs') || /(^|\/)(tests|testing)(\/|\.rs$)|_tests?\.rs$/.test(name))
        continue;
      const file = `${root}/${name}`;
      const result = messagesOf(await readFile(file, 'utf8'), file);
      messages.push(...result.found);
      problems.push(...result.problems);
    }
  }
  for (const { template, params, where } of messages) {
    const named = placeholders(template);
    for (const name of named)
      if (!/^[a-z_][a-z0-9_]*$/.test(name))
        problems.push(`${where}: {${name}} is not a value name (lowercase, digits and _)`);
    const missing = named.filter((name) => !params.includes(name));
    const unused = params.filter((name) => !named.includes(name));
    if (missing.length) problems.push(`${where}: no value for ${missing.map((n) => `{${n}}`)}`);
    if (unused.length) problems.push(`${where}: ${unused} is not in the template`);
  }
  return { messages, problems };
}
