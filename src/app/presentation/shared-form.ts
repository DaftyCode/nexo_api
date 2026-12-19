/** Where a shared collection's file is: a folder, a server, Google Drive or OneDrive. */
export type SharedWhere = 'folder' | 'url' | 'drive' | 'onedrive';

/** What the fields of the dialog of sharing hold. */
export interface SharedForm {
  /** A file in a synced folder or on a network drive, on a server, or in a cloud. */
  where: SharedWhere;
  path: string;
  url: string;
  /** The link of a file or a folder of Google Drive or OneDrive. */
  cloud: string;
  /** The person's own client: of Google (with its secret), or of Microsoft (its directory). */
  clientId: string;
  clientSecret: string;
  tenant: string;
  scheme: 'none' | 'basic' | 'bearer';
  user: string;
  secret: string;
  key: string;
  encrypt: boolean;
  environments: string[];
}

export const emptySharedForm = (): SharedForm => ({
  where: 'folder',
  path: '',
  url: '',
  cloud: '',
  clientId: '',
  clientSecret: '',
  tenant: '',
  scheme: 'none',
  user: '',
  secret: '',
  key: '',
  encrypt: true,
  environments: [],
});
