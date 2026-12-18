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
  /** The path of its file, the URL of its server, or its link of Google Drive. */
  path: string;
  kind?: 'folder' | 'url' | 'drive';
  encrypted: boolean;
  environments: string[];
  conflicts: { id: string; name: string }[];
  error?: string | null;
  /** The same, as the message to translate. */
  errorText?: Message | null;
  /** Google Drive asks the person to sign in again. */
  signIn?: boolean;
  synced?: number | null;
}

/** How Nexo signs in to the server of a shared collection; the secret goes to the vault. */
export interface SharedCredential {
  scheme: 'none' | 'basic' | 'bearer';
  user?: string;
  secret?: string;
}

/** The person's own OAuth client of Google; its secret is in the vault under `secretName`. */
export interface SharedCloudClient {
  id: string;
  secretName?: string;
}

/**
 * Where a shared collection's file is: a path in a folder, the URL of a server, or the link
 * of a file or a folder of Google Drive (with the person's own client, and the files picked
 * in Google's file picker).
 */
export type SharedPlace =
  | { path: string }
  | { url: string; credential?: SharedCredential }
  | { drive: string; client?: SharedCloudClient; picked?: readonly string[] };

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
