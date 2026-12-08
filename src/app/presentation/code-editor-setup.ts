import { Signal, effect, inject, untracked } from '@angular/core';
import {
  CompletionContext,
  autocompletion,
  closeBrackets,
  closeBracketsKeymap,
  completionKeymap,
} from '@codemirror/autocomplete';
import { defaultKeymap, history, historyKeymap } from '@codemirror/commands';
import {
  HighlightStyle,
  bracketMatching,
  indentOnInput,
  syntaxHighlighting,
} from '@codemirror/language';
import { lintKeymap } from '@codemirror/lint';
import { highlightSelectionMatches, searchKeymap } from '@codemirror/search';
import { Compartment, EditorState, Extension } from '@codemirror/state';
import {
  EditorView,
  drawSelection,
  highlightActiveLine,
  keymap,
  lineNumbers,
  placeholder,
} from '@codemirror/view';
import { tags } from '@lezer/highlight';
import { CodeScheme } from './code-scheme';

/** Colours of the code editors, from the theme's syntax tokens. */
export const highlight = HighlightStyle.define([
  { tag: tags.keyword, color: 'var(--nexo-color-syntax-keyword)' },
  { tag: [tags.propertyName, tags.attributeName], color: 'var(--nexo-color-code-text)' },
  {
    tag: [tags.variableName, tags.special(tags.variableName)],
    color: 'var(--nexo-color-syntax-variable)',
  },
  { tag: [tags.typeName, tags.className, tags.tagName], color: 'var(--nexo-color-syntax-type)' },
  { tag: [tags.string, tags.special(tags.string)], color: 'var(--nexo-color-syntax-string)' },
  { tag: [tags.number, tags.bool, tags.null, tags.atom], color: 'var(--nexo-color-syntax-number)' },
  { tag: tags.comment, color: 'var(--nexo-color-syntax-comment)', fontStyle: 'italic' },
  { tag: tags.punctuation, color: 'var(--nexo-color-syntax-comment)' },
]);

/** A line of code inside something that already frames it, such as a statement's condition. */
const lineTheme = EditorView.theme({
  '&': { border: 'none', background: 'transparent', fontSize: 'var(--nexo-font-size-md)' },
  '&.cm-focused': { outline: 'none' },
  '.cm-content': { padding: 'var(--nexo-space-1) 0' },
  '.cm-activeLine': { background: 'transparent' },
});

const fillTheme = EditorView.theme({
  '&': { border: 'none', fontSize: 'var(--nexo-font-size-sm)' },
});

/** The look of the code editors, as the `.code-editor` text areas had. */
const themeSpec = {
  '&': {
    background: 'var(--nexo-color-code-bg)',
    color: 'var(--nexo-color-code-text)',
    border: 'var(--nexo-border-width) solid var(--nexo-color-border)',
    borderRadius: 'var(--nexo-radius-md)',
    fontSize: 'var(--nexo-font-size-xs)',
    height: '100%',
  },
  '&.cm-focused': {
    outline: 'var(--nexo-focus-ring-width) solid var(--nexo-color-focus-ring)',
    outlineOffset: 'calc(-1 * var(--nexo-border-width))',
  },
  '.cm-scroller': {
    fontFamily: 'var(--nexo-font-mono)',
    lineHeight: 'var(--nexo-line-height-loose)',
    overflow: 'auto',
  },
  '.cm-content': { caretColor: 'var(--nexo-color-code-text)', padding: 'var(--nexo-space-5) 0' },
  '.cm-gutters': {
    background: 'var(--nexo-color-code-bg)',
    color: 'var(--nexo-color-syntax-comment)',
    border: 'none',
  },
  '.cm-foldGutter span': {
    display: 'inline-grid',
    placeItems: 'center',
    minWidth: 'var(--nexo-size-10)',
    padding: '0',
  },
  '.cm-foldGutter span:hover': { color: 'var(--nexo-color-code-text)' },
  '.cm-foldPlaceholder': {
    backgroundColor:
      'color-mix(in srgb, var(--nexo-color-code-text) 10%, var(--nexo-color-code-bg))',
    color: 'var(--nexo-color-code-text)',
    border: 'var(--nexo-border-width) solid var(--nexo-color-syntax-comment)',
    borderRadius: 'var(--nexo-radius-sm)',
    margin: '0 var(--nexo-space-1)',
    padding: '0 var(--nexo-space-2)',
  },
  '.cm-activeLine, .cm-activeLineGutter': { background: 'var(--nexo-color-hover)' },
  '.cm-placeholder': { color: 'var(--nexo-color-syntax-comment)' },
  '.cm-selectionMatch': {
    background: 'color-mix(in srgb, var(--nexo-color-highlight) 8%, transparent)',
  },
  '.cm-searchMatch': {
    background: 'color-mix(in srgb, var(--nexo-color-warning) 25%, transparent)',
    outline:
      'var(--nexo-border-width) solid color-mix(in srgb, var(--nexo-color-warning) 50%, transparent)',
  },
  '.cm-panels': { background: 'var(--nexo-color-surface)', color: 'var(--nexo-color-text)' },
  '.cm-panel.cm-search input, .cm-panel.cm-search button': {
    fontSize: 'var(--nexo-font-size-xs)',
  },
  '.cm-tooltip': {
    background: 'var(--nexo-color-surface)',
    color: 'var(--nexo-color-text)',
    border: 'var(--nexo-border-width) solid var(--nexo-color-border)',
  },
  '.cm-tooltip-autocomplete > ul > li[aria-selected]': {
    background: 'color-mix(in srgb, var(--nexo-color-accent) 35%, transparent)',
    color: 'var(--nexo-color-text)',
  },
  '.cm-completionDetail': {
    color: 'var(--nexo-color-text-muted)',
    fontStyle: 'normal',
    marginLeft: '1em',
  },
  // On the accent of the chosen option muted text is too faint on light templates.
  '.cm-tooltip-autocomplete > ul > li[aria-selected] .cm-completionDetail': {
    color: 'inherit',
  },
  '.cm-completionInfo': { maxWidth: '320px', padding: 'var(--nexo-space-3) var(--nexo-space-4)' },
};
/**
 * The same look on a dark or a light template: CodeMirror draws the selection, the cursor and its
 * own panels for one or the other.
 */
const themes = {
  dark: EditorView.theme(themeSpec, { dark: true }),
  light: EditorView.theme(themeSpec, { dark: false }),
};
const scheme = new Compartment();
const schemeTheme = (dark: boolean) => (dark ? themes.dark : themes.light);
/** The look of the code editors, dark or light, for an editor built without `baseExtensions`. */
export const codeScheme = (dark: boolean): Extension => scheme.of(schemeTheme(dark));

/**
 * Keeps an editor dark or light as the template asks, also when the person changes template
 * with the editor open. Call it from an injection context; it gives the answer for creating it.
 */
export function followCodeScheme(view: () => EditorView | undefined): Signal<boolean> {
  const dark = inject(CodeScheme).dark;
  effect(() => {
    const theme = schemeTheme(dark());
    untracked(() => view()?.dispatch({ effects: scheme.reconfigure(theme) }));
  });
  return dark;
}

/**
 * What every code editor has: line numbers, undo, search (Ctrl+F), brackets, colours, a name
 * for screen readers, and the text sent back on each change. Tab is not taken: it still
 * moves the focus out of the editor.
 */
export function baseExtensions(options: {
  label: string;
  placeholder: string;
  changed: (text: string) => void;
  /** Without line numbers nor frame: a line of code inside something that frames it. */
  line?: boolean;
  /** Wrap long lines in an editor that fills its panel. */
  fill?: boolean;
  /** Dark (the default) or light, from `followCodeScheme`. */
  dark?: boolean;
}): Extension[] {
  return [
    ...(options.line ? [lineTheme] : [lineNumbers()]),
    ...(options.fill ? [fillTheme, EditorView.lineWrapping] : []),
    history(),
    drawSelection(),
    indentOnInput(),
    bracketMatching(),
    closeBrackets(),
    highlightActiveLine(),
    highlightSelectionMatches(),
    autocompletion({ activateOnTyping: true }),
    keymap.of([
      ...closeBracketsKeymap,
      ...defaultKeymap,
      ...searchKeymap,
      ...historyKeymap,
      ...completionKeymap,
      ...lintKeymap,
    ]),
    syntaxHighlighting(highlight, { fallback: true }),
    placeholder(options.placeholder),
    // Focusable by name for assistive technology, which then may scroll it with the keyboard;
    // the editing area already was a tab stop, so this adds none.
    EditorView.contentAttributes.of({
      'aria-label': options.label,
      spellcheck: 'false',
      tabindex: '0',
    }),
    EditorView.updateListener.of((update) => {
      if (update.docChanged) options.changed(update.state.doc.toString());
    }),
    scheme.of(schemeTheme(options.dark ?? true)),
  ];
}

/** A read-only editor still selects and copies, but takes no typing. */
export function readOnly(value: boolean): Extension {
  return [EditorState.readOnly.of(value), EditorView.editable.of(!value)];
}

/** The start and end of a line (from 1), clamped to the document. */
export function lineSpan(view: EditorView, line: number) {
  const number = Math.min(Math.max(line, 1), view.state.doc.lines);
  const found = view.state.doc.line(number);
  return { from: found.from, to: found.to };
}

/**
 * Suggests `words` (field names, with their dots) while one is typed, besides what the
 * language suggests.
 */
export function wordCompletions(words: readonly string[]): Extension {
  if (!words.length) return [];
  const options = words.map((label) => ({ label, type: 'property' }));
  // One source per list: CodeMirror tells sources apart by identity, and a new one each time
  // it asks would keep the completion pending.
  const source = (context: CompletionContext) => {
    const word = context.matchBefore(/[\w$.]+/);
    if (!word || (word.from === word.to && !context.explicit)) return null;
    return { from: word.from, options, validFor: /^[\w$.]*$/ };
  };
  return EditorState.languageData.of(() => [{ autocomplete: source }]);
}
