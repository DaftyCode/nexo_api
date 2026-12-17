/**
 * The export of a whole workspace: a ZIP with each collection and environment and the
 * globals as Postman writes them, so that every file opens in Postman, Insomnia or Bruno
 * and Nexo's Import takes the whole archive back.
 */
import { WorkspaceDocument } from './models';
import { ArchiveFile } from './zip';

/** Size of a ZIP file that Import reads, at most: the engine reads its files whole. */
export const ARCHIVE_MAX = 32 * 1024 * 1024;

/** Names Windows keeps for its devices, whatever their extension. */
const DEVICES = /^(con|prn|aux|nul|com\d|lpt\d)$/i;
/** What no file name may have on Windows: control characters among them. */
// eslint-disable-next-line no-control-regex
const UNSAFE = /[<>:"/\\|?*\u0000-\u001f]/g;

/** A name as a file name that Windows, macOS and Linux accept. */
export function fileName(name: string): string {
  const safe = name
    .replace(UNSAFE, '_')
    .trim()
    .replace(/[. ]+$/, '');
  if (!safe) return 'Untitled';
  return DEVICES.test(safe) ? `_${safe}` : safe;
}

/** The value with the scope Postman writes in its environment and globals files. */
function scoped(value: unknown, scope: 'environment' | 'globals'): unknown {
  return { ...(value && typeof value === 'object' ? value : {}), _postman_variable_scope: scope };
}

/**
 * The files of the export of these documents: `collections/<name>.postman_collection.json`,
 * `environments/<name>.postman_environment.json` and `globals.postman_globals.json`. A name
 * that repeats, in any case, gets a number: `Shop (2)`.
 */
export function workspaceArchive(documents: readonly WorkspaceDocument[]): ArchiveFile[] {
  const used = new Set<string>();
  const unique = (path: string, suffix: string) => {
    let candidate = `${path}${suffix}`;
    for (let n = 2; used.has(candidate.toLowerCase()); n++) candidate = `${path} (${n})${suffix}`;
    used.add(candidate.toLowerCase());
    return candidate;
  };
  const files: ArchiveFile[] = [];
  const add = (path: string, suffix: string, value: unknown) =>
    files.push({ path: unique(path, suffix), content: JSON.stringify(value, null, 2) });
  for (const document of documents) {
    const name = fileName(document.name);
    if (document.kind === 'collection')
      add(`collections/${name}`, '.postman_collection.json', document.value);
    else if (document.kind === 'environment')
      add(
        `environments/${name}`,
        '.postman_environment.json',
        scoped(document.value, 'environment'),
      );
    else if (document.kind === 'globals')
      add('globals', '.postman_globals.json', scoped(document.value, 'globals'));
  }
  return files;
}
