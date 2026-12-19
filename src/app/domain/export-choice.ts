/**
 * What an export may carry besides its documents (C-03): the values of variables and the
 * secrets, which leave only when the person ticks them. Values never reach here: the backend
 * lists each one by its place, and a ticked secret leaves sealed with the person's password.
 */

export type ExportGroup = 'variable' | 'secret';
export type ExportOrigin = 'variable' | 'auth' | 'header' | 'vault';
export const EXPORT_GROUPS: readonly ExportGroup[] = ['variable', 'secret'];
/** The longest password the backend takes. */
export const EXPORT_PASSWORD_MAX = 1024;
/** What the backend says when the password does not open the secrets of a file. */
export const WRONG_PASSWORD = 'The password does not open the secrets of this file';

/** A value or a secret an export may carry: `place` is where it is, folders and request. */
export interface ExportItem {
  readonly id: string;
  readonly document: string;
  readonly group: ExportGroup;
  readonly origin: ExportOrigin;
  readonly label: string;
  readonly place: readonly string[];
}

/** The items of one document, as the export dialog lists them. */
export interface ExportSection {
  readonly document: string;
  readonly items: readonly ExportItem[];
}

/** How much of a group is ticked. */
export type GroupState = 'none' | 'some' | 'all';

const ORIGINS: readonly string[] = ['variable', 'auth', 'header', 'vault'];

function readItem(value: unknown): ExportItem | undefined {
  if (!value || typeof value !== 'object') return undefined;
  const item = value as Record<string, unknown>;
  const text = (key: string) => (typeof item[key] === 'string' ? (item[key] as string) : '');
  const group = text('group');
  const origin = text('origin');
  if (!text('id') || !text('document') || !EXPORT_GROUPS.includes(group as ExportGroup))
    return undefined;
  if (!ORIGINS.includes(origin)) return undefined;
  const place = Array.isArray(item['place'])
    ? item['place'].filter((part): part is string => typeof part === 'string')
    : [];
  return {
    id: text('id'),
    document: text('document'),
    group: group as ExportGroup,
    origin: origin as ExportOrigin,
    label: text('label'),
    place,
  };
}

/** The items of the backend's plan; what is not one is left out. */
export function readExportItems(value: unknown): ExportItem[] {
  const items = Array.isArray(value) ? value : [];
  return items.map(readItem).filter((item): item is ExportItem => item !== undefined);
}

/** The items grouped by document, in the order they came. */
export function exportSections(items: readonly ExportItem[]): ExportSection[] {
  const sections = new Map<string, ExportItem[]>();
  for (const item of items)
    sections.set(item.document, [...(sections.get(item.document) ?? []), item]);
  return [...sections].map(([document, listed]) => ({ document, items: listed }));
}

/** How much of `group` is ticked; `none` when it has no items. */
export function groupState(
  items: readonly ExportItem[],
  chosen: ReadonlySet<string>,
  group: ExportGroup,
): GroupState {
  const own = items.filter((item) => item.group === group);
  const ticked = own.filter((item) => chosen.has(item.id)).length;
  return !ticked ? 'none' : ticked === own.length ? 'all' : 'some';
}

/** The chosen items with every item of `group` ticked, or none of them. */
export function withGroup(
  items: readonly ExportItem[],
  chosen: ReadonlySet<string>,
  group: ExportGroup,
  ticked: boolean,
): Set<string> {
  const next = new Set(chosen);
  for (const item of items.filter((listed) => listed.group === group))
    if (ticked) next.add(item.id);
    else next.delete(item.id);
  return next;
}

/** The chosen items with `id` ticked or not. */
export function withItem(chosen: ReadonlySet<string>, id: string, ticked: boolean): Set<string> {
  const next = new Set(chosen);
  if (ticked) next.add(id);
  else next.delete(id);
  return next;
}

/** Whether a ticked secret makes the export ask for a password. */
export function sealsSecrets(items: readonly ExportItem[], chosen: ReadonlySet<string>): boolean {
  return items.some((item) => item.group === 'secret' && chosen.has(item.id));
}

/** Why the password of an export cannot seal yet; empty when it can. */
export function passwordProblem(password: string, confirmation: string): string {
  if (!password) return 'Write a password to seal the secrets';
  if (password.length > EXPORT_PASSWORD_MAX) return 'The password can have at most 1024 characters';
  return password === confirmation ? '' : 'The passwords do not match';
}
