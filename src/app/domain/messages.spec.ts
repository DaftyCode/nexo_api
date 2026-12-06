import {
  Lookup,
  Message,
  catalogKey,
  eventMessage,
  eventShown,
  readMessage,
  sayMessage,
} from './messages';

const spanish: Record<string, string> = {
  'The {{module}} module is not installed': 'El módulo {{module}} no está instalado',
  'Step {{step}} failed: {{inner}}': 'Falló el paso {{step}}: {{inner}}',
  'Choose a masking set': 'Elige un conjunto de enmascarado',
  'Use {"$match": …} on {{name}}': 'Usa {"$match": …} en {{name}}',
  Resource: 'Recurso',
};
const lookup: Lookup = (key, params) => {
  const found = spanish[key];
  return found?.replace(/\{\{(\w+)\}\}/g, (_, name: string) => params[name] ?? '');
};

describe('messages of the backend', () => {
  it('turns a template into its catalog key', () => {
    expect(catalogKey('The {module} module is not installed')).toBe(
      'The {{module}} module is not installed',
    );
    expect(catalogKey('Use {{"$match": …}} on {name}')).toBe('Use {"$match": …} on {{name}}');
    expect(catalogKey('no values')).toBe('no values');
  });

  it('reads a message from text or from its JSON form', () => {
    expect(readMessage('plain')).toEqual({ text: 'plain' });
    expect(readMessage(undefined)).toBeUndefined();
    expect(readMessage({ template: 'x' })).toBeUndefined();
    expect(
      readMessage({
        text: 'Step 2 failed: Choose a masking set',
        template: 'Step {step} failed: {inner}',
        params: {
          step: 2,
          inner: { text: 'Choose a masking set', template: 'Choose a masking set' },
        },
      }),
    ).toEqual({
      text: 'Step 2 failed: Choose a masking set',
      template: 'Step {step} failed: {inner}',
      params: {
        step: '2',
        inner: { text: 'Choose a masking set', template: 'Choose a masking set' },
      },
    });
    expect(readMessage({ text: 't', template: 't', params: { odd: null } })?.params).toEqual({
      odd: 'null',
    });
  });

  it('says a message in the active language, its values translated when they are messages', () => {
    const message: Message = {
      text: 'Step 2 failed: Choose a masking set',
      template: 'Step {step} failed: {inner}',
      params: {
        step: '2',
        inner: { text: 'Choose a masking set', template: 'Choose a masking set' },
      },
    };
    expect(sayMessage(message, lookup)).toBe('Falló el paso 2: Elige un conjunto de enmascarado');
    const module: Message = {
      text: 'The postgres module is not installed',
      template: 'The {module} module is not installed',
      params: { module: 'postgres' },
    };
    expect(sayMessage(module, lookup)).toBe('El módulo postgres no está instalado');
    const braces: Message = {
      text: 'Use {"$match": …} on a',
      template: 'Use {{"$match": …}} on {name}',
      params: { name: 'a' },
    };
    expect(sayMessage(braces, lookup)).toBe('Usa {"$match": …} en a');
  });

  it('keeps the English text when the catalogs lack the message', () => {
    expect(sayMessage({ text: 'New text', template: 'New text' }, lookup)).toBe('New text');
    expect(sayMessage({ text: 'ERROR: syntax error at "x"' }, lookup)).toBe(
      'ERROR: syntax error at "x"',
    );
    expect(sayMessage({ text: 'Resource' }, lookup)).toBe('Recurso');
  });

  it('finds the message an event of a connection carries, or shows its data', () => {
    const said = { text: 'Connected', template: 'Connected' };
    expect(eventMessage({ data: 'Connected', dataText: said })).toEqual(said);
    expect(eventMessage({ data: { message: 'Lost', messageText: { text: 'Lost' } } })).toEqual({
      text: 'Lost',
    });
    expect(eventMessage({ data: null })).toBeUndefined();
    expect(eventShown({ data: 'pong' })).toBe('pong');
    expect(eventShown({ data: { a: 1 } })).toBe(JSON.stringify({ a: 1 }, null, 2));
    expect(eventShown({ data: 'Connected', dataText: said })).toEqual(said);
  });
});
