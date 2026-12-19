import { Message } from './messages';
import type { CollectionItem } from './models';

/**
 * A collection shared by the team (C-01), as the backend reports it: its file, whether it is
 * sealed with a team key, the environments shared with it, the elements both people changed
 * that wait for the person, and why it could not keep in step last time.
 */
export interface SharedLink {
  collection: string;
  name: string;
  /** The path of its file, the URL of its server, or its address in Google Drive or OneDrive. */
  path: string;
  kind?: 'folder' | 'url' | 'drive' | 'onedrive';
  encrypted: boolean;
  environments: string[];
  conflicts: { id: string; name: string }[];
  error?: string | null;
  /** The same, as the message to translate. */
  errorText?: Message | null;
  /** Google Drive or OneDrive asks the person to sign in again. */
  signIn?: boolean;
  synced?: number | null;
}

/** How Nexo signs in to the server of a shared collection; the secret goes to the vault. */
export interface SharedCredential {
  scheme: 'none' | 'basic' | 'bearer';
  user?: string;
  secret?: string;
}

/**
 * The person's own OAuth client: of Google (its secret is in the vault under `secretName`),
 * or of Microsoft, registered in the directory (`tenant`) of their organization.
 */
export interface SharedCloudClient {
  id: string;
  secretName?: string;
  tenant?: string;
}

/**
 * Where a shared collection's file is: a path in a folder, the URL of a server, or the link
 * of a file or a folder of Google Drive (with the person's own client, and the files picked
 * in Google's file picker) or of OneDrive and SharePoint.
 */
export type SharedPlace =
  | { path: string }
  | { url: string; credential?: SharedCredential }
  | { drive: string; client?: SharedCloudClient; picked?: readonly string[] }
  | { onedrive: string; client?: SharedCloudClient };

/** What a link of Google Drive names: a file or a folder, and its id. */
export interface DriveLink {
  target: 'file' | 'folder';
  id: string;
}

const isDriveId = (id: string) => /^[A-Za-z0-9_-]{10,200}$/.test(id);

/** The file or folder a link of Google Drive names, as the backend reads it. */
export function driveLink(text: string): DriveLink | undefined {
  let url: URL;
  try {
    url = new URL(text.trim());
  } catch {
    return undefined;
  }
  if (
    !['https:', 'http:'].includes(url.protocol) ||
    url.hostname.toLowerCase() !== 'drive.google.com'
  )
    return undefined;
  const parts = url.pathname.split('/').filter(Boolean);
  if (parts[0] === 'drive' && parts[1] === 'u') parts.splice(1, 2);
  let link: DriveLink | undefined;
  if (parts[0] === 'file' && parts[1] === 'd') link = { target: 'file', id: parts[2] ?? '' };
  else if (parts[0] === 'drive' && parts[1] === 'folders')
    link = { target: 'folder', id: parts[2] ?? '' };
  else if (parts.length === 1 && ['open', 'uc'].includes(parts[0]!))
    link = { target: 'file', id: url.searchParams.get('id') ?? '' };
  return link && isDriveId(link.id) ? link : undefined;
}

/** What a link of OneDrive or SharePoint names, when its path says it (`/f/`, `/:f:/`). */
export interface OneDriveLink {
  url: string;
  target?: 'file' | 'folder';
}

const FILE_LETTERS = ['u', 'w', 'x', 'p', 'b', 't', 'v', 'i', 'o'];

/** Whether `host` is OneDrive's or a SharePoint site of Microsoft 365. */
function isOneDriveHost(host: string): boolean {
  if (host === '1drv.ms' || host === 'onedrive.live.com') return true;
  const tenant = host.endsWith('.sharepoint.com') ? host.slice(0, -'.sharepoint.com'.length) : '';
  return /^[a-z0-9-]+$/.test(tenant);
}

/** What the path of a link says it names: `1drv.ms/f/…` and SharePoint's `/:f:/…` are folders. */
function oneDriveTarget(host: string, path: string): OneDriveLink['target'] {
  const first = path.split('/').find(Boolean) ?? '';
  const letter = host === '1drv.ms' ? first : /^:([^:]*):$/.exec(first)?.[1];
  if (letter === 'f') return 'folder';
  return letter && FILE_LETTERS.includes(letter) ? 'file' : undefined;
}

/** The file or folder a link of OneDrive or SharePoint names, as the backend reads it. */
export function oneDriveLink(text: string): OneDriveLink | undefined {
  const url = text.trim();
  // eslint-disable-next-line no-control-regex
  if (url.length > 2048 || /[\s\u0000-\u001f\u007f]/.test(url) || !url.startsWith('https://'))
    return undefined;
  const rest = url.slice('https://'.length);
  const slash = rest.indexOf('/');
  const authority = (slash < 0 ? rest : rest.slice(0, slash)).toLowerCase();
  // A user or a port before the host would make the link point elsewhere.
  if (/[@:]/.test(authority) || !isOneDriveHost(authority)) return undefined;
  const path = (slash < 0 ? '' : rest.slice(slash + 1)).split(/[?#]/)[0] ?? '';
  const query = rest.includes('?') ? rest.slice(rest.indexOf('?') + 1) : '';
  // The address of the home page names nothing; a link always has a path or an item.
  if (!path.replace(/^\/+|\/+$/g, '') && !query.split('&').some((pair) => pair.startsWith('id=')))
    return undefined;
  const target = oneDriveTarget(authority, path);
  return { url, ...(target ? { target } : {}) };
}

/** What a link of Google Drive or OneDrive names, as the backend reads it; not one, `undefined`. */
export function cloudLink(
  cloud: 'drive' | 'onedrive',
  text: string,
): { target?: 'file' | 'folder' } | undefined {
  return cloud === 'drive' ? driveLink(text) : oneDriveLink(text);
}

/** The extension of a shared collection's file: Nexo reads and writes no other. */
export const SHARED_EXTENSION = '.nexo-collection';

/** Whether a path names a shared collection's file. */
export const isSharedFile = (path: string) => path.trim().toLowerCase().endsWith(SHARED_EXTENSION);

const REFUSED = '<>:"/\\|?*';

/** The file a collection is shared as: its name, without what file systems refuse. */
export function sharedFileName(name: string): string {
  const clean = [...name]
    .filter((character) => !REFUSED.includes(character) && character.charCodeAt(0) >= 32)
    .join('')
    .trim();
  return `${clean || 'Collection'}${SHARED_EXTENSION}`;
}

/** A path a person typed, with the extension of a shared file when it has none. */
export function sharedPath(path: string): string {
  const trimmed = path.trim();
  return !trimmed || isSharedFile(trimmed) ? trimmed : `${trimmed}${SHARED_EXTENSION}`;
}

/** The item at `path` of a list of items. */
export function itemAt(
  items: readonly CollectionItem[] | undefined,
  path: readonly number[],
): CollectionItem | undefined {
  let item: CollectionItem | undefined;
  let level = items;
  for (const index of path) {
    item = level?.[index];
    level = item?.item;
  }
  return path.length ? item : undefined;
}

/** Where the item with `id` is in a list of items, depth first. */
export function pathOf(
  items: readonly CollectionItem[] | undefined,
  id: string,
): number[] | undefined {
  for (const [index, item] of (items ?? []).entries()) {
    if (item.id === id) return [index];
    const inner = pathOf(item.item, id);
    if (inner) return [index, ...inner];
  }
  return undefined;
}
