/**
 * A message of the backend or of a driver: its English text and, when Nexo wrote it, the
 * template it was written from (`The {module} module is not installed`) with the values that
 * fill it. The template is the message's key in the catalogs, with `{name}` written
 * `{{name}}`. What a server said comes without a template and is shown as it came.
 */
export interface Message {
  text: string;
  template?: string;
  /** A value is text, or a message of its own (translated too). */
  params?: Record<string, string | Message>;
}

/** A key of the active language with its values, or `undefined` when the catalog lacks it. */
export type Lookup = (key: string, params: Record<string, string>) => string | undefined;

/** The catalog key of a template: `{name}` becomes `{{name}}`; `{{` and `}}` are braces. */
export function catalogKey(template: string): string {
  return template
    .split(/(\{\{|\}\})/)
    .map((part) =>
      part === '{{' ? '{' : part === '}}' ? '}' : part.replace(/\{([a-z_][a-z0-9_]*)\}/g, '{{$1}}'),
    )
    .join('');
}

/** A message as answers carry it, `{text, template, params}`, or plain text; else none. */
export function readMessage(value: unknown): Message | undefined {
  if (typeof value === 'string') return { text: value };
  if (!value || typeof value !== 'object') return undefined;
  const { text, template, params } = value as Record<string, unknown>;
  if (typeof text !== 'string') return undefined;
  const message: Message = { text };
  if (typeof template === 'string') message.template = template;
  if (params && typeof params === 'object') {
    message.params = {};
    for (const [name, each] of Object.entries(params as Record<string, unknown>)) {
      const nested = typeof each === 'object' ? readMessage(each) : undefined;
      message.params[name] = nested ?? String(each);
    }
  }
  return message;
}

/**
 * The message in the active language. Its template, with its values (themselves translated
 * when they are messages), or, for text without one, the catalog entry of that very text;
 * the English text when the catalogs lack either.
 */
export function sayMessage(message: Message, lookup: Lookup): string {
  if (!message.template) return lookup(message.text, {}) ?? message.text;
  const params: Record<string, string> = {};
  for (const [name, value] of Object.entries(message.params ?? {}))
    params[name] = typeof value === 'string' ? value : sayMessage(value, lookup);
  return lookup(catalogKey(message.template), params) ?? message.text;
}

/**
 * The message of Nexo an event of a connection carries: its data said as a message
 * (`dataText`), or a failure of a change stream (`{message, messageText}`).
 */
export function eventMessage(event: { data: unknown; dataText?: unknown }): Message | undefined {
  const data = event.data as { messageText?: unknown } | null;
  return readMessage(event.dataText) ?? readMessage(data?.messageText);
}

/** What an event of a connection shows: its message, or its data as JSON text. */
export function eventShown(event: { data: unknown; dataText?: unknown }): Message | string {
  const { data } = event;
  return eventMessage(event) ?? (typeof data === 'string' ? data : JSON.stringify(data, null, 2));
}
