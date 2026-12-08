import { json } from '@codemirror/lang-json';
import { HighlightStyle, syntaxHighlighting, syntaxTree } from '@codemirror/language';
import { RangeSetBuilder } from '@codemirror/state';
import { Decoration, EditorView, ViewPlugin, ViewUpdate } from '@codemirror/view';
import { tags } from '@lezer/highlight';

const highlight = HighlightStyle.define([
  { tag: tags.propertyName, class: 'cm-json-key' },
  { tag: tags.string, class: 'cm-json-string' },
  { tag: tags.number, class: 'cm-json-number' },
  { tag: tags.bool, class: 'cm-json-boolean' },
  { tag: tags.null, class: 'cm-json-null' },
  { tag: tags.separator, class: 'cm-json-separator' },
]);

const colors = EditorView.baseTheme({
  '.cm-json-key': { color: 'var(--nexo-color-json-key)' },
  '.cm-json-string': { color: 'var(--nexo-color-syntax-string)' },
  '.cm-json-number': { color: 'var(--nexo-color-json-number)' },
  '.cm-json-boolean': { color: 'var(--nexo-color-json-boolean)' },
  '.cm-json-null': { color: 'var(--nexo-color-json-null)' },
  '.cm-json-separator': { color: 'var(--nexo-color-syntax-comment)' },
  '.cm-json-bracket-1': { color: 'var(--nexo-color-json-bracket-1)' },
  '.cm-json-bracket-2': { color: 'var(--nexo-color-json-bracket-2)' },
  '.cm-json-bracket-3': { color: 'var(--nexo-color-json-bracket-3)' },
});

const bracketMarks = [1, 2, 3].map((level) =>
  Decoration.mark({ class: `cm-json-bracket-${level}` }),
);
const bracketNames = new Set(['{', '}', '[', ']']);

const container = (name: string) => name === 'Object' || name === 'Array';

function visibleBrackets(view: EditorView) {
  const marks = new RangeSetBuilder<Decoration>();
  const tree = syntaxTree(view.state);
  for (const { from, to } of view.visibleRanges) {
    let depth = -1;
    // The tree visits the enclosing objects and arrays even when they start offscreen.
    // Braces inside a quoted property or string are part of that token.
    tree.iterate({
      from,
      to,
      enter(node) {
        if (container(node.name)) depth++;
        if (depth >= 0 && bracketNames.has(node.name) && node.from >= from && node.to <= to) {
          marks.add(node.from, node.to, bracketMarks[depth % bracketMarks.length]);
        }
      },
      leave(node) {
        if (container(node.name)) depth--;
      },
    });
  }
  return marks.finish();
}

const brackets = ViewPlugin.fromClass(
  class {
    decorations;

    constructor(view: EditorView) {
      this.decorations = visibleBrackets(view);
    }

    update(update: ViewUpdate) {
      if (
        update.docChanged ||
        update.viewportChanged ||
        syntaxTree(update.startState) !== syntaxTree(update.state)
      ) {
        this.decorations = visibleBrackets(update.view);
      }
    }
  },
  { decorations: (plugin) => plugin.decorations },
);

export const jsonCode = [json(), syntaxHighlighting(highlight), colors, brackets];
